//! Penguji file APK di dalam aplikasi emulator virtual Rust ini.
//!
//! Fungsi utama emulator ini: mengetes file APK yang dibuat. Modul ini
//! membaca APK sebagai ZIP (central directory di-parse sendiri, entri
//! DEFLATE di-inflate dengan decoder RFC 1951 std-only), mem-parse
//! AndroidManifest.xml biner (AXML: string pool + atribut), memeriksa
//! header classes.dex, resources.arsc, library native per ABI, tanda
//! tangan META-INF, dan ikon, lalu mensimulasikan pemasangan di emulator
//! virtual dan melaporkan temuan masalah sebagai JSON.
//!
//! Batas jujur: ini pemeriksaan struktur/isi APK + simulasi pasang di
//! emulator virtual. Kode APK asli tidak dijalankan (kernel Android + ART
//! tidak ditulis ulang di sini).

// ---------- util biner ----------
fn u16le(b: &[u8], o: usize) -> u16 {
    if o + 2 > b.len() { return 0; }
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32le(b: &[u8], o: usize) -> u32 {
    if o + 4 > b.len() { return 0; }
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
fn esc(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}
fn json_str_list(items: &[String]) -> String {
    let parts: Vec<String> = items.iter().map(|s| format!("\"{}\"", esc(s))).collect();
    format!("[{}]", parts.join(","))
}

// ---------- DEFLATE (RFC 1951), std-only ----------
struct BitReader<'a> { data: &'a [u8], pos: usize, bit: u32 }
impl<'a> BitReader<'a> {
    fn bits(&mut self, n: u32) -> u32 {
        let mut v = 0u32;
        for i in 0..n {
            let byte = if self.pos < self.data.len() { self.data[self.pos] } else { 0 };
            if (byte >> self.bit) & 1 == 1 { v |= 1 << i; }
            self.bit += 1;
            if self.bit == 8 { self.bit = 0; self.pos += 1; }
        }
        v
    }
    fn align_byte(&mut self) {
        if self.bit != 0 { self.bit = 0; self.pos += 1; }
    }
}

struct Huffman { counts: [u16; 16], symbols: Vec<u16> }
impl Huffman {
    fn new(lengths: &[u8]) -> Huffman {
        let mut counts = [0u16; 16];
        for &l in lengths { counts[l as usize] += 1; }
        counts[0] = 0;
        let mut offs = [0u16; 16];
        for i in 1..16 { offs[i] = offs[i - 1] + counts[i - 1]; }
        let mut symbols = vec![0u16; lengths.iter().filter(|&&l| l > 0).count()];
        for (sym, &l) in lengths.iter().enumerate() {
            if l > 0 {
                symbols[offs[l as usize] as usize] = sym as u16;
                offs[l as usize] += 1;
            }
        }
        Huffman { counts, symbols }
    }
    fn decode(&self, br: &mut BitReader) -> Option<u16> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= br.bits(1) as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                return self.symbols.get((index + (code - first)) as usize).copied();
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

const LENGTH_BASE: [u16; 29] = [3,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,258];
const LENGTH_EXTRA: [u32; 29] = [0,0,0,0,0,0,0,0,1,1,1,1,2,2,2,2,3,3,3,3,4,4,4,4,5,5,5,5,0];
const DIST_BASE: [u16; 30] = [1,2,3,4,5,7,9,13,17,25,33,49,65,97,129,193,257,385,513,769,1025,1537,2049,3073,4097,6145,8193,12289,16385,24577];
const DIST_EXTRA: [u32; 30] = [0,0,0,0,1,1,2,2,3,3,4,4,5,5,6,6,7,7,8,8,9,9,10,10,11,11,12,12,13,13];

fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    let mut br = BitReader { data, pos: 0, bit: 0 };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let bfinal = br.bits(1);
        match br.bits(2) {
            0 => { // stored
                br.align_byte();
                if br.pos + 4 > data.len() { return None; }
                let len = u16le(data, br.pos) as usize;
                br.pos += 4;
                if br.pos + len > data.len() { return None; }
                out.extend_from_slice(&data[br.pos..br.pos + len]);
                br.pos += len;
            }
            btype @ (1 | 2) => {
                let (lit, dist) = if btype == 1 {
                    let mut ll = [0u8; 288];
                    for i in 0..144 { ll[i] = 8; }
                    for i in 144..256 { ll[i] = 9; }
                    for i in 256..280 { ll[i] = 7; }
                    for i in 280..288 { ll[i] = 8; }
                    (Huffman::new(&ll), Huffman::new(&[5u8; 30]))
                } else {
                    let hlit = br.bits(5) as usize + 257;
                    let hdist = br.bits(5) as usize + 1;
                    let hclen = br.bits(4) as usize + 4;
                    const ORDER: [usize; 19] = [16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1,15];
                    let mut cl = [0u8; 19];
                    for i in 0..hclen { cl[ORDER[i]] = br.bits(3) as u8; }
                    let ch = Huffman::new(&cl);
                    let total = hlit + hdist;
                    let mut lengths = vec![0u8; total];
                    let mut i = 0;
                    while i < total {
                        match ch.decode(&mut br)? {
                            s @ 0..=15 => { lengths[i] = s as u8; i += 1; }
                            16 => {
                                if i == 0 { return None; }
                                let prev = lengths[i - 1];
                                let rep = 3 + br.bits(2) as usize;
                                for _ in 0..rep { if i < total { lengths[i] = prev; i += 1; } }
                            }
                            17 => { let rep = 3 + br.bits(3) as usize; i = (i + rep).min(total); }
                            18 => { let rep = 11 + br.bits(7) as usize; i = (i + rep).min(total); }
                            _ => return None,
                        }
                    }
                    (Huffman::new(&lengths[..hlit]), Huffman::new(&lengths[hlit..]))
                };
                loop {
                    let sym = lit.decode(&mut br)?;
                    match sym {
                        0..=255 => out.push(sym as u8),
                        256 => break,
                        257..=285 => {
                            let idx = (sym - 257) as usize;
                            let len = LENGTH_BASE[idx] as usize + br.bits(LENGTH_EXTRA[idx]) as usize;
                            let dsym = dist.decode(&mut br)? as usize;
                            if dsym >= 30 { return None; }
                            let d = DIST_BASE[dsym] as usize + br.bits(DIST_EXTRA[dsym]) as usize;
                            if d > out.len() { return None; }
                            let start = out.len() - d;
                            for k in 0..len {
                                let b = out[start + k];
                                out.push(b);
                            }
                        }
                        _ => return None,
                    }
                }
            }
            _ => return None,
        }
        if bfinal == 1 { break; }
    }
    Some(out)
}

