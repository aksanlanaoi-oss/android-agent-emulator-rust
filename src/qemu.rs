//! Backend Android NYATA memakai QEMU TCG (emulasi software, tanpa KVM)
//! + Android-x86 — jalur yang TERBUKTI jalan di CPU notebook CPU cloud
//! (16 core / RAM 28 GB, tanpa /dev/kvm dan tanpa binder kernel):
//!
//! - Android-x86 **7.1-r5** direct-kernel: `sys.boot_completed=1` dalam
//!   ~19 menit, SetupWizard dilewati lewat serial console, launcher3
//!   terverifikasi fokus, F-Droid (minSdk 24) `pm install` Success dan
//!   launch terverifikasi fokus + pid.
//! - Android-x86 8.1-r6 dan 9.0-r2 **reboot di tengah boot** di TCG
//!   (watchdog system_server kalah cepat dari emulasi), jadi jalur ini
//!   hanya untuk APK **minSdk <= 25** (Android 7.1.2 / API 25).
//!   APK dengan minSdk 26+ (mis. APK minSdk 26) butuh Android 8+
//!   yang belum berhasil boot di TCG.
//! - Grafis screendump QEMU tidak andal (layar hitam walau Display ON),
//!   adb TCP tetap offline; **serial console adalah jalur kendali**:
//!   getprop, settings, pm, am, dumpsys lewat socket serial guest.
//!
//! Resep persis yang terbukti (notebook CPU cloud, root, Ubuntu 22.04):
//! ```bash
//! apt-get update && apt-get install -y qemu-system-x86 adb p7zip-full socat
//! # ISO resmi SourceForge android-x86: android-x86_64-7.1-r5.iso (879M)
//! 7z x android-x86_64-7.1-r5.iso kernel initrd.img
//! qemu-system-x86_64 -accel tcg,thread=multi -cpu max -m 4096 -smp 4 \
//!   -kernel kernel -initrd initrd.img \
//!   -append "root=/dev/ram0 SRC= DATA= console=ttyS0" \
//!   -cdrom android-x86_64-7.1-r5.iso -boot d \
//!   -display none -vga std \
//!   -netdev user,id=net0,hostfwd=tcp::5555-:5555 -device e1000,netdev=net0 \
//!   -serial unix:serial.sock,server,nowait \
//!   -monitor unix:monitor.sock,server,nowait -daemonize -pidfile qemu.pid
//! # tunggu getprop sys.boot_completed = 1 lewat serial (~19 menit),
//! # lewati SetupWizard, sajikan APK via http.server host, guest:
//! #   ifconfig wifi_eth 10.0.2.15 netmask 255.255.255.0
//! #   wget http://10.0.2.2:8000/app.apk -O /sdcard/app.apk
//! #   pm install -r /sdcard/app.apk   -> Success
//! ```
//! Catatan: varian `HWACCEL=0` di append TIDAK dipakai pada run sukses;
//! yang berhasil adalah append persis di atas.
//!
//! Mode kering: AAE_DRY_RUN=1 mencetak perintah tanpa mengeksekusi.
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub fn qemu_bin() -> String {
    std::env::var("AAE_QEMU_BIN").unwrap_or_else(|_| "qemu-system-x86_64".into())
}
pub fn workdir() -> PathBuf {
    if let Ok(d) = std::env::var("AAE_QEMU_WORKDIR") { return PathBuf::from(d); }
    // Di notebook CPU cloud workspace persistennya /mnt/workspace; lokal pakai folder proyek.
    if Path::new("/mnt/workspace").is_dir() {
        return PathBuf::from("/mnt/workspace/android-qemu");
    }
    PathBuf::from(".aae-qemu")
}
pub fn serial_sock() -> PathBuf { workdir().join("serial.sock") }
pub fn monitor_sock() -> PathBuf { workdir().join("monitor.sock") }
pub fn http_port() -> String {
    std::env::var("AAE_QEMU_HTTP_PORT").unwrap_or_else(|_| "8000".into())
}
fn dry_run() -> bool { std::env::var("AAE_DRY_RUN").map(|v| v == "1").unwrap_or(false) }
fn boot_timeout_secs() -> u64 {
    std::env::var("AAE_QEMU_BOOT_TIMEOUT_SECS").ok()
        .and_then(|v| v.parse().ok()).unwrap_or(1800)
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}
fn which(prog: &str) -> bool {
    Command::new("sh").arg("-c").arg(format!("command -v {}", prog))
        .output().map(|o| o.status.success()).unwrap_or(false)
}
fn run(prog: &str, args: &[&str]) -> Result<String, String> {
    if dry_run() {
        return Ok(format!("[dry-run] {} {}", prog, args.join(" ")));
    }
    let out = Command::new(prog).args(args).output()
        .map_err(|e| format!("gagal menjalankan {}: {}", prog, e))?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout),
                       String::from_utf8_lossy(&out.stderr));
    if out.status.success() { Ok(text.trim().to_string()) }
    else { Err(format!("{} {} gagal: {}", prog, args.join(" "), text.trim())) }
}

