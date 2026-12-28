# Android Agent Emulator (Rust)

> English summary: a std-only Rust Android-like virtual device emulator
> with an APK tester and real-Android backends (QEMU Android-x86 TCG,
> proven boot + APK install/launch for minSdk <= 25, and redroid),
> controlled by AI agents (Muse, Manus, Codex) over a JSON API.

Aplikasi emulator perangkat virtual Android-like yang **ditulis ulang dalam
bahasa Rust** (std-only, tanpa dependensi), dirancang untuk dikendalikan
**AI agent seperti Muse, Manus, dan Codex** lewat API JSON generik.

## Fungsi utama: mengetes file APK yang dibuat

Emulator ini dipakai untuk **mengetes file APK hasil build**, langsung di
dalam aplikasi emulator virtual Rust ini:

```bash
aae test-apk aplikasi.apk
# cermin Python (mesin tanpa toolchain Rust):
python3 scripts/apk_test.py test-apk aplikasi.apk
```

Penguji APK (`src/apk.rs`) membaca APK sebagai ZIP (central directory
di-parse sendiri, entri DEFLATE di-inflate std-only), mem-parse
AndroidManifest.xml biner (package, versionCode/Name, min/target SDK,
permission, activity utama), memeriksa header classes.dex, resources.arsc,
library native per ABI, tanda tangan META-INF, dan ikon, lalu
mensimulasikan pemasangan di emulator virtual. Laporan JSON menyebut
valid/tidak dan temuan masalah: manifest hilang, dex hilang, tidak
bertanda tangan, ABI tidak cocok, permission sensitif.

Agent juga bisa menguji lewat JSON:
`{"cmd":"test-apk","path":"aplikasi.apk"}` membalas
`{"ok":true,"report":{...}}`.

## Yang ada di dalam emulator

- **Perangkat virtual**: RAM 4 GB, penyimpanan virtual, baterai, jam,
  jaringan virtual, framebuffer layar 720x1280.
- **VM instruksi** (`src/vm.rs`): 8 register, RAM virtual, program aplikasi
  virtual berjalan di VM ini.
- **Boot sequence**: bootloader, cek RAM/penyimpanan/framebuffer, uji VM,
  launcher siap.
- **Launcher Android-like**: status bar (jam + baterai), kisi ikon aplikasi,
  navigasi back/home/recents.
- **Aplikasi bawaan virtual**: Pengaturan, File, Catatan, Browser mini,
  Galeri.
- **Manajer paket**: membaca manifest paket virtual (`id`, `name`,
  `version`), memasang dan menghapus aplikasi virtual.
- **Input**: sentuh/klik koordinat, teks, tombol back/home/recents.
- **Screenshot**: framebuffer ke file PPM 720x1280, teks layar digambar
  dengan font bitmap 5x7.
- **API agent JSON**: lihat layar (struktur UI + screenshot), sentuh, teks,
  buka aplikasi, pasang/hapus paket — lewat stdin/stdout (`agent-json`)
  atau file perintah (`agent-json-file perintah.jsonl`).

## Dukungan AI agent: Muse, Manus, Codex

Agent apa pun yang bisa menjalankan shell dan JSON bisa mengendalikan
emulator ini, termasuk **Muse, Manus, dan Codex**. Contoh pemanggilan CLI
dan JSON lengkap ada di `examples/agent-integrasi.md`.

```bash
aae demo                              # boot + daftar aplikasi + screenshot
aae agent-json                        # perintah JSON per baris via stdin/stdout
aae agent-json-file perintah.jsonl    # perintah JSON dari file
```

## Struktur modul Rust

- `src/main.rs` — CLI: demo, agent-json, agent-json-file, install-manifest
- `src/device.rs` — perangkat virtual, boot, input, struktur UI
- `src/vm.rs` — VM instruksi sederhana
- `src/framebuffer.rs` — layar 720x1280, font 5x7, simpan PPM
- `src/launcher.rs` — status bar, ikon, navigasi, hit-test sentuh
- `src/apps.rs` — aplikasi bawaan virtual
- `src/package.rs` — manajer paket virtual
- `src/agent.rs` — API agent JSON
- `src/apk.rs` — penguji file APK (ZIP + AXML + dex + simulasi pasang)
- `src/redroid.rs` — backend Android nyata redroid + ADB (butuh Docker + binder)
- `src/qemu.rs` — backend Android nyata QEMU TCG + Android-x86 7.1 (terbukti notebook CPU cloud, minSdk <= 25)

