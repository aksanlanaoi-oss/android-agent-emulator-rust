#!/usr/bin/env python3
"""Penguji file APK untuk Android Agent Emulator.

Memeriksa struktur/isi APK: ZIP, AndroidManifest.xml biner (AXML),
classes.dex, resources.arsc, library native per ABI, tanda tangan META-INF,
ikon. Mensimulasikan pemasangan di emulator virtual dan melaporkan temuan.

Batas jujur: penguji ini memeriksa struktur/isi APK dan mensimulasikan
pemasangan di emulator virtual Rust ini. Ia TIDAK menjalankan kode APK asli
(kernel Android + ART tidak ditulis ulang di sini).
"""
import json
import os
import struct
import sys
import zipfile

KNOWN_ABIS = ("arm64-v8a", "armeabi-v7a", "armeabi", "x86_64", "x86", "mips64", "mips")
DANGEROUS_PERMISSIONS = {
    "android.permission.READ_SMS", "android.permission.SEND_SMS",
    "android.permission.READ_CONTACTS", "android.permission.ACCESS_FINE_LOCATION",
    "android.permission.RECORD_AUDIO", "android.permission.CAMERA",
    "android.permission.READ_CALL_LOG", "android.permission.CALL_PHONE",
    "android.permission.BIND_ACCESSIBILITY_SERVICE",
    "android.permission.SYSTEM_ALERT_WINDOW", "android.permission.REQUEST_INSTALL_PACKAGES",
}


def _u16(b, o):
    return struct.unpack_from("<H", b, o)[0]


def _u32(b, o):
    return struct.unpack_from("<I", b, o)[0]


def parse_string_pool(data, off):
    """String pool AXML (chunk 0x0001). Mengembalikan list string."""
    header_size = _u16(data, off + 2)
    count = _u32(data, off + 8)
    flags = _u32(data, off + 16)
    strings_start = _u32(data, off + 20)
    utf8 = bool(flags & 0x100)
    offsets = [_u32(data, off + header_size + 4 * i) for i in range(count)]
    base = off + strings_start
    out = []
    for rel in offsets:
        p = base + rel
        try:
            if utf8:
                # panjang utf16 (varint) lalu panjang utf8 (varint)
                for _ in range(2):
                    if data[p] & 0x80:
                        p += 2
                    else:
                        p += 1
                end = data.index(b"\x00", p)
                out.append(data[p:end].decode("utf-8", "replace"))
            else:
                n = _u16(data, p)
                p += 2
                if n & 0x8000:
                    n = ((n & 0x7FFF) << 16) | _u16(data, p)
                    p += 2
                out.append(data[p:p + 2 * n].decode("utf-16-le", "replace"))
        except Exception:
            out.append("")
    return out


def parse_axml(data):
    """Parse AndroidManifest.xml biner. Mengembalikan dict elemen."""
    if len(data) < 8 or _u16(data, 0) != 0x0003:
        raise ValueError("bukan AXML biner (magic tidak cocok)")
    strings = []
    elements = []  # (nama, {atribut: nilai}, [anak langsung tidak dilacak])
    stack = []
    off = 8
    while off + 8 <= len(data):
        ctype = _u16(data, off)
        header_size = _u16(data, off + 2)
        size = _u32(data, off + 4)
        if size < 8:
            break
        if ctype == 0x0001:  # string pool
            strings = parse_string_pool(data, off)
        elif ctype == 0x0102:  # start element
            name_idx = _u32(data, off + 20)
            attr_start = _u16(data, off + 24)
            attr_count = _u16(data, off + 28)
            el_name = strings[name_idx] if name_idx < len(strings) else "?"
            attrs = {}
            for i in range(attr_count):
                a = off + 16 + attr_start + 20 * i
                if a + 20 > off + size:
                    break
                a_name_idx = _u32(data, a + 4)
                raw_idx = _u32(data, a + 8)
                v_type = data[a + 15]
                v_data = _u32(data, a + 16)
                a_name = strings[a_name_idx] if a_name_idx < len(strings) else "?"
                if raw_idx != 0xFFFFFFFF and raw_idx < len(strings):
                    value = strings[raw_idx]
                elif v_type == 0x03 and v_data < len(strings):  # string
                    value = strings[v_data]
                elif v_type == 0x12:  # boolean
                    value = bool(v_data)
                elif v_type in (0x10, 0x11):  # int dec/hex
                    value = v_data if v_data < 0x80000000 else v_data - 0x100000000
                elif v_type == 0x01:  # reference
                    value = "@%08x" % v_data
                else:
                    value = v_data
                attrs[a_name] = value
            el = {"name": el_name, "attrs": attrs, "children": []}
            if stack:
                stack[-1]["children"].append(el)
            else:
                elements.append(el)
            stack.append(el)
        elif ctype == 0x0103:  # end element
            if stack:
                stack.pop()
        off += size
    return elements[0] if elements else {"name": "?", "attrs": {}, "children": []}


def find_all(el, name):
    out = [el] if el["name"] == name else []
    for c in el["children"]:
        out.extend(find_all(c, name))
    return out


