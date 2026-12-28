# Riset Emulator Android di Linux (2026-12-28)

| Emulator | Lisensi | Cara kerja | Kelebihan | Kekurangan | AI agent |
|---|---|---|---|---|---|
| Android Emulator resmi (AVD) | Apache 2.0 + EULA Google untuk image | QEMU/KVM, image x86_64/ARM | Paling lengkap, Google services, API terbaru, ADB resmi | Berat RAM/disk, download image besar | **Terbaik**: ADB + uiautomator stabil |
| Waydroid | GPLv3 | Container LXC, LineageOS Android 13, Wayland | Nyaris native, gratis, aplikasi di jendela desktop | Butuh binder kernel + Wayland, belum tersertifikasi Google | Bagus bila host Wayland; ADB tersedia |
| redroid | Apache 2.0 (open source) | Docker container Android 8-14+, headless | Banyak instance, cocok server/CI | Butuh modul binder/ashmem, setup niche | **Terbaik headless/server** |
| Genymotion | Komersial, gratis personal | VirtualBox VM | QA rapi, sensor/GPS palsu | Lisensi berbayar untuk kerja, image terbaru berbayar | Bagus tapi lisensi |
| Anbox | GPLv3 (desktop lama); Anbox Cloud komersial Canonical | Container | Pelopor Waydroid | Desktop tak terawat | Cloud saja |
| Bliss OS / Android-x86 | Apache/GPL campuran | OS Android di PC/VM | Android penuh | Bukan emulator desktop praktis | Kurang |
| BlueStacks/MEmu/LDPlayer | Proprietary | Windows/macOS | Gaming | Tidak ada Linux resmi | Tidak |
| docker-android (budtmo) | MIT | Docker + emulator resmi + noVNC | Siap pakai CI | Image besar | Bagus |
| Appium + ADB | Apache 2.0 | Otomasi UI di atas emulator/perangkat | Standar otomasi | Bukan emulator | Pelengkap |

Kesimpulan: untuk AI agent di Linux, jalur realistis adalah emulator resmi/redroid/Waydroid sebagai mesin Android, dikendalikan lewat ADB + uiautomator. Proyek Rust ini adalah lapisan kendali itu.