## Build dan cermin Python

```bash
cargo build --release   # butuh toolchain Rust
./target/release/aae demo
```

Toolchain Rust 1.101.0 terpasang di `~/.cargo/bin`; aplikasi
**terkompilasi dan teruji jalan** (`cargo build --release`).
`scripts/aae_app.py` adalah cermin Python dengan logika yang sama persis
dan sudah diuji nyata (boot, launcher, buka Pengaturan, tap ikon, catatan,
pasang/hapus paket, screenshot, agent JSON stdin dan file perintah).

## Batas jujur

Ini emulator perangkat virtual Android-like yang ditulis ulang dalam Rust.
Aplikasi virtual berjalan di VM Rust-nya. Penguji APK memeriksa
struktur/isi APK dan mensimulasikan pemasangan di emulator virtual ini;
**kode APK asli tidak dijalankan**: itu membutuhkan kernel Android + ART
(Android Runtime) yang tidak realistis ditulis ulang di sini. Uji APK
dilakukan di aplikasi Rust ini, bukan di emulator lain.

Lisensi MIT. Semua kode orisinal.

## Backend Android NYATA (redroid) — tes seperti HP

Agar aplikasi Android dites **secara real seperti HP**, aplikasi Rust ini
punya backend nyata memakai **redroid** (Remote-Android, Apache-2.0;
image berisi Android AOSP) yang berjalan di container Docker dan
dikendalikan lewat ADB (`src/redroid.rs`):

```bash
aae real-doctor                 # diagnosis docker/daemon/binder/adb
aae real-boot                   # nyalakan Android nyata, tunggu boot selesai
aae real-test-apk aplikasi.apk  # install + launch + screenshot, laporan JSON
aae real-screenshot             # screenshot layar nyata (PNG)
aae real-ui                     # dump struktur UI nyata (uiautomator)
aae real-logcat                 # logcat
aae real-stop                   # hentikan container
AAE_DRY_RUN=1 aae real-test-apk aplikasi.apk   # cetak perintah tanpa eksekusi
```

Agent JSON: `real-doctor`, `real-boot`, `real-test-apk`, `real-tap`,
`real-swipe`, `real-text`, `real-key`, `real-screenshot`, `real-ui`,
`real-logcat`, `real-stop` — untuk Muse, Manus, dan Codex.

Syarat host Linux biasa:

```bash
# 1. Docker terpasang dan daemon berjalan
# 2. Kernel binder: modul binder_linux / binderfs
sudo modprobe binder_linux devices="binder,hwbinder,vndbinder"
# 3. adb dari platform-tools resmi Google
# 4. Jalankan:
aae real-boot
aae real-test-apk aplikasi.apk
```

Container dijalankan aplikasi ini persis:
`docker run -d --privileged --name aae-redroid -v ~/.aae-redroid-data:/data -p 5555:5555 redroid/redroid:13.0.0-latest androidboot.use_memfd=1 androidboot.redroid_gpu_mode=guest`,
lalu `adb connect localhost:5555` dan menunggu `sys.boot_completed=1`.

### Batas mesin pengembangan ini (terbukti)

VM pengembangan saat ini: tidak ada `/dev/kvm`, `/dev/binder*`,
`/dev/ashmem`, tidak ada flag vmx/svm, Docker tidak terpasang. Karena itu
redroid dan emulator resmi berakselerasi tidak bisa boot di VM ini;
`aae real-doctor` melaporkannya apa adanya dan `real-test-apk` membalas
diagnosis, bukan klaim berjalan. adb resmi sudah dipasang di
`~/workspace/tools/platform-tools/adb`. Di host Linux yang memenuhi
syarat di atas, backend yang sama menjalankan Android nyata.

## Backend Android NYATA (QEMU Android-x86) — TERBUKTI di notebook CPU cloud

Jalur Android nyata yang sudah **terbukti boot dan mengetes APK asli**
tanpa KVM dan tanpa binder kernel, di CPU notebook CPU cloud
(16 core, RAM 28 GB, root, Ubuntu 22.04). Backend-nya `src/qemu.rs`:

