#!/usr/bin/env python3
"""Cermin Python dari aplikasi emulator virtual Rust (logika sama persis):
perangkat virtual, VM instruksi, framebuffer 720x1280, launcher, aplikasi
bawaan, manajer paket, API agent JSON. Untuk bukti uji di mesin tanpa Rust."""
import json
import os
import sys

W, H = 720, 1280
BUILTINS = [
    ("com.virtual.settings", "Pengaturan", (90, 100, 120)),
    ("com.virtual.files", "File", (245, 183, 0)),
    ("com.virtual.notes", "Catatan", (255, 220, 90)),
    ("com.virtual.browser", "Browser", (0, 150, 255)),
    ("com.virtual.gallery", "Galeri", (180, 80, 220)),
]
NAV_Y, ICON, GAP_X, START_X, START_Y, COLS = 1180, 120, 60, 60, 240, 4


FONT = {'A': ['01110', '10001', '10001', '11111', '10001', '10001', '10001'], 'B': ['11110', '10001', '10001', '11110', '10001', '10001', '11110'], 'C': ['01110', '10001', '10000', '10000', '10000', '10001', '01110'], 'D': ['11100', '10010', '10001', '10001', '10001', '10010', '11100'], 'E': ['11111', '10000', '10000', '11110', '10000', '10000', '11111'], 'F': ['11111', '10000', '10000', '11110', '10000', '10000', '10000'], 'G': ['01110', '10001', '10000', '10111', '10001', '10001', '01111'], 'H': ['10001', '10001', '10001', '11111', '10001', '10001', '10001'], 'I': ['01110', '00100', '00100', '00100', '00100', '00100', '01110'], 'J': ['00111', '00010', '00010', '00010', '00010', '10010', '01100'], 'K': ['10001', '10010', '10100', '11000', '10100', '10010', '10001'], 'L': ['10000', '10000', '10000', '10000', '10000', '10000', '11111'], 'M': ['10001', '11011', '10101', '10101', '10001', '10001', '10001'], 'N': ['10001', '11001', '10101', '10011', '10001', '10001', '10001'], 'O': ['01110', '10001', '10001', '10001', '10001', '10001', '01110'], 'P': ['11110', '10001', '10001', '11110', '10000', '10000', '10000'], 'Q': ['01110', '10001', '10001', '10001', '10101', '10010', '01101'], 'R': ['11110', '10001', '10001', '11110', '10100', '10010', '10001'], 'S': ['01111', '10000', '10000', '01110', '00001', '00001', '11110'], 'T': ['11111', '00100', '00100', '00100', '00100', '00100', '00100'], 'U': ['10001', '10001', '10001', '10001', '10001', '10001', '01110'], 'V': ['10001', '10001', '10001', '10001', '10001', '01010', '00100'], 'W': ['10001', '10001', '10001', '10101', '10101', '11011', '10001'], 'X': ['10001', '01010', '00100', '00100', '00100', '01010', '10001'], 'Y': ['10001', '01010', '00100', '00100', '00100', '00100', '00100'], 'Z': ['11111', '00001', '00010', '00100', '01000', '10000', '11111'], '0': ['01110', '10001', '10011', '10101', '11001', '10001', '01110'], '1': ['00100', '01100', '00100', '00100', '00100', '00100', '01110'], '2': ['01110', '10001', '00001', '00110', '01000', '10000', '11111'], '3': ['11111', '00010', '00100', '00010', '00001', '10001', '01110'], '4': ['00010', '00110', '01010', '10010', '11111', '00010', '00010'], '5': ['11111', '10000', '11110', '00001', '00001', '10001', '01110'], '6': ['00110', '01000', '10000', '11110', '10001', '10001', '01110'], '7': ['11111', '00001', '00010', '00100', '01000', '01000', '01000'], '8': ['01110', '10001', '10001', '01110', '10001', '10001', '01110'], '9': ['01110', '10001', '10001', '01111', '00001', '00010', '01100'], ':': ['00000', '00100', '00100', '00000', '00100', '00100', '00000'], '.': ['00000', '00000', '00000', '00000', '00000', '00110', '00110'], ',': ['00000', '00000', '00000', '00000', '00110', '00100', '01000'], '-': ['00000', '00000', '00000', '01110', '00000', '00000', '00000'], '/': ['00001', '00010', '00010', '00100', '01000', '01000', '10000'], '%': ['11001', '11010', '00010', '00100', '01000', '01011', '10011'], '(': ['00010', '00100', '01000', '01000', '01000', '00100', '00010'], ')': ['01000', '00100', '00010', '00010', '00010', '00100', '01000']}


