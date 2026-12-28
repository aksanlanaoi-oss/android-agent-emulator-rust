//! Launcher Android-like: status bar, kisi ikon, navigasi back/home/recents.
use crate::apps::BUILTINS;
use crate::framebuffer::{rgb, FrameBuffer};

pub const NAV_Y: i32 = 1180;
pub const ICON: i32 = 120;
pub const GAP_X: i32 = 60;
pub const START_X: i32 = 60;
pub const START_Y: i32 = 240;
pub const COLS: i32 = 4;

pub fn icon_pos(index: usize) -> (i32, i32) {
    let i = index as i32;
    (START_X + (i % COLS) * (ICON + GAP_X), START_Y + (i / COLS) * (ICON + 110))
}

pub fn render(fb: &mut FrameBuffer, battery: u8, clock: &str) {
    fb.fill(rgb(10, 24, 48));
    // status bar
    fb.rect(0, 0, 720, 60, rgb(6, 14, 30));
    fb.text_bar(24, 18, clock, 3, rgb(255, 255, 255));
    fb.rect(600, 18, 80, 26, rgb(40, 60, 90));
    fb.rect(603, 21, (74 * battery as i32) / 100, 20, rgb(60, 220, 120));
    fb.text_bar(60, 120, "Emulator Virtual", 5, rgb(255, 255, 255));
    // ikon aplikasi
    for (i, app) in BUILTINS.iter().enumerate() {
        let (x, y) = icon_pos(i);
        fb.rect(x, y, ICON, ICON, rgb(app.color.0, app.color.1, app.color.2));
        fb.circle(x + ICON / 2, y + ICON / 2, 30, rgb(255, 255, 255));
        fb.text_bar(x, y + ICON + 16, app.name, 2, rgb(255, 255, 255));
    }
    render_nav(fb);
}

pub fn render_nav(fb: &mut FrameBuffer) {
    fb.rect(0, NAV_Y, 720, 100, rgb(6, 14, 30));
    // back (segitiga sederhana), home (lingkaran), recents (kotak)
    fb.rect(130, NAV_Y + 32, 44, 36, rgb(200, 210, 225));
    fb.circle(360, NAV_Y + 50, 24, rgb(200, 210, 225));
    fb.rect(546, NAV_Y + 30, 40, 40, rgb(200, 210, 225));
}

#[derive(Debug, PartialEq)]
pub enum TapTarget {
    App(usize),
    Back,
    Home,
    Recents,
    None,
}

pub fn hit_test(x: i32, y: i32) -> TapTarget {
    if y >= NAV_Y {
        return if x < 240 { TapTarget::Back } else if x < 480 { TapTarget::Home } else { TapTarget::Recents };
    }
    for i in 0..BUILTINS.len() {
        let (ix, iy) = icon_pos(i);
        if x >= ix && x < ix + ICON && y >= iy && y < iy + ICON {
            return TapTarget::App(i);
        }
    }
    TapTarget::None
}