def test_apk(path):
    report = {
        "file": os.path.abspath(path),
        "valid": False,
        "size_bytes": os.path.getsize(path) if os.path.exists(path) else 0,
        "package": None, "version_code": None, "version_name": None,
        "min_sdk": None, "target_sdk": None, "max_sdk": None,
        "permissions": [], "activities": [], "main_activity": None,
        "dex": [], "has_resources_arsc": False, "native_abis": [],
        "signed": False, "signature_files": [], "icons": [],
        "file_count": 0, "problems": [], "warnings": [],
        "simulated_install": None,
    }
    if not os.path.exists(path):
        report["problems"].append("file tidak ditemukan")
        return report
    try:
        zf = zipfile.ZipFile(path)
    except zipfile.BadZipFile:
        report["problems"].append("bukan file ZIP/APK yang valid")
        return report
    names = zf.namelist()
    report["file_count"] = len(names)
    name_set = set(names)

    # classes.dex (+ multidex)
    for n in sorted(names):
        base = os.path.basename(n)
        if base.startswith("classes") and base.endswith(".dex") and "/" not in n:
            head = zf.read(n)[:16]
            magic_ok = head[:4] == b"dex\n"
            version = head[4:7].decode("ascii", "replace") if magic_ok else None
            report["dex"].append({
                "name": n, "size": zf.getinfo(n).file_size,
                "magic_ok": magic_ok, "dex_version": version,
            })
            if not magic_ok:
                report["problems"].append("%s: magic dex tidak valid" % n)
    if not report["dex"]:
        report["problems"].append("classes.dex hilang (tidak ada kode aplikasi)")

    report["has_resources_arsc"] = "resources.arsc" in name_set
    if not report["has_resources_arsc"]:
        report["warnings"].append("resources.arsc tidak ada (APK tanpa resource terkompilasi)")

    abis = sorted({n.split("/")[1] for n in names
                   if n.startswith("lib/") and len(n.split("/")) > 2})
    report["native_abis"] = abis
    unknown = [a for a in abis if a not in KNOWN_ABIS]
    if unknown:
        report["warnings"].append("ABI native tidak dikenal: %s" % ", ".join(unknown))
    if abis and "arm64-v8a" not in abis and "armeabi-v7a" not in abis:
        report["warnings"].append(
            "tidak ada library ARM (%s): tidak jalan di HP ARM biasa" % ", ".join(abis))

    sig = [n for n in names if n.startswith("META-INF/")
           and n.upper().endswith((".RSA", ".DSA", ".EC", ".SF"))]
    report["signature_files"] = sig
    report["signed"] = bool(sig)
    if not sig:
        report["problems"].append("tidak bertanda tangan (META-INF/*.RSA|SF tidak ada)")

    report["icons"] = [n for n in names
                       if "mipmap" in n and n.endswith((".png", ".webp", ".xml"))][:10]

    # Manifest
    if "AndroidManifest.xml" not in name_set:
        report["problems"].append("AndroidManifest.xml hilang")
    else:
        try:
            root = parse_axml(zf.read("AndroidManifest.xml"))
            attrs = root["attrs"]
            report["package"] = attrs.get("package")
            report["version_code"] = attrs.get("versionCode")
            report["version_name"] = attrs.get("versionName")
            for sdk in find_all(root, "uses-sdk"):
                report["min_sdk"] = sdk["attrs"].get("minSdkVersion")
                report["target_sdk"] = sdk["attrs"].get("targetSdkVersion")
                report["max_sdk"] = sdk["attrs"].get("maxSdkVersion")
            report["permissions"] = sorted({
                p["attrs"].get("name") for p in find_all(root, "uses-permission")
                if p["attrs"].get("name")})
            for act in find_all(root, "activity") + find_all(root, "activity-alias"):
                aname = act["attrs"].get("name")
                if not aname:
                    continue
                report["activities"].append(aname)
                for filt in act["children"]:
                    if filt["name"] != "intent-filter":
                        continue
                    actions = {a["attrs"].get("name") for a in filt["children"]
                               if a["name"] == "action"}
                    cats = {c["attrs"].get("name") for c in filt["children"]
                            if c["name"] == "category"}
                    if ("android.intent.action.MAIN" in actions
                            and "android.intent.category.LAUNCHER" in cats):
                        report["main_activity"] = aname
            if not report["package"]:
                report["problems"].append("package tidak terbaca dari manifest")
            if not report["main_activity"]:
                report["warnings"].append(
                    "activity utama (MAIN/LAUNCHER) tidak ditemukan: "
                    "aplikasi mungkin tidak muncul di launcher")
            dangerous = [p for p in report["permissions"] if p in DANGEROUS_PERMISSIONS]
            if dangerous:
                report["warnings"].append(
                    "permission sensitif: %s" % ", ".join(dangerous))
        except Exception as e:
            report["problems"].append("manifest gagal di-parse: %s" % e)

    report["valid"] = not report["problems"]
    report["simulated_install"] = {
        "emulator": "Android Agent Emulator (virtual, Rust)",
        "result": "terpasang (simulasi)" if report["valid"] else "ditolak (simulasi)",
        "package": report["package"],
        "launch_activity": report["main_activity"],
        "note": "simulasi struktur di emulator virtual Rust; kode APK asli tidak dijalankan",
    }
    return report



def main(argv):
    if len(argv) < 3 or argv[1] != "test-apk":
        print("pakai: apk_test.py test-apk <file.apk>", file=sys.stderr)
        return 2
    print(json.dumps(test_apk(argv[2]), indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