/// Argumen QEMU persis resep terbukti di notebook CPU cloud.
pub fn qemu_args(iso: &str) -> Vec<String> {
    let wd = workdir();
    vec![
        "-accel".into(), "tcg,thread=multi".into(),
        "-cpu".into(), "max".into(),
        "-m".into(), std::env::var("AAE_QEMU_RAM_MB").unwrap_or_else(|_| "4096".into()),
        "-smp".into(), std::env::var("AAE_QEMU_SMP").unwrap_or_else(|_| "4".into()),
        "-kernel".into(), wd.join("kernel").to_string_lossy().into_owned(),
        "-initrd".into(), wd.join("initrd.img").to_string_lossy().into_owned(),
        "-append".into(), "root=/dev/ram0 SRC= DATA= console=ttyS0".into(),
        "-cdrom".into(), iso.to_string(),
        "-boot".into(), "d".into(),
        "-display".into(), "none".into(),
        "-vga".into(), "std".into(),
        "-netdev".into(), "user,id=net0,hostfwd=tcp::5555-:5555".into(),
        "-device".into(), "e1000,netdev=net0".into(),
        "-serial".into(), format!("unix:{},server,nowait", serial_sock().display()),
        "-monitor".into(), format!("unix:{},server,nowait", monitor_sock().display()),
        "-daemonize".into(),
        "-pidfile".into(), wd.join("qemu.pid").to_string_lossy().into_owned(),
    ]
}

/// Diagnosis lingkungan jalur QEMU: qemu, 7z, python3, KVM (tidak wajib),
/// ISO 7.1-r5, dan batas minSdk jalur ini.
pub fn doctor_json() -> String {
    let qemu = which(&qemu_bin());
    let versi = if qemu {
        run(&qemu_bin(), &["--version"]).unwrap_or_default()
            .lines().next().unwrap_or("").to_string()
    } else { String::new() };
    let iso = workdir().join("android-x86_64-7.1-r5.iso");
    format!(
        "{{\"backend\":\"qemu-android-x86\",\"terbukti\":\"Android-x86 7.1-r5 direct-kernel QEMU TCG boot_completed=1 ~19 menit di notebook CPU cloud; SetupWizard bypass serial; launcher3 fokus; F-Droid minSdk24 pm install Success + launch fokus/pid\",\
         \"qemu\":{},\"qemu_bin\":\"{}\",\"qemu_versi\":\"{}\",\"p7zip\":{},\"python3\":{},\"socat\":{},\
         \"kvm\":{},\"kvm_wajib\":false,\"workdir\":\"{}\",\"iso_7_1_r5\":\"{}\",\"iso_ada\":{},\
         \"android\":\"7.1.2 (API 25)\",\"min_sdk_maks\":25,\
         \"batas\":\"APK minSdk 26+ butuh Android 8+; Android-x86 8.1/9.0 reboot di TCG, belum boot. Grafis screendump tidak andal dan adb TCP offline; kendali lewat serial console.\",\
         \"langkah_host\":\"apt-get install -y qemu-system-x86 adb p7zip-full socat; unduh android-x86_64-7.1-r5.iso resmi SourceForge; lalu: aae qemu-boot <iso>\"}}",
        qemu, esc(&qemu_bin()), esc(&versi), which("7z"), which("python3"),
        which("socat"), Path::new("/dev/kvm").exists(),
        esc(&workdir().to_string_lossy()), esc(&iso.to_string_lossy()),
        iso.exists())
}

