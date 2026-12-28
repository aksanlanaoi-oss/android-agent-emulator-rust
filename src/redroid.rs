//! Backend Android NYATA memakai redroid (Remote-Android, Apache-2.0):
//! Android AOSP asli berjalan di container Docker, dikendalikan lewat ADB,
//! sehingga aplikasi Android bisa dites secara real seperti di HP.
//!
//! Syarat host: Linux + Docker + kernel binder (binderfs). Di mesin tanpa
//! docker/binder, perintah real-* membalas diagnosis jujur (real-doctor),
//! bukan pura-pura berjalan. Mode kering: AAE_DRY_RUN=1 mencetak perintah
//! yang akan dijalankan tanpa mengeksekusinya.
use std::path::Path;
use std::process::Command;
use std::time::Duration;

pub fn image() -> String {
    std::env::var("AAE_REDROID_IMAGE")
        .unwrap_or_else(|_| "redroid/redroid:13.0.0-latest".into())
}
pub fn container() -> String {
    std::env::var("AAE_REDROID_CONTAINER").unwrap_or_else(|_| "aae-redroid".into())
}
pub fn port() -> String {
    std::env::var("AAE_REDROID_PORT").unwrap_or_else(|_| "5555".into())
}
pub fn serial() -> String { format!("localhost:{}", port()) }
fn dry_run() -> bool { std::env::var("AAE_DRY_RUN").map(|v| v == "1").unwrap_or(false) }

pub fn adb_path() -> String {
    if let Ok(p) = std::env::var("AAE_ADB") { return p; }
    let home = std::env::var("HOME").unwrap_or_default();
    let local = format!("{}/workspace/tools/platform-tools/adb", home);
    if Path::new(&local).exists() { return local; }
    "adb".into()
}