// ---------- ZIP (central directory) ----------
pub struct ZipEntry {
    pub name: String,
    pub method: u16,
    pub comp_size: usize,
    pub size: usize,
    pub local_offset: usize,
}

pub fn zip_entries(data: &[u8]) -> Option<Vec<ZipEntry>> {
    // cari End Of Central Directory dari belakang
    if data.len() < 22 { return None; }
    let mut eocd = None;
    let start = data.len().saturating_sub(22 + 65536);
    for i in (start..=data.len() - 22).rev() {
        if u32le(data, i) == 0x06054b50 { eocd = Some(i); break; }
    }
    let eocd = eocd?;
    let count = u16le(data, eocd + 10) as usize;
    let mut off = u32le(data, eocd + 16) as usize;
    let mut entries = Vec::new();
    for _ in 0..count {
        if u32le(data, off) != 0x02014b50 { break; }
        let method = u16le(data, off + 10);
        let comp_size = u32le(data, off + 20) as usize;
        let size = u32le(data, off + 24) as usize;
        let name_len = u16le(data, off + 28) as usize;
        let extra_len = u16le(data, off + 30) as usize;
        let comment_len = u16le(data, off + 32) as usize;
        let local_offset = u32le(data, off + 42) as usize;
        let name = String::from_utf8_lossy(
            &data[off + 46..(off + 46 + name_len).min(data.len())]).into_owned();
        entries.push(ZipEntry { name, method, comp_size, size, local_offset });
        off += 46 + name_len + extra_len + comment_len;
    }
    Some(entries)
}

pub fn zip_read(data: &[u8], e: &ZipEntry) -> Option<Vec<u8>> {
    let off = e.local_offset;
    if u32le(data, off) != 0x04034b50 { return None; }
    let name_len = u16le(data, off + 26) as usize;
    let extra_len = u16le(data, off + 28) as usize;
    let start = off + 30 + name_len + extra_len;
    let end = (start + e.comp_size).min(data.len());
    match e.method {
        0 => Some(data[start..end].to_vec()),
        8 => inflate(&data[start..end]),
        _ => None,
    }
}