/// Kirim satu perintah shell guest lewat serial console, tunggu penanda
/// selesai, kembalikan output guest. Ini jalur kendali utama (adb offline).
pub fn serial_cmd(cmd: &str, timeout: Duration) -> Result<String, String> {
    if dry_run() {
        return Ok(format!("[dry-run] serial> {}", cmd));
    }
    let mut stream = UnixStream::connect(serial_sock())
        .map_err(|e| format!("serial socket {} tidak bisa dibuka: {} (QEMU sudah boot? jalankan aae qemu-boot)",
                             serial_sock().display(), e))?;
    stream.set_read_timeout(Some(Duration::from_millis(500))).ok();
    // Bangunkan shell guest, lalu perintah + penanda akhir.
    let _ = stream.write_all(b"\n");
    std::thread::sleep(Duration::from_millis(300));
    let full = format!("{}; echo AAE_DONE_$?\n", cmd);
    stream.write_all(full.as_bytes()).map_err(|e| e.to_string())?;
    let start = Instant::now();
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    while start.elapsed() < timeout {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if String::from_utf8_lossy(&buf).contains("AAE_DONE_") { break; }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock
                || e.kind() == std::io::ErrorKind::TimedOut => continue,
            Err(e) => return Err(format!("baca serial gagal: {}", e)),
        }
    }
    let text = String::from_utf8_lossy(&buf).into_owned();
    if text.contains("AAE_DONE_") { Ok(text) }
    else { Err(format!("serial timeout {}s untuk: {}; output terakhir: {}",
                        timeout.as_secs(), cmd,
                        text.chars().rev().take(400).collect::<String>()
                            .chars().rev().collect::<String>())) }
}

fn guest_prop(name: &str) -> Result<String, String> {
    let out = serial_cmd(&format!("getprop {}", name), Duration::from_secs(30))?;
    // Baris nilai adalah baris sebelum penanda AAE_DONE yang bukan echo perintah.
    for line in out.lines().rev() {
        let l = line.trim();
        if l.is_empty() || l.contains("AAE_DONE_") || l.contains("getprop") { continue; }
        return Ok(l.to_string());
    }
    Ok(String::new())
}

/// Lewati SetupWizard lewat serial dan verifikasi launcher fokus —
/// persis langkah yang terbukti di notebook CPU cloud.
pub fn bypass_setup_wizard() -> Result<String, String> {
    if dry_run() {
        return Ok("[dry-run] serial> settings put global device_provisioned 1; \
                   settings put secure user_setup_complete 1; \
                   pm disable com.google.android.setupwizard; \
                   am start -a android.intent.action.MAIN -c android.intent.category.HOME"
                  .into());
    }
    serial_cmd("settings put global device_provisioned 1", Duration::from_secs(60))?;
    serial_cmd("settings put secure user_setup_complete 1", Duration::from_secs(60))?;
    let _ = serial_cmd("pm disable com.google.android.setupwizard",
                       Duration::from_secs(60));
    serial_cmd("am start -a android.intent.action.MAIN -c android.intent.category.HOME",
               Duration::from_secs(60))?;
    std::thread::sleep(Duration::from_secs(5));
    let fokus = serial_cmd("dumpsys window | grep -i mCurrentFocus",
                           Duration::from_secs(60))?;
    Ok(format!("SetupWizard dilewati; fokus: {}",
               fokus.lines().find(|l| l.contains("mCurrentFocus"))
                   .unwrap_or("").trim()))
}