fn which(prog: &str) -> bool {
    Command::new("sh").arg("-c").arg(format!("command -v {}", prog))
        .output().map(|o| o.status.success()).unwrap_or(false)
}
fn binder_present() -> bool {
    Path::new("/dev/binder").exists()
        || Path::new("/dev/binderfs").exists()
        || std::fs::read_dir("/dev").map(|rd| rd.flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("binder")))
            .unwrap_or(false)
}
fn docker_daemon() -> bool {
    Command::new("docker").arg("info").output()
        .map(|o| o.status.success()).unwrap_or(false)
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

/// Diagnosis lingkungan: docker, daemon, binder, adb.
pub fn doctor_json() -> String {
    let docker = which("docker");
    let daemon = docker && docker_daemon();
    let binder = binder_present();
    let adb = Path::new(&adb_path()).exists() || which("adb");
    let ready = docker && daemon && binder && adb;
    format!(
        "{{\"backend\":\"redroid\",\"image\":\"{}\",\"container\":\"{}\",\"serial\":\"{}\",\
         \"docker_cli\":{},\"docker_daemon\":{},\"kernel_binder\":{},\"adb\":{},\"adb_path\":\"{}\",\
         \"android_nyata_siap\":{},\"langkah_host\":\"Di host Linux biasa: install Docker, muat modul binder (modprobe binder_linux devices=binder,hwbinder,vndbinder) atau pakai kernel dengan binderfs, install adb (platform-tools), lalu jalankan: aae real-boot\"}}",
        esc(&image()), esc(&container()), serial(), docker, daemon, binder, adb,
        esc(&adb_path()), ready)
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

fn adb(args: &[&str]) -> Result<String, String> {
    let mut full = vec!["-s".to_string(), serial()];
    full.extend(args.iter().map(|s| s.to_string()));
    let refs: Vec<&str> = full.iter().map(|s| s.as_str()).collect();
    run(&adb_path(), &refs)
}

fn ensure_ready() -> Result<(), String> {
    if dry_run() { return Ok(()); }
    if !which("docker") {
        return Err("docker tidak ada di mesin ini; Android nyata redroid butuh host Linux + Docker + kernel binder. Jalankan aae real-doctor".into());
    }
    if !docker_daemon() {
        return Err("daemon Docker tidak berjalan di mesin ini; Android nyata belum bisa boot di sini".into());
    }
    if !binder_present() {
        return Err("kernel binder (/dev/binder*) tidak ada di mesin ini; redroid tidak bisa jalan di sini".into());
    }
    Ok(())
}

/// Nyalakan container redroid dan tunggu Android selesai boot.
pub fn boot() -> Result<String, String> {
    ensure_ready()?;
    let data = std::env::var("AAE_REDROID_DATA").unwrap_or_else(|_| {
        format!("{}/.aae-redroid-data", std::env::var("HOME").unwrap_or_default())
    });
    let _ = std::fs::create_dir_all(&data);
    let port_map = format!("{}:5555", port());
    let vol = format!("{}:/data", data);
    // Hapus container lama bila ada (abaikan error).
    let _ = run("docker", &["rm", "-f", &container()]);
    run("docker", &["run", "-d", "--privileged", "--name", &container(),
        "-v", &vol, "-p", &port_map, &image(),
        "androidboot.use_memfd=1", "androidboot.redroid_gpu_mode=guest"])?;
    run(&adb_path(), &["connect", &serial()])?;
    if dry_run() { return Ok("dry-run: perintah boot redroid dicetak".into()); }
    // Tunggu sys.boot_completed=1, maksimal ~3 menit.
    for _ in 0..90 {
        if let Ok(v) = adb(&["shell", "getprop", "sys.boot_completed"]) {
            if v.trim() == "1" {
                return Ok(format!("Android nyata (redroid {}) boot selesai di {}",
                                  image(), serial()));
            }
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    Err("Android redroid belum selesai boot dalam 3 menit; cek: docker logs aae-redroid".into())
}

pub fn stop() -> Result<String, String> {
    run("docker", &["rm", "-f", &container()])
        .map(|_| format!("container {} dihentikan", container()))
}

pub fn install_apk(path: &str) -> Result<String, String> {
    adb(&["install", "-r", path])
}
pub fn launch(package: &str, activity: &str) -> Result<String, String> {
    let comp = if activity.starts_with('.') {
        format!("{}/{}", package, activity)
    } else if activity.contains('/') {
        activity.to_string()
    } else {
        format!("{}/{}", package, activity)
    };
    adb(&["shell", "am", "start", "-n", &comp])
}
pub fn tap(x: i32, y: i32) -> Result<String, String> {
    adb(&["shell", "input", "tap", &x.to_string(), &y.to_string()])
}
pub fn swipe(x1: i32, y1: i32, x2: i32, y2: i32, ms: i32) -> Result<String, String> {
    adb(&["shell", "input", "swipe", &x1.to_string(), &y1.to_string(),
          &x2.to_string(), &y2.to_string(), &ms.to_string()])
}
pub fn text(t: &str) -> Result<String, String> {
    adb(&["shell", "input", "text", &t.replace(' ', "%s")])
}
pub fn key(name: &str) -> Result<String, String> {
    let code = match name {
        "home" => "3", "back" => "4", "recents" => "187", "enter" => "66",
        other => other,
    };
    adb(&["shell", "input", "keyevent", code])
}
pub fn ui_dump() -> Result<String, String> {
    adb(&["shell", "uiautomator", "dump", "/sdcard/aae-ui.xml"])?;
    adb(&["shell", "cat", "/sdcard/aae-ui.xml"])
}
pub fn logcat(lines: i32) -> Result<String, String> {
    adb(&["logcat", "-d", "-t", &lines.to_string()])
}
pub fn screenshot(path: &str) -> Result<String, String> {
    if dry_run() {
        return Ok(format!("[dry-run] {} -s {} exec-out screencap -p > {}",
                          adb_path(), serial(), path));
    }
    let out = Command::new(adb_path())
        .args(["-s", &serial(), "exec-out", "screencap", "-p"]).output()
        .map_err(|e| format!("gagal screenshot: {}", e))?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err(format!("screenshot gagal: {}",
                           String::from_utf8_lossy(&out.stderr).trim()));
    }
    std::fs::write(path, &out.stdout).map_err(|e| e.to_string())?;
    Ok(format!("screenshot nyata tersimpan: {} ({} byte)", path, out.stdout.len()))
}

fn json_str(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\":\"", key);
    let start = json.find(&pat)? + pat.len();
    let rest = &json[start..];
    rest.find('"').map(|e| rest[..e].to_string())
}

/// Tes APK secara NYATA: analisis struktur + boot redroid + install +
/// launch + screenshot, laporan JSON. Di mesin tanpa docker/binder,
/// laporan jujur berisi diagnosis, bukan klaim berjalan.
pub fn test_apk_real_json(path: &str) -> String {
    let struktur = crate::apk::test_apk_json(path);
    let package = json_str(&struktur, "package").unwrap_or_default();
    let activity = json_str(&struktur, "main_activity").unwrap_or_default();
    if dry_run() {
        let boot = boot().unwrap_or_else(|e| e);
        let shot = screenshot("real-screenshot.png").unwrap_or_else(|e| e);
        return format!(
            "{{\"mode\":\"dry-run\",\"struktur\":{},\"perintah\":[\"{}\",\"adb install -r {}\",\"adb shell am start -n {}/{}\",\"{}\"]}}",
            struktur, esc(&boot), esc(path), esc(&package), esc(&activity), esc(&shot));
    }
    match ensure_ready() {
        Err(e) => format!(
            "{{\"mode\":\"nyata\",\"android_berjalan\":false,\"diagnosis\":\"{}\",\"doctor\":{},\"struktur\":{}}}",
            esc(&e), doctor_json(), struktur),
        Ok(()) => {
            let hasil = (|| -> Result<String, String> {
                boot()?;
                let inst = install_apk(path)?;
                let launch_out = launch(&package, &activity)?;
                std::thread::sleep(Duration::from_secs(3));
                let shot = screenshot("real-screenshot.png")?;
                Ok(format!("install: {}; launch: {}; {}",
                           inst.trim(), launch_out.trim(), shot))
            })();
            match hasil {
                Ok(msg) => format!(
                    "{{\"mode\":\"nyata\",\"android_berjalan\":true,\"hasil\":\"{}\",\"struktur\":{}}}",
                    esc(&msg), struktur),
                Err(e) => format!(
                    "{{\"mode\":\"nyata\",\"android_berjalan\":false,\"error\":\"{}\",\"struktur\":{}}}",
                    esc(&e), struktur),
            }
        }
    }
}