class FrameBuffer:
    def __init__(self):
        self.px = bytearray(W * H * 3)

    def fill(self, c):
        self.px[:] = bytes(c) * (W * H)

    def rect(self, x, y, w, h, c):
        for yy in range(max(0, y), min(H, y + h)):
            base = (yy * W + max(0, x)) * 3
            seg = bytes(c) * max(0, min(W, x + w) - max(0, x))
            self.px[base:base + len(seg)] = seg

    def circle(self, cx, cy, r, c):
        for yy in range(cy - r, cy + r + 1):
            for xx in range(cx - r, cx + r + 1):
                if (xx - cx) ** 2 + (yy - cy) ** 2 <= r * r and 0 <= xx < W and 0 <= yy < H:
                    i = (yy * W + xx) * 3
                    self.px[i:i + 3] = bytes(c)

    def text_bar(self, x, y, text, scale, c):
        cx = x
        for ch in text:
            if ch == " ":
                cx += 6 * scale
                continue
            rows = FONT.get(ch.upper())
            if rows:
                for r, row in enumerate(rows):
                    for col, bit in enumerate(row):
                        if bit == "1":
                            self.rect(cx + col * scale, y + r * scale, scale, scale, c)
            cx += 7 * scale
            if cx > W - 40:
                break

    def save_ppm(self, path):
        with open(path, "wb") as f:
            f.write(f"P6\n{W} {H}\n255\n".encode())
            f.write(self.px)


class Vm:
    def __init__(self, cells=65536):
        self.regs = [0] * 8
        self.ram = [0] * cells
        self.log = []
        self.cycles = 0

    def run(self, prog):
        for op, a, b in prog:
            self.cycles += 1
            if op == "load":
                self.regs[a % 8] = b
            elif op == "add":
                self.regs[a % 8] += self.regs[b % 8]
            elif op == "store":
                self.ram[a] = self.regs[b % 8]
            elif op == "loadmem":
                self.regs[a % 8] = self.ram[b]
            elif op == "print":
                self.log.append(str(self.regs[a % 8]))
            elif op == "halt":
                break


class PackageManager:
    def __init__(self):
        self.packages = []

    def install_builtin(self, pid, name):
        self.packages.append({"id": pid, "name": name, "version": "1.0", "builtin": True})

    def install_manifest(self, manifest):
        d = {}
        for line in manifest.splitlines():
            if "=" in line:
                k, v = line.split("=", 1)
                d[k.strip()] = v.strip()
        if not d.get("id") or not d.get("name"):
            raise ValueError("manifest wajib punya id dan name")
        if any(p["id"] == d["id"] for p in self.packages):
            raise ValueError(f"paket {d['id']} sudah terpasang")
        self.packages.append({"id": d["id"], "name": d["name"],
                              "version": d.get("version", "1.0"), "builtin": False})
        return d["id"]

    def uninstall(self, pid):
        for i, p in enumerate(self.packages):
            if p["id"] == pid:
                if p["builtin"]:
                    raise ValueError("aplikasi bawaan tidak bisa dihapus")
                del self.packages[i]
                return
        raise ValueError(f"paket {pid} tidak ditemukan")

    def list(self):
        return [f"{p['id']} {p['name']} v{p['version']}" for p in self.packages]


