//! Manajer paket virtual: manifest teks key=value, pasang/hapus/daftar aplikasi virtual.
#[derive(Clone, Debug)]
pub struct Package {
    pub id: String,
    pub name: String,
    pub version: String,
    pub builtin: bool,
}

pub struct PackageManager {
    pub packages: Vec<Package>,
}

impl PackageManager {
    pub fn new() -> Self { PackageManager { packages: Vec::new() } }

    pub fn install_builtin(&mut self, id: &str, name: &str) {
        self.packages.push(Package {
            id: id.to_string(), name: name.to_string(),
            version: "1.0".to_string(), builtin: true,
        });
    }

    /// Manifest virtual, contoh:
    /// id=com.contoh.app
    /// name=Contoh
    /// version=1.2
    pub fn install_manifest(&mut self, manifest: &str) -> Result<String, String> {
        let (mut id, mut name, mut version) = (String::new(), String::new(), "1.0".to_string());
        for line in manifest.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "id" => id = v.trim().to_string(),
                    "name" => name = v.trim().to_string(),
                    "version" => version = v.trim().to_string(),
                    _ => {}
                }
            }
        }
        if id.is_empty() || name.is_empty() {
            return Err("manifest wajib punya id dan name".to_string());
        }
        if self.packages.iter().any(|p| p.id == id) {
            return Err(format!("paket {} sudah terpasang", id));
        }
        self.packages.push(Package { id: id.clone(), name, version, builtin: false });
        Ok(id)
    }

    pub fn uninstall(&mut self, id: &str) -> Result<(), String> {
        match self.packages.iter().position(|p| p.id == id) {
            Some(i) if self.packages[i].builtin => Err("aplikasi bawaan tidak bisa dihapus".to_string()),
            Some(i) => { self.packages.remove(i); Ok(()) }
            None => Err(format!("paket {} tidak ditemukan", id)),
        }
    }

    pub fn list(&self) -> Vec<String> {
        self.packages.iter().map(|p| format!("{} {} v{}", p.id, p.name, p.version)).collect()
    }
}
