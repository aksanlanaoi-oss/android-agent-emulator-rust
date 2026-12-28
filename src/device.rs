//! Perangkat virtual: RAM, penyimpanan, baterai, jam, jaringan, boot, input.
use crate::apps::{self, BUILTINS};
use crate::framebuffer::FrameBuffer;
use crate::launcher::{self, TapTarget};
use crate::package::PackageManager;
use crate::vm::{demo_program, Vm};
use std::collections::HashMap;

pub struct VirtualDevice {
    pub booted: bool,
    pub ram_mb: u32,
    pub storage: HashMap<String, Vec<u8>>,
    pub battery: u8,
    pub clock_secs: u64,
    pub network_on: bool,
    pub fb: FrameBuffer,
    pub pm: PackageManager,
    pub vm: Vm,
    pub current_app: Option<String>,
    pub back_stack: Vec<String>,
    pub notes: Vec<String>,
    pub boot_log: Vec<String>,
}

impl VirtualDevice {
    pub fn new() -> Self {
        VirtualDevice {
            booted: false,
            ram_mb: 4096,
            storage: HashMap::new(),
            battery: 87,
            clock_secs: 9 * 3600 + 41 * 60,
            network_on: true,
            fb: FrameBuffer::new(),
            pm: PackageManager::new(),
            vm: Vm::new(65536),
            current_app: None,
            back_stack: Vec::new(),
            notes: Vec::new(),
            boot_log: Vec::new(),
        }
    }

    pub fn clock(&self) -> String {
        format!("{:02}:{:02}", (self.clock_secs / 3600) % 24, (self.clock_secs / 60) % 60)
    }

    pub fn boot(&mut self) -> Vec<String> {
        self.boot_log = vec![
            "bootloader virtual: ok".into(),
            format!("RAM {} MB: ok", self.ram_mb),
            "penyimpanan virtual: ok".into(),
            "framebuffer 720x1280: ok".into(),
            "jaringan virtual: aktif".into(),
        ];
        for app in BUILTINS {
            self.pm.install_builtin(app.id, app.name);
        }
        self.vm.run(&demo_program());
        self.boot_log.push(format!("VM uji: hasil {}", self.vm.log.join(",")));
        self.booted = true;
        self.render();
        self.boot_log.push("launcher siap".into());
        self.boot_log.clone()
    }

    pub fn tick(&mut self, secs: u64) {
        self.clock_secs += secs;
        if secs >= 600 && self.battery > 0 { self.battery -= 1; }
    }

    pub fn render(&mut self) {
        let clock = self.clock();
        match &self.current_app.clone() {
            None => launcher::render(&mut self.fb, self.battery, &clock),
            Some(id) => {
                let files: Vec<String> = self.storage.keys().cloned().collect();
                let lines = apps::screen_lines(id, self.battery, &self.notes, &files);
                apps::render(&mut self.fb, id, &lines);
                launcher::render_nav(&mut self.fb);
            }
        }
    }

    pub fn open_app(&mut self, id: &str) -> Result<(), String> {
        if !self.booted { return Err("perangkat belum boot".into()); }
        if !self.pm.packages.iter().any(|p| p.id == id) {
            return Err(format!("aplikasi {} tidak terpasang", id));
        }
        if let Some(cur) = &self.current_app { self.back_stack.push(cur.clone()); }
        self.current_app = Some(id.to_string());
        self.render();
        Ok(())
    }

    pub fn tap(&mut self, x: i32, y: i32) -> String {
        match launcher::hit_test(x, y) {
            TapTarget::Back => self.key("back"),
            TapTarget::Home => self.key("home"),
            TapTarget::Recents => format!("recents: {:?}", self.back_stack),
            TapTarget::App(i) if self.current_app.is_none() => {
                let id = BUILTINS[i].id.to_string();
                match self.open_app(&id) {
                    Ok(()) => format!("membuka {}", id),
                    Err(e) => e,
                }
            }
            _ => "tap tanpa target".to_string(),
        }
    }

    pub fn key(&mut self, name: &str) -> String {
        match name {
            "back" => {
                self.current_app = self.back_stack.pop();
                self.render();
                "back".into()
            }
            "home" => {
                self.current_app = None;
                self.render();
                "home".into()
            }
            other => format!("tombol {} diterima", other),
        }
    }

    pub fn input_text(&mut self, text: &str) -> String {
        if self.current_app.as_deref() == Some("com.virtual.notes") {
            self.notes.push(text.to_string());
            self.render();
            format!("catatan ditambah: {}", text)
        } else {
            format!("teks diterima: {}", text)
        }
    }

    pub fn ui_tree_json(&self) -> String {
        let files: Vec<String> = self.storage.keys().cloned().collect();
        let (screen, lines) = match &self.current_app {
            None => ("launcher".to_string(),
                     BUILTINS.iter().map(|a| a.name.to_string()).collect::<Vec<_>>()),
            Some(id) => (id.clone(), apps::screen_lines(id, self.battery, &self.notes, &files)),
        };
        let items: Vec<String> = lines.iter()
            .map(|l| format!("\"{}\"", l.replace('\\', "\\\\").replace('"', "\\\"")))
            .collect();
        format!(
            "{{\"screen\":\"{}\",\"battery\":{},\"clock\":\"{}\",\"items\":[{}]}}",
            screen, self.battery, self.clock(), items.join(",")
        )
    }
}