```bash
aae qemu-doctor                       # diagnosis qemu/7z/python3/ISO + batas
aae qemu-boot android-x86_64-7.1-r5.iso   # boot Android nyata, tunggu siap
aae qemu-test-apk aplikasi.apk        # install + launch + verifikasi fokus/pid
aae qemu-focus                        # activity yang sedang fokus (serial)
aae qemu-shell "getprop sys.boot_completed"  # perintah shell guest via serial
aae qemu-stop
AAE_DRY_RUN=1 aae qemu-boot <iso>     # cetak resep tanpa eksekusi
```

Agent JSON: `qemu-doctor`, `qemu-boot` (`{"iso":...}`), `qemu-test-apk`
(`{"path":...}`), `qemu-focus`, `qemu-shell` (`{"cmd_guest":...}`),
`qemu-stop` — untuk Muse, Manus, dan Codex.

### Resep persis yang terbukti (notebook CPU cloud)

```bash
apt-get update && apt-get install -y qemu-system-x86 adb p7zip-full socat
# qemu 6.2.0, adb 28.0.2. ISO resmi SourceForge android-x86:
#   android-x86_64-7.1-r5.iso (879M)  <- yang berhasil
#   android-x86_64-8.1-r6.iso, android-x86_64-9.0-r2.iso <- reboot di TCG
mkdir -p /mnt/workspace/android-qemu && cd /mnt/workspace/android-qemu
7z x -y android-x86_64-7.1-r5.iso kernel initrd.img
qemu-system-x86_64 -accel tcg,thread=multi -cpu max -m 4096 -smp 4 \
  -kernel kernel -initrd initrd.img \
  -append "root=/dev/ram0 SRC= DATA= console=ttyS0" \
  -cdrom android-x86_64-7.1-r5.iso -boot d \
  -display none -vga std \
  -netdev user,id=net0,hostfwd=tcp::5555-:5555 -device e1000,netdev=net0 \
  -serial unix:serial.sock,server,nowait \
  -monitor unix:monitor.sock,server,nowait -daemonize -pidfile qemu.pid
```

`aae qemu-boot <iso>` menjalankan persis resep itu (workdir otomatis
`/mnt/workspace/android-qemu` bila ada, selain itu `.aae-qemu`; ubah
dengan `AAE_QEMU_WORKDIR`), lalu menunggu `getprop sys.boot_completed=1`
lewat serial console — terbukti **~19 menit** di TCG — kemudian melewati
SetupWizard lewat serial dan memverifikasi launcher fokus:

```bash
settings put global device_provisioned 1
settings put secure user_setup_complete 1
pm disable com.google.android.setupwizard
am start -a android.intent.action.MAIN -c android.intent.category.HOME
# dumpsys window: mCurrentFocus = launcher3
```

`aae qemu-test-apk <file.apk>` menyajikan folder APK lewat
`python3 -m http.server` di host, lalu guest mengambilnya lewat serial:

```bash
ifconfig wifi_eth 10.0.2.15 netmask 255.255.255.0
wget http://10.0.2.2:8000/app.apk -O /sdcard/app.apk
pm install -r /sdcard/app.apk        # terbukti: Success (F-Droid)
am start -n <package>/<activity>      # verifikasi dumpsys fokus + pidof
```

Bukti nyata di notebook CPU cloud: Android 7.1.2 `boot_completed=1`,
SetupWizard bypass, launcher3 fokus, **F-Droid (minSdk 24)
`pm install` Success dan launch terverifikasi fokus + pid**.

### Batas jalur QEMU ini

- **minSdk <= 25 saja.** Android yang boot adalah 7.1.2 (API 25).
  Android-x86 8.1 dan 9.0 reboot di tengah boot di TCG (watchdog
  system_server kalah cepat dari emulasi software). APK minSdk 26 butuh Android 8+ yang **belum boot**
  di jalur ini; `qemu-test-apk` melaporkannya terblokir apa adanya.
  APK arm64 minSdk 24 masuk batas jalur ini (tetapi ABI-nya
  arm64-v8a, sedangkan guest ini x86_64 — library native arm64 tidak
  jalan di guest x86_64).
- Grafis screendump QEMU tidak andal (layar hitam walau Display ON,
  `screencap` guest 0 byte) dan adb TCP tetap offline; **serial
  console adalah jalur kendali** (getprop/settings/pm/am/dumpsys).
- Boot lambat (~19 menit) karena TCG tanpa KVM. GPU tidak membantu
  hambatan ini dan tidak dipakai.
- Varian append `HWACCEL=0` bukan yang berhasil; resep di atas persis
  run yang sukses.
