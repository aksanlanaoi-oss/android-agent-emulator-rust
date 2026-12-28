//! Android Agent Emulator — aplikasi emulator perangkat virtual Android-like
//! yang ditulis ulang dalam Rust (std-only) untuk AI agent.
//!
//! Batas jujur: ini emulator perangkat virtual dengan aplikasi virtual yang
//! berjalan di VM Rust-nya. Menjalankan APK Android asli membutuhkan kernel
//! Android + ART yang tidak ditulis ulang di sini.
mod agent;
mod apk;
mod apps;
mod device;
mod framebuffer;
mod launcher;
mod package;
mod qemu;
mod redroid;
mod vm;

use device::VirtualDevice;
use std::io::{BufRead, Read};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("demo");
    let mut dev = VirtualDevice::new();
    match cmd {
        "demo" => {
            for line in dev.boot() { println!("[boot] {}", line); }
            println!("Aplikasi terpasang:");
            for p in dev.pm.list() { println!("  {}", p); }
            let _ = dev.open_app("com.virtual.settings");
            println!("UI: {}", dev.ui_tree_json());
            dev.render();
            match dev.fb.save_ppm("screenshot.ppm") {
                Ok(()) => println!("screenshot tersimpan: screenshot.ppm (720x1280)"),
                Err(e) => eprintln!("gagal screenshot: {}", e),
            }
        }
        "agent-json" => {
            let stdin = std::io::stdin();
            for line in stdin.lock().lines() {
                if let Ok(l) = line {
                    if l.trim().is_empty() { continue; }
                    println!("{}", agent::handle(&mut dev, &l));
                }
            }
        }
        "agent-json-file" => {
            // file perintah: satu JSON per baris, balasan JSON per baris ke stdout.
            // Cocok untuk agent yang menulis file perintah lalu membaca hasil.
            let path = args.get(2).map(|s| s.as_str()).unwrap_or("perintah.jsonl");
            match std::fs::read_to_string(path) {
                Ok(content) => {
                    for line in content.lines() {
                        if line.trim().is_empty() { continue; }
                        println!("{}", agent::handle(&mut dev, line));
                    }
                }
                Err(e) => { eprintln!("gagal membaca {}: {}", path, e); std::process::exit(1); }
            }
        }
        "test-apk" => {
            // Fungsi utama: mengetes file APK yang dibuat, di dalam
            // aplikasi emulator virtual Rust ini (struktur + simulasi pasang).
            match args.get(2) {
                Some(path) => println!("{}", apk::test_apk_json(path)),
                None => { eprintln!("pakai: aae test-apk <file.apk>"); std::process::exit(2); }
            }
        }
        "install-manifest" => {
            let mut buf = String::new();
            let _ = std::io::stdin().read_to_string(&mut buf);
            dev.boot();
            match dev.pm.install_manifest(&buf) {
                Ok(id) => println!("terpasang: {}", id),
                Err(e) => eprintln!("gagal: {}", e),
            }
        }
        "real-doctor" => println!("{}", redroid::doctor_json()),
        "real-boot" => match redroid::boot() {
            Ok(m) => println!("{}", m),
            Err(e) => { eprintln!("{}", e); std::process::exit(1); }
        },
        "real-stop" => match redroid::stop() {
            Ok(m) => println!("{}", m),
            Err(e) => { eprintln!("{}", e); std::process::exit(1); }
        },
        "real-test-apk" => match args.get(2) {
            Some(path) => println!("{}", redroid::test_apk_real_json(path)),
            None => { eprintln!("pakai: aae real-test-apk <file.apk>"); std::process::exit(2); }
        },
        "real-screenshot" => {
            let path = args.get(2).map(|s| s.as_str()).unwrap_or("real-screenshot.png");
            match redroid::screenshot(path) {
                Ok(m) => println!("{}", m),
                Err(e) => { eprintln!("{}", e); std::process::exit(1); }
            }
        }
        "real-ui" => match redroid::ui_dump() {
            Ok(m) => println!("{}", m),
            Err(e) => { eprintln!("{}", e); std::process::exit(1); }
        },
        "real-logcat" => match redroid::logcat(200) {
            Ok(m) => println!("{}", m),
            Err(e) => { eprintln!("{}", e); std::process::exit(1); }
        },
        "qemu-doctor" => println!("{}", qemu::doctor_json()),
        "qemu-boot" => match args.get(2) {
            Some(iso) => match qemu::boot(iso) {
                Ok(msg) => println!("{}", msg),
                Err(e) => { eprintln!("{}", e); std::process::exit(1); }
            },
            None => { eprintln!("pakai: aae qemu-boot <android-x86_64-7.1-r5.iso>"); std::process::exit(2); }
        },
        "qemu-test-apk" => match args.get(2) {
            Some(path) => println!("{}", qemu::test_apk_qemu_json(path)),
            None => { eprintln!("pakai: aae qemu-test-apk <file.apk>"); std::process::exit(2); }
        },
        "qemu-stop" => match qemu::stop() {
            Ok(msg) => println!("{}", msg),
            Err(e) => { eprintln!("{}", e); std::process::exit(1); }
        },
        "qemu-focus" => match qemu::focus() {
            Ok(msg) => println!("{}", msg),
            Err(e) => { eprintln!("{}", e); std::process::exit(1); }
        },
        "qemu-shell" => match args.get(2) {
            Some(cmd) => match qemu::serial_cmd(cmd, std::time::Duration::from_secs(120)) {
                Ok(msg) => println!("{}", msg),
                Err(e) => { eprintln!("{}", e); std::process::exit(1); }
            },
            None => { eprintln!("pakai: aae qemu-shell \"<perintah guest>\""); std::process::exit(2); }
        },
        other => {
            eprintln!("perintah: demo | test-apk <file.apk> | qemu-doctor | qemu-boot <iso> | qemu-test-apk <file.apk> | qemu-focus | qemu-shell <cmd> | qemu-stop | real-doctor | real-boot | real-test-apk <file.apk> | real-stop | real-screenshot | real-ui | real-logcat | agent-json | agent-json-file <file> | install-manifest (diterima: {})", other);
            std::process::exit(2);
        }
    }
}
