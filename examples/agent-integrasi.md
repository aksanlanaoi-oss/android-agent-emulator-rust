# Integrasi AI Agent: Muse, Manus, Codex, dan agent lain

Emulator virtual Rust ini dirancang untuk dikendalikan AI agent seperti
**Muse, Manus, Codex**, dan agent CLI lain yang bisa menjalankan perintah
shell dan membaca/menulis JSON. Tidak ada SDK khusus: agent cukup memanggil
binary `aae` (Rust) atau cermin Python `scripts/aae_app.py`.

## Dua cara memanggil

### 1. stdin/stdout (interaktif, loop lihat–putuskan–sentuh)

```bash
aae agent-json
```

Agent menulis satu perintah JSON per baris ke stdin, membaca satu balasan
JSON per baris dari stdout. Cocok untuk agent yang menjaga proses tetap hidup.

### 2. File perintah (batch)

```bash
aae agent-json-file perintah.jsonl > hasil.jsonl
```

Agent menulis file `perintah.jsonl` (satu JSON per baris), menjalankan
perintah di atas, lalu membaca `hasil.jsonl`. Cocok untuk Muse, Manus,
dan Codex yang bekerja lewat file dan shell.

Cermin Python (logika sama, untuk mesin tanpa toolchain Rust):

```bash
python3 scripts/aae_app.py agent-json
python3 scripts/aae_app.py agent-json-file perintah.jsonl
```

## Perintah yang tersedia

| Perintah | Contoh | Fungsi |
|---|---|---|
| boot | `{"cmd":"boot"}` | Menyalakan perangkat virtual |
| ui | `{"cmd":"ui"}` | Lihat layar: struktur UI (layar, baterai, jam, item teks) |
| screenshot | `{"cmd":"screenshot","path":"layar.ppm"}` | Lihat layar: gambar framebuffer 720x1280 (PPM) |
| tap | `{"cmd":"tap","x":120,"y":300}` | Sentuh koordinat |
| text | `{"cmd":"text","text":"halo"}` | Input teks (di Catatan: menambah catatan) |
| key | `{"cmd":"key","name":"back"}` | Tombol back/home/recents |
| open | `{"cmd":"open","id":"com.virtual.settings"}` | Buka aplikasi |
| apps | `{"cmd":"apps"}` | Daftar aplikasi terpasang |
| install | `{"cmd":"install","manifest":"id=com.contoh.app\nname=Contoh\nversion=1.2"}` | Pasang paket virtual dari manifest |
| uninstall | `{"cmd":"uninstall","id":"com.contoh.app"}` | Hapus paket virtual |
| test-apk | `{"cmd":"test-apk","path":"aplikasi.apk"}` | **Tes file APK yang dibuat**: struktur, manifest, dex, tanda tangan, ABI, simulasi pasang; balasan `{"ok":true,"report":{...}}` |

Balasan selalu JSON: `{"ok":true,"result":"..."}` atau
`{"ok":false,"error":"..."}`. Perintah `ui` membalas
`{"ok":true,"ui":{"screen":...,"battery":...,"clock":...,"items":[...]}}`.

## Contoh: agent mengetes APK hasil build

Muse, Manus, atau Codex sesudah membangun APK cukup menjalankan:

```bash
aae test-apk build/app-release.apk
```

atau lewat JSON dalam sesi agent:

```jsonl
{"cmd":"boot"}
{"cmd":"test-apk","path":"build/app-release.apk"}
```

Laporan menyebut `valid`, package, versi, SDK, permission, activity
utama, dan `problems`/`warnings` (mis. tidak bertanda tangan, dex hilang,
ABI tidak cocok) supaya agent bisa memperbaiki build-nya lalu menguji lagi.

## Contoh sesi agent lengkap

```jsonl
{"cmd":"boot"}
{"cmd":"ui"}
{"cmd":"tap","x":120,"y":300}
{"cmd":"ui"}
{"cmd":"key","name":"home"}
{"cmd":"open","id":"com.virtual.notes"}
{"cmd":"text","text":"Belanja besok pagi"}
{"cmd":"screenshot","path":"layar.ppm"}
```

Pola kerja agent: `ui` untuk membaca layar sebagai teks terstruktur,
`screenshot` bila butuh gambar, lalu `tap`/`text`/`key` untuk bertindak,
ulangi sampai tujuan tercapai.

## Catatan batas

Aplikasi yang berjalan adalah aplikasi virtual di VM Rust emulator ini.
Penguji APK memeriksa struktur/isi APK dan mensimulasikan pemasangan di
emulator virtual ini; kode APK asli tidak dijalankan (butuh kernel
Android + ART yang tidak ditulis ulang di sini). Uji APK dilakukan di
aplikasi Rust ini, bukan di emulator lain.

## Backend QEMU Android-x86 (terbukti notebook CPU cloud, minSdk <= 25)

```bash
aae qemu-doctor
aae qemu-boot /mnt/workspace/android-qemu/android-x86_64-7.1-r5.iso
aae qemu-test-apk aplikasi.apk
printf '%s\n' '{"cmd":"qemu-doctor"}' '{"cmd":"qemu-test-apk","path":"aplikasi.apk"}' \
  '{"cmd":"qemu-shell","cmd_guest":"getprop sys.boot_completed"}' \
  '{"cmd":"qemu-focus"}' | aae agent-json
```

Android 7.1.2 boot ~19 menit di QEMU TCG tanpa KVM; kendali lewat serial
console (adb TCP offline, screendump tidak andal). APK minSdk 26+ terblokir
jujur: Android 8.1/9.0 reboot di TCG. Resep persis di README.