def icon_pos(i):
    return (START_X + (i % COLS) * (ICON + GAP_X), START_Y + (i // COLS) * (ICON + 110))


class VirtualDevice:
    def __init__(self):
        self.booted = False
        self.ram_mb = 4096
        self.storage = {}
        self.battery = 87
        self.clock_secs = 9 * 3600 + 41 * 60
        self.network_on = True
        self.fb = FrameBuffer()
        self.pm = PackageManager()
        self.vm = Vm()
        self.current_app = None
        self.back_stack = []
        self.notes = []

    def clock(self):
        return f"{(self.clock_secs // 3600) % 24:02d}:{(self.clock_secs // 60) % 60:02d}"

    def boot(self):
        log = ["bootloader virtual: ok", f"RAM {self.ram_mb} MB: ok",
               "penyimpanan virtual: ok", "framebuffer 720x1280: ok",
               "jaringan virtual: aktif"]
        for pid, name, _ in BUILTINS:
            self.pm.install_builtin(pid, name)
        self.vm.run([("load", 0, 40), ("load", 1, 2), ("add", 0, 1),
                     ("store", 0, 0), ("loadmem", 2, 0), ("print", 2, 0), ("halt", 0, 0)])
        log.append(f"VM uji: hasil {','.join(self.vm.log)}")
        self.booted = True
        self.render()
        log.append("launcher siap")
        return log

    def screen_lines(self, pid):
        if pid == "com.virtual.settings":
            return ["Pengaturan", f"Baterai: {self.battery}%",
                    "Jaringan virtual: aktif", "Penyimpanan virtual: tersedia",
                    "Tentang: Emulator Virtual Rust 1.0"]
        if pid == "com.virtual.files":
            return ["File"] + (sorted(self.storage) or ["(kosong)"])
        if pid == "com.virtual.notes":
            return ["Catatan"] + (self.notes or ["Belum ada catatan. Ketik untuk menambah."])
        if pid == "com.virtual.browser":
            return ["Browser mini", "Alamat: about:virtual",
                    "Halaman virtual, tanpa internet asli."]
        if pid == "com.virtual.gallery":
            return ["Galeri", "Screenshot framebuffer tersimpan di sini."]
        return ["Aplikasi virtual"]

    def render_nav(self):
        self.fb.rect(0, NAV_Y, W, 100, (6, 14, 30))
        self.fb.rect(130, NAV_Y + 32, 44, 36, (200, 210, 225))
        self.fb.circle(360, NAV_Y + 50, 24, (200, 210, 225))
        self.fb.rect(546, NAV_Y + 30, 40, 40, (200, 210, 225))

    def render(self):
        if self.current_app is None:
            self.fb.fill((10, 24, 48))
            self.fb.rect(0, 0, W, 60, (6, 14, 30))
            self.fb.text_bar(24, 18, self.clock(), 3, (255, 255, 255))
            self.fb.rect(600, 18, 80, 26, (40, 60, 90))
            self.fb.rect(603, 21, 74 * self.battery // 100, 20, (60, 220, 120))
            self.fb.text_bar(60, 120, "Emulator Virtual", 5, (255, 255, 255))
            for i, (_, name, color) in enumerate(BUILTINS):
                x, y = icon_pos(i)
                self.fb.rect(x, y, ICON, ICON, color)
                self.fb.circle(x + ICON // 2, y + ICON // 2, 30, (255, 255, 255))
                self.fb.text_bar(x, y + ICON + 16, name, 2, (255, 255, 255))
        else:
            self.fb.fill((16, 18, 24))
            app = next((a for a in BUILTINS if a[0] == self.current_app), None)
            if app:
                self.fb.rect(0, 60, W, 110, app[2])
                self.fb.text_bar(36, 95, app[1], 5, (255, 255, 255))
            y = 230
            for line in self.screen_lines(self.current_app)[1:]:
                self.fb.rect(30, y - 14, 660, 74, (28, 32, 42))
                self.fb.text_bar(48, y, line, 3, (230, 235, 245))
                y += 96
                if y > 1120:
                    break
        self.render_nav()

    def open_app(self, pid):
        if not self.booted:
            raise ValueError("perangkat belum boot")
        if not any(p["id"] == pid for p in self.pm.packages):
            raise ValueError(f"aplikasi {pid} tidak terpasang")
        if self.current_app:
            self.back_stack.append(self.current_app)
        self.current_app = pid
        self.render()

    def tap(self, x, y):
        if y >= NAV_Y:
            return self.key("back" if x < 240 else "home" if x < 480 else "recents")
        if self.current_app is None:
            for i, (pid, _, _) in enumerate(BUILTINS):
                ix, iy = icon_pos(i)
                if ix <= x < ix + ICON and iy <= y < iy + ICON:
                    self.open_app(pid)
                    return f"membuka {pid}"
        return "tap tanpa target"

    def key(self, name):
        if name == "back":
            self.current_app = self.back_stack.pop() if self.back_stack else None
            self.render()
            return "back"
        if name == "home":
            self.current_app = None
            self.render()
            return "home"
        if name == "recents":
            return f"recents: {self.back_stack}"
        return f"tombol {name} diterima"

    def input_text(self, text):
        if self.current_app == "com.virtual.notes":
            self.notes.append(text)
            self.render()
            return f"catatan ditambah: {text}"
        return f"teks diterima: {text}"

    def ui(self):
        if self.current_app is None:
            return {"screen": "launcher", "battery": self.battery,
                    "clock": self.clock(), "items": [a[1] for a in BUILTINS]}
        return {"screen": self.current_app, "battery": self.battery,
                "clock": self.clock(), "items": self.screen_lines(self.current_app)}


def handle(dev, req):
    cmd = req.get("cmd", "")
    try:
        if cmd == "boot":
            return {"ok": True, "result": "; ".join(dev.boot())}
        if cmd == "apps":
            return {"ok": True, "result": "; ".join(dev.pm.list())}
        if cmd == "open":
            dev.open_app(req["id"])
            return {"ok": True, "result": f"membuka {req['id']}"}
        if cmd == "tap":
            return {"ok": True, "result": dev.tap(int(req.get("x", 0)), int(req.get("y", 0)))}
        if cmd == "key":
            return {"ok": True, "result": dev.key(req.get("name", "home"))}
        if cmd == "text":
            return {"ok": True, "result": dev.input_text(req.get("text", ""))}
        if cmd == "screenshot":
            path = req.get("path", "screenshot.ppm")
            dev.render()
            dev.fb.save_ppm(path)
            return {"ok": True, "result": f"screenshot tersimpan: {path}"}
        if cmd == "install":
            return {"ok": True, "result": dev.pm.install_manifest(req["manifest"])}
        if cmd == "uninstall":
            dev.pm.uninstall(req["id"])
            return {"ok": True, "result": f"dihapus {req['id']}"}
        if cmd == "ui":
            return {"ok": True, "ui": dev.ui()}
        if cmd == "test-apk":
            sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
            import apk_test
            return {"ok": True, "report": apk_test.test_apk(req.get("path", ""))}
        return {"ok": False, "error": f"perintah tidak dikenal: {cmd}"}
    except Exception as e:  # balasan agent selalu JSON
        return {"ok": False, "error": str(e)}


def main():
    cmd = sys.argv[1] if len(sys.argv) > 1 else "demo"
    dev = VirtualDevice()
    if cmd == "demo":
        for line in dev.boot():
            print(f"[boot] {line}")
        print("Aplikasi terpasang:")
        for p in dev.pm.list():
            print(f"  {p}")
        dev.open_app("com.virtual.settings")
        print("UI:", json.dumps(dev.ui(), ensure_ascii=False))
        dev.render()
        dev.fb.save_ppm("screenshot.ppm")
        print("screenshot tersimpan: screenshot.ppm (720x1280)")
    elif cmd == "agent-json":
        for line in sys.stdin:
            if line.strip():
                print(json.dumps(handle(dev, json.loads(line)), ensure_ascii=False), flush=True)
    elif cmd == "agent-json-file":
        path = sys.argv[2] if len(sys.argv) > 2 else "perintah.jsonl"
        with open(path, encoding="utf-8") as fh:
            for line in fh:
                if line.strip():
                    print(json.dumps(handle(dev, json.loads(line)), ensure_ascii=False), flush=True)
    else:
        print("perintah: demo | agent-json | agent-json-file <file>", file=sys.stderr)
        sys.exit(2)


if __name__ == "__main__":
    main()