/// Boot Android-x86 dari ISO: ekstrak kernel/initrd, jalankan QEMU TCG,
/// tunggu sys.boot_completed=1 lewat serial, lewati SetupWizard.
pub fn boot(iso: &str) -> Result<String, String> {
    let wd = workdir();
    let args = qemu_args(iso);
    if dry_run() {
        return Ok(format!(
            "[dry-run] mkdir -p {} && cd {} && 7z x -y {} kernel initrd.img\n[dry-run] {} {}\n\
             [dry-run] tunggu serial getprop sys.boot_completed=1 (maks {}s, terbukti ~19 menit)\n{}",
            wd.display(), wd.display(), iso, qemu_bin(), args.join(" "),
            boot_timeout_secs(), bypass_setup_wizard()?));
    }
    if !Path::new(iso).exists() {
        return Err(format!("ISO tidak ada: {} (unduh android-x86_64-7.1-r5.iso resmi SourceForge)", iso));
    }
    if !which(&qemu_bin()) {
        return Err("qemu-system-x86_64 tidak ada; install: apt-get install -y qemu-system-x86 adb p7zip-full socat".into());
    }
    std::fs::create_dir_all(&wd).map_err(|e| e.to_string())?;
    // Ekstrak kernel + initrd untuk direct-kernel boot (terbukti).
    if !wd.join("kernel").exists() || !wd.join("initrd.img").exists() {
        let iso_abs = std::fs::canonicalize(iso).map_err(|e| e.to_string())?;
        run("7z", &["x", "-y",
                    &format!("-o{}", wd.display()),
                    &iso_abs.to_string_lossy(), "kernel", "initrd.img"])?;
    }
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run(&qemu_bin(), &refs)?;
    // Tunggu boot_completed lewat serial; TCG lambat, terbukti ~19 menit.
    let start = Instant::now();
    let batas = Duration::from_secs(boot_timeout_secs());
    loop {
        if let Ok(v) = guest_prop("sys.boot_completed") {
            if v.trim() == "1" { break; }
        }
        if start.elapsed() > batas {
            return Err(format!(
                "Android-x86 belum boot_completed dalam {}s (8.1/9.0 memang reboot di TCG; pakai 7.1-r5)",
                batas.as_secs()));
        }
        std::thread::sleep(Duration::from_secs(20));
    }
    let versi = guest_prop("ro.build.version.release").unwrap_or_default();
    let bypass = bypass_setup_wizard()?;
    Ok(format!("Android-x86 {} boot_completed=1 dalam {}s; {}",
               versi, start.elapsed().as_secs(), bypass))
}

pub fn stop() -> Result<String, String> {
    let pidfile = workdir().join("qemu.pid");
    if dry_run() {
        return Ok(format!("[dry-run] kill $(cat {})", pidfile.display()));
    }
    let pid = std::fs::read_to_string(&pidfile)
        .map_err(|e| format!("pidfile {}: {}", pidfile.display(), e))?;
    run("kill", &[pid.trim()])?;
    Ok(format!("QEMU (pid {}) dihentikan", pid.trim()))
}

pub fn focus() -> Result<String, String> {
    serial_cmd("dumpsys window | grep -i mCurrentFocus", Duration::from_secs(60))
        .map(|o| o.lines().find(|l| l.contains("mCurrentFocus"))
                  .unwrap_or("").trim().to_string())
}

fn json_str(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\":\"", key);
    let start = json.find(&pat)? + pat.len();
    let rest = &json[start..];
    rest.find('"').map(|e| rest[..e].to_string())
}
fn json_num(json: &str, key: &str) -> Option<i64> {
    let pat = format!("\"{}\":", key);
    let start = json.find(&pat)? + pat.len();
    let num: String = json[start..].chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-').collect();
    num.parse().ok()
}

/// Sajikan folder APK lewat http.server host agar guest bisa wget dari
/// 10.0.2.2 (gateway user-net QEMU) — jalur transfer yang terbukti.
fn serve_http(dir: &Path) -> Result<Child, String> {
    Command::new("python3")
        .args(["-m", "http.server", &http_port(), "--directory",
               &dir.to_string_lossy()])
        .stdout(Stdio::null()).stderr(Stdio::null())
        .spawn().map_err(|e| format!("http.server gagal: {}", e))
}