// ---------- AXML (AndroidManifest.xml biner) ----------
#[derive(Default, Clone)]
pub struct Element {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Element>,
}
impl Element {
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
    pub fn find_all<'a>(&'a self, name: &str, out: &mut Vec<&'a Element>) {
        if self.name == name { out.push(self); }
        for c in &self.children { c.find_all(name, out); }
    }
}

fn string_pool(data: &[u8], off: usize) -> Vec<String> {
    let header_size = u16le(data, off + 2) as usize;
    let count = u32le(data, off + 8) as usize;
    let flags = u32le(data, off + 16);
    let strings_start = u32le(data, off + 20) as usize;
    let utf8 = flags & 0x100 != 0;
    let mut out = Vec::new();
    for i in 0..count {
        let rel = u32le(data, off + header_size + 4 * i) as usize;
        let mut p = off + strings_start + rel;
        if utf8 {
            for _ in 0..2 {
                if p < data.len() && data[p] & 0x80 != 0 { p += 2; } else { p += 1; }
            }
            let end = data[p..].iter().position(|&c| c == 0).map(|e| p + e).unwrap_or(data.len());
            out.push(String::from_utf8_lossy(&data[p..end]).into_owned());
        } else {
            let mut n = u16le(data, p) as usize;
            p += 2;
            if n & 0x8000 != 0 {
                n = ((n & 0x7fff) << 16) | u16le(data, p) as usize;
                p += 2;
            }
            let bytes: Vec<u16> = (0..n).map(|k| u16le(data, p + 2 * k)).collect();
            out.push(String::from_utf16_lossy(&bytes));
        }
    }
    out
}

pub fn parse_axml(data: &[u8]) -> Option<Element> {
    if data.len() < 8 || u16le(data, 0) != 0x0003 { return None; }
    let mut strings: Vec<String> = Vec::new();
    let mut stack: Vec<Element> = Vec::new();
    let mut root: Option<Element> = None;
    let mut off = 8usize;
    while off + 8 <= data.len() {
        let ctype = u16le(data, off);
        let size = u32le(data, off + 4) as usize;
        if size < 8 { break; }
        match ctype {
            0x0001 => strings = string_pool(data, off),
            0x0102 => { // start element
                let name_idx = u32le(data, off + 20) as usize;
                let attr_start = u16le(data, off + 24) as usize;
                let attr_count = u16le(data, off + 28) as usize;
                let mut el = Element {
                    name: strings.get(name_idx).cloned().unwrap_or_else(|| "?".into()),
                    ..Default::default()
                };
                for i in 0..attr_count {
                    let a = off + 16 + attr_start + 20 * i;
                    if a + 20 > off + size { break; }
                    let a_name = strings.get(u32le(data, a + 4) as usize)
                        .cloned().unwrap_or_else(|| "?".into());
                    let raw = u32le(data, a + 8);
                    let v_type = if a + 15 < data.len() { data[a + 15] } else { 0 };
                    let v_data = u32le(data, a + 16);
                    let value = if raw != 0xFFFFFFFF {
                        strings.get(raw as usize).cloned().unwrap_or_default()
                    } else {
                        match v_type {
                            0x03 => strings.get(v_data as usize).cloned().unwrap_or_default(),
                            0x12 => (v_data != 0).to_string(),
                            0x10 | 0x11 => (v_data as i32).to_string(),
                            0x01 => format!("@{:08x}", v_data),
                            _ => v_data.to_string(),
                        }
                    };
                    el.attrs.push((a_name, value));
                }
                stack.push(el);
            }
            0x0103 => { // end element
                if let Some(el) = stack.pop() {
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(el);
                    } else {
                        root = Some(el);
                    }
                }
            }
            _ => {}
        }
        off += size;
    }
    root
}

// ---------- laporan uji APK ----------
const KNOWN_ABIS: [&str; 7] = ["arm64-v8a", "armeabi-v7a", "armeabi", "x86_64", "x86", "mips64", "mips"];
const DANGEROUS: [&str; 11] = [
    "android.permission.READ_SMS", "android.permission.SEND_SMS",
    "android.permission.READ_CONTACTS", "android.permission.ACCESS_FINE_LOCATION",
    "android.permission.RECORD_AUDIO", "android.permission.CAMERA",
    "android.permission.READ_CALL_LOG", "android.permission.CALL_PHONE",
    "android.permission.BIND_ACCESSIBILITY_SERVICE",
    "android.permission.SYSTEM_ALERT_WINDOW", "android.permission.REQUEST_INSTALL_PACKAGES",
];

