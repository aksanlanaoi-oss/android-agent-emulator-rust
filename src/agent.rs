//! API agent JSON: satu perintah JSON per baris, satu balasan JSON per baris.
//! Contoh: {"cmd":"tap","x":120,"y":300}  {"cmd":"open","id":"com.virtual.settings"}
//!         {"cmd":"ui"}  {"cmd":"screenshot","path":"layar.ppm"}  {"cmd":"text","text":"halo"}
use crate::apk;
use crate::device::VirtualDevice;
use crate::qemu;
use crate::redroid;

fn str_field(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\"", key);
    let start = json.find(&pat)? + pat.len();
    let rest = &json[start..];
    let colon = rest.find(':')?;
    let rest = rest[colon + 1..].trim_start();
    if !rest.starts_with('"') { return None; }
    let mut out = String::new();
    let mut chars = rest[1..].chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => { if let Some(n) = chars.next() { out.push(n); } }
            '"' => return Some(out),
            _ => out.push(c),
        }
    }
    None
}

fn int_field(json: &str, key: &str) -> Option<i32> {
    let pat = format!("\"{}\"", key);
    let start = json.find(&pat)? + pat.len();
    let rest = &json[start..];
    let colon = rest.find(':')?;
    let rest = rest[colon + 1..].trim_start();
    let num: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
    num.parse().ok()
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn handle(dev: &mut VirtualDevice, line: &str) -> String {
    let cmd = str_field(line, "cmd").unwrap_or_default();
    let result: Result<String, String> = match cmd.as_str() {
        "boot" => Ok(dev.boot().join("; ")),
        "apps" => Ok(dev.pm.list().join("; ")),
        "open" => match str_field(line, "id") {
            Some(id) => dev.open_app(&id).map(|_| format!("membuka {}", id)),
            None => Err("id wajib".into()),
        },
        "tap" => Ok(dev.tap(int_field(line, "x").unwrap_or(0), int_field(line, "y").unwrap_or(0))),
        "key" => Ok(dev.key(&str_field(line, "name").unwrap_or_else(|| "home".into()))),
        "text" => Ok(dev.input_text(&str_field(line, "text").unwrap_or_default())),
        "screenshot" => {
            let path = str_field(line, "path").unwrap_or_else(|| "screenshot.ppm".into());
            dev.render();
            dev.fb.save_ppm(&path).map(|_| format!("screenshot tersimpan: {}", path))
                .map_err(|e| e.to_string())
        }
        "install" => match str_field(line, "manifest") {
            Some(m) => dev.pm.install_manifest(&m.replace("\\n", "\n")),
            None => Err("manifest wajib".into()),
        },
        "uninstall" => match str_field(line, "id") {
            Some(id) => dev.pm.uninstall(&id).map(|_| format!("dihapus {}", id)),
            None => Err("id wajib".into()),
        },
        "ui" => return format!("{{\"ok\":true,\"ui\":{}}}", dev.ui_tree_json()),
        "test-apk" => match str_field(line, "path") {
            Some(path) => return format!(
                "{{\"ok\":true,\"report\":{}}}", apk::test_apk_json(&path)),
            None => Err("path wajib".into()),
        },
        // Backend Android NYATA (redroid + ADB) untuk Muse/Manus/Codex.
        "real-doctor" => return format!("{{\"ok\":true,\"doctor\":{}}}", redroid::doctor_json()),
        "real-boot" => redroid::boot(),
        "real-stop" => redroid::stop(),
        "real-test-apk" => match str_field(line, "path") {
            Some(path) => return format!(
                "{{\"ok\":true,\"report\":{}}}", redroid::test_apk_real_json(&path)),
            None => Err("path wajib".into()),
        },
        "real-tap" => redroid::tap(int_field(line, "x").unwrap_or(0),
                                    int_field(line, "y").unwrap_or(0)),
        "real-swipe" => redroid::swipe(int_field(line, "x1").unwrap_or(0),
            int_field(line, "y1").unwrap_or(0), int_field(line, "x2").unwrap_or(0),
            int_field(line, "y2").unwrap_or(0), int_field(line, "ms").unwrap_or(300)),
        "real-text" => redroid::text(&str_field(line, "text").unwrap_or_default()),
        "real-key" => redroid::key(&str_field(line, "name").unwrap_or_else(|| "home".into())),
        "real-screenshot" => redroid::screenshot(
            &str_field(line, "path").unwrap_or_else(|| "real-screenshot.png".into())),
        "real-ui" => redroid::ui_dump(),
        "real-logcat" => redroid::logcat(int_field(line, "lines").unwrap_or(200)),
        // Backend QEMU Android-x86 7.1 TCG (terbukti notebook CPU cloud, minSdk<=25).
        "qemu-doctor" => return format!("{{\"ok\":true,\"doctor\":{}}}", qemu::doctor_json()),
        "qemu-boot" => match str_field(line, "iso") {
            Some(iso) => qemu::boot(&iso),
            None => Err("iso wajib".into()),
        },
        "qemu-test-apk" => match str_field(line, "path") {
            Some(path) => return format!(
                "{{\"ok\":true,\"report\":{}}}", qemu::test_apk_qemu_json(&path)),
            None => Err("path wajib".into()),
        },
        "qemu-stop" => qemu::stop(),
        "qemu-focus" => qemu::focus(),
        "qemu-shell" => match str_field(line, "cmd_guest").or_else(|| str_field(line, "shell")) {
            Some(c) => qemu::serial_cmd(&c, std::time::Duration::from_secs(120)),
            None => Err("cmd_guest wajib".into()),
        },
        other => Err(format!("perintah tidak dikenal: {}", other)),
    };
    match result {
        Ok(msg) => format!("{{\"ok\":true,\"result\":\"{}\"}}", esc(&msg)),
        Err(e) => format!("{{\"ok\":false,\"error\":\"{}\"}}", esc(&e)),
    }
}