/// Tes APK NYATA di Android-x86 QEMU: cek minSdk <= 25, sajikan APK via
/// HTTP host, guest wget lewat serial, pm install, launch, verifikasi
/// fokus + pid. APK minSdk 26+ dilaporkan terblokir jujur.
pub fn test_apk_qemu_json(path: &str) -> String {
    let struktur = crate::apk::test_apk_json(path);
    let package = json_str(&struktur, "package").unwrap_or_default();
    let activity = json_str(&struktur, "main_activity").unwrap_or_default();
    let min_sdk = json_num(&struktur, "min_sdk");
    let nama_file = Path::new(path).file_name()
        .map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some(min) = min_sdk {
        if min > 25 {
            return format!(
                "{{\"mode\":\"qemu-nyata\",\"android_berjalan\":false,\"terblokir\":\"minSdk {} > 25: jalur QEMU TCG terbukti hanya Android-x86 7.1.2 (API 25); Android 8.1/9.0 reboot di TCG. APK ini butuh Android 8+ yang belum boot di jalur ini.\",\"struktur\":{}}}",
                min, struktur);
        }
    }
    if dry_run() {
        return format!(
            "{{\"mode\":\"dry-run\",\"struktur\":{},\"perintah\":[\
             \"python3 -m http.server {} --directory <folder-apk>\",\
             \"serial> ifconfig wifi_eth 10.0.2.15 netmask 255.255.255.0\",\
             \"serial> wget http://10.0.2.2:{}/{} -O /sdcard/{}\",\
             \"serial> pm install -r /sdcard/{}\",\
             \"serial> am start -n {}/{}\",\
             \"serial> dumpsys window | grep mCurrentFocus; pidof {}\"]}}",
            struktur, http_port(), http_port(), esc(&nama_file), esc(&nama_file),
            esc(&nama_file), esc(&package), esc(&activity), esc(&package));
    }
    let hasil = (|| -> Result<String, String> {
        let apk_abs = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
        let dir = apk_abs.parent().ok_or("folder APK tidak ada")?;
        let mut server = serve_http(dir)?;
        let r = (|| -> Result<String, String> {
            // Jaringan guest manual (terbukti): wifi_eth 10.0.2.15/24.
            let _ = serial_cmd("ifconfig wifi_eth 10.0.2.15 netmask 255.255.255.0",
                               Duration::from_secs(60));
            let dl = serial_cmd(
                &format!("wget http://10.0.2.2:{}/{} -O /sdcard/{}",
                         http_port(), nama_file, nama_file),
                Duration::from_secs(300))?;
            let inst = serial_cmd(&format!("pm install -r /sdcard/{}", nama_file),
                                  Duration::from_secs(600))?;
            if !inst.contains("Success") {
                return Err(format!("pm install tidak Success: {}",
                                   inst.trim().chars().take(500).collect::<String>()));
            }
            let comp = if activity.starts_with('.') || !activity.contains('/') {
                format!("{}/{}", package, activity)
            } else { activity.clone() };
            serial_cmd(&format!("am start -n {}", comp), Duration::from_secs(120))?;
            std::thread::sleep(Duration::from_secs(10));
            let fokus = focus()?;
            let pid = serial_cmd(&format!("pidof {}", package),
                                 Duration::from_secs(60))?;
            let _ = dl;
            Ok(format!("pm install Success; launch {}; fokus: {}; pidof: {}",
                       comp, fokus,
                       pid.lines().find(|l| l.trim().chars().all(|c| c.is_ascii_digit())
                                            && !l.trim().is_empty())
                          .unwrap_or("").trim()))
        })();
        let _ = server.kill();
        r
    })();
    match hasil {
        Ok(msg) => format!(
            "{{\"mode\":\"qemu-nyata\",\"android_berjalan\":true,\"hasil\":\"{}\",\"struktur\":{}}}",
            esc(&msg), struktur),
        Err(e) => format!(
            "{{\"mode\":\"qemu-nyata\",\"android_berjalan\":false,\"error\":\"{}\",\"doctor\":{},\"struktur\":{}}}",
            esc(&e), doctor_json(), struktur),
    }
}
