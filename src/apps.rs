//! Aplikasi bawaan virtual: Pengaturan, File, Catatan, Browser mini, Galeri.
use crate::framebuffer::{rgb, FrameBuffer};

pub struct BuiltinApp {
    pub id: &'static str,
    pub name: &'static str,
    pub color: (u8, u8, u8),
}

pub const BUILTINS: &[BuiltinApp] = &[
    BuiltinApp { id: "com.virtual.settings", name: "Pengaturan", color: (90, 100, 120) },
    BuiltinApp { id: "com.virtual.files", name: "File", color: (245, 183, 0) },
    BuiltinApp { id: "com.virtual.notes", name: "Catatan", color: (255, 220, 90) },
    BuiltinApp { id: "com.virtual.browser", name: "Browser", color: (0, 150, 255) },
    BuiltinApp { id: "com.virtual.gallery", name: "Galeri", color: (180, 80, 220) },
];

pub fn find(id: &str) -> Option<&'static BuiltinApp> {
    BUILTINS.iter().find(|a| a.id == id)
}

/// Baris isi layar aplikasi (teks asli untuk struktur UI agent).
pub fn screen_lines(id: &str, battery: u8, notes: &[String], files: &[String]) -> Vec<String> {
    match id {
        "com.virtual.settings" => vec![
            "Pengaturan".into(),
            format!("Baterai: {}%", battery),
            "Jaringan virtual: aktif".into(),
            "Penyimpanan virtual: tersedia".into(),
            "Tentang: Emulator Virtual Rust 1.0".into(),
        ],
        "com.virtual.files" => {
            let mut v = vec!["File".to_string()];
            if files.is_empty() { v.push("(kosong)".into()); }
            v.extend(files.iter().cloned());
            v
        }
        "com.virtual.notes" => {
            let mut v = vec!["Catatan".to_string()];
            if notes.is_empty() { v.push("Belum ada catatan. Ketik untuk menambah.".into()); }
            v.extend(notes.iter().cloned());
            v
        }
        "com.virtual.browser" => vec![
            "Browser mini".into(),
            "Alamat: about:virtual".into(),
            "Halaman virtual, tanpa internet asli.".into(),
        ],
        "com.virtual.gallery" => vec![
            "Galeri".into(),
            "Screenshot framebuffer tersimpan di sini.".into(),
        ],
        _ => vec!["Aplikasi virtual".into()],
    }
}

pub fn render(fb: &mut FrameBuffer, id: &str, lines: &[String]) {
    fb.fill(rgb(16, 18, 24));
    if let Some(app) = find(id) {
        fb.rect(0, 60, 720, 110, rgb(app.color.0, app.color.1, app.color.2));
        fb.text_bar(36, 95, app.name, 5, rgb(255, 255, 255));
    }
    let mut y = 230;
    for line in lines.iter().skip(1) {
        fb.rect(30, y - 14, 660, 74, rgb(28, 32, 42));
        fb.text_bar(48, y, line, 3, rgb(230, 235, 245));
        y += 96;
        if y > 1120 { break; }
    }
}