/// Menguji file APK dan mengembalikan laporan JSON (satu baris).
pub fn test_apk_json(path: &str) -> String {
    let mut problems: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let data = match std::fs::read(path) {
        Ok(d) => d,
        Err(_) => {
            return format!(
                "{{\"file\":\"{}\",\"valid\":false,\"problems\":[\"file tidak ditemukan\"]}}",
                esc(path));
        }
    };
    let entries = match zip_entries(&data) {
        Some(e) => e,
        None => {
            return format!(
                "{{\"file\":\"{}\",\"valid\":false,\"size_bytes\":{},\"problems\":[\"bukan file ZIP/APK yang valid\"]}}",
                esc(path), data.len());
        }
    };
    let names: Vec<String> = entries.iter().map(|e| e.name.clone()).collect();
    let has = |n: &str| names.iter().any(|x| x == n);

    // classes.dex (+ multidex)
    let mut dex_json: Vec<String> = Vec::new();
    for e in &entries {
        let base = e.name.rsplit('/').next().unwrap_or("");
        if !e.name.contains('/') && base.starts_with("classes") && base.ends_with(".dex") {
            let head = zip_read(&data, e).unwrap_or_default();
            let magic_ok = head.len() >= 4 && &head[0..4] == b"dex\n";
            let version = if magic_ok && head.len() >= 7 {
                String::from_utf8_lossy(&head[4..7]).into_owned()
            } else { String::new() };
            if !magic_ok { problems.push(format!("{}: magic dex tidak valid", e.name)); }
            dex_json.push(format!(
                "{{\"name\":\"{}\",\"size\":{},\"magic_ok\":{},\"dex_version\":\"{}\"}}",
                esc(&e.name), e.size, magic_ok, esc(&version)));
        }
    }
    if dex_json.is_empty() {
        problems.push("classes.dex hilang (tidak ada kode aplikasi)".into());
    }

    let has_arsc = has("resources.arsc");
    if !has_arsc {
        warnings.push("resources.arsc tidak ada (APK tanpa resource terkompilasi)".into());
    }

    let mut abis: Vec<String> = Vec::new();
    for n in &names {
        let parts: Vec<&str> = n.split('/').collect();
        if parts.len() > 2 && parts[0] == "lib" && !abis.contains(&parts[1].to_string()) {
            abis.push(parts[1].to_string());
        }
    }
    abis.sort();
    let unknown: Vec<&String> = abis.iter().filter(|a| !KNOWN_ABIS.contains(&a.as_str())).collect();
    if !unknown.is_empty() {
        warnings.push(format!("ABI native tidak dikenal: {}",
            unknown.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
    }
    if !abis.is_empty() && !abis.iter().any(|a| a == "arm64-v8a" || a == "armeabi-v7a") {
        warnings.push(format!(
            "tidak ada library ARM ({}): tidak jalan di HP ARM biasa", abis.join(", ")));
    }

    let sig: Vec<String> = names.iter()
        .filter(|n| n.starts_with("META-INF/")
            && [".RSA", ".DSA", ".EC", ".SF"].iter()
                .any(|s| n.to_uppercase().ends_with(s)))
        .cloned().collect();
    let signed = !sig.is_empty();
    if !signed {
        problems.push("tidak bertanda tangan (META-INF/*.RSA|SF tidak ada)".into());
    }

    let icons: Vec<String> = names.iter()
        .filter(|n| n.contains("mipmap")
            && (n.ends_with(".png") || n.ends_with(".webp") || n.ends_with(".xml")))
        .take(10).cloned().collect();

    // Manifest
    let (mut package, mut version_code, mut version_name) =
        (String::new(), String::new(), String::new());
    let (mut min_sdk, mut target_sdk, mut max_sdk) =
        (String::new(), String::new(), String::new());
    let mut permissions: Vec<String> = Vec::new();
    let mut activities: Vec<String> = Vec::new();
    let mut main_activity = String::new();
    if !has("AndroidManifest.xml") {
        problems.push("AndroidManifest.xml hilang".into());
    } else {
        let entry = entries.iter().find(|e| e.name == "AndroidManifest.xml").unwrap();
        match zip_read(&data, entry).and_then(|b| parse_axml(&b)) {
            Some(root) => {
                package = root.attr("package").unwrap_or("").to_string();
                version_code = root.attr("versionCode").unwrap_or("").to_string();
                version_name = root.attr("versionName").unwrap_or("").to_string();
                let mut found = Vec::new();
                root.find_all("uses-sdk", &mut found);
                if let Some(sdk) = found.first() {
                    min_sdk = sdk.attr("minSdkVersion").unwrap_or("").to_string();
                    target_sdk = sdk.attr("targetSdkVersion").unwrap_or("").to_string();
                    max_sdk = sdk.attr("maxSdkVersion").unwrap_or("").to_string();
                }
                let mut found = Vec::new();
                root.find_all("uses-permission", &mut found);
                for p in found {
                    if let Some(n) = p.attr("name") {
                        if !permissions.contains(&n.to_string()) {
                            permissions.push(n.to_string());
                        }
                    }
                }
                permissions.sort();
                for tag in ["activity", "activity-alias"] {
                    let mut found = Vec::new();
                    root.find_all(tag, &mut found);
                    for act in found {
                        let aname = match act.attr("name") { Some(n) => n, None => continue };
                        activities.push(aname.to_string());
                        for filt in &act.children {
                            if filt.name != "intent-filter" { continue; }
                            let has_action = filt.children.iter().any(|c|
                                c.name == "action"
                                && c.attr("name") == Some("android.intent.action.MAIN"));
                            let has_cat = filt.children.iter().any(|c|
                                c.name == "category"
                                && c.attr("name") == Some("android.intent.category.LAUNCHER"));
                            if has_action && has_cat {
                                main_activity = aname.to_string();
                            }
                        }
                    }
                }
                if package.is_empty() {
                    problems.push("package tidak terbaca dari manifest".into());
                }
                if main_activity.is_empty() {
                    warnings.push("activity utama (MAIN/LAUNCHER) tidak ditemukan: \
                        aplikasi mungkin tidak muncul di launcher".into());
                }
                let dangerous: Vec<&String> = permissions.iter()
                    .filter(|p| DANGEROUS.contains(&p.as_str())).collect();
                if !dangerous.is_empty() {
                    warnings.push(format!("permission sensitif: {}",
                        dangerous.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
                }
            }
            None => problems.push("manifest gagal di-parse".into()),
        }
    }

    let valid = problems.is_empty();
    let opt = |s: &str| if s.is_empty() { "null".to_string() }
        else { format!("\"{}\"", esc(s)) };
    let opt_num = |s: &str| if s.is_empty() { "null".to_string() } else { s.to_string() };
    format!(
        "{{\"file\":\"{file}\",\"valid\":{valid},\"size_bytes\":{size},\
         \"package\":{package},\"version_code\":{vc},\"version_name\":{vn},\
         \"min_sdk\":{min},\"target_sdk\":{target},\"max_sdk\":{max},\
         \"permissions\":{perms},\"activities\":{acts},\"main_activity\":{main},\
         \"dex\":[{dex}],\"has_resources_arsc\":{arsc},\"native_abis\":{abis},\
         \"signed\":{signed},\"signature_files\":{sig},\"icons\":{icons},\
         \"file_count\":{count},\"problems\":{problems},\"warnings\":{warnings},\
         \"simulated_install\":{{\"emulator\":\"Android Agent Emulator (virtual, Rust)\",\
         \"result\":\"{result}\",\"package\":{package},\"launch_activity\":{main},\
         \"note\":\"simulasi struktur di emulator virtual Rust; kode APK asli tidak dijalankan\"}}}}",
        file = esc(path), valid = valid, size = data.len(),
        package = opt(&package), vc = opt_num(&version_code), vn = opt(&version_name),
        min = opt_num(&min_sdk), target = opt_num(&target_sdk), max = opt_num(&max_sdk),
        perms = json_str_list(&permissions), acts = json_str_list(&activities),
        main = opt(&main_activity), dex = dex_json.join(","), arsc = has_arsc,
        abis = json_str_list(&abis), signed = signed, sig = json_str_list(&sig),
        icons = json_str_list(&icons), count = names.len(),
        problems = json_str_list(&problems), warnings = json_str_list(&warnings),
        result = if valid { "terpasang (simulasi)" } else { "ditolak (simulasi)" },
    )
}
