#!/usr/bin/env python3
"""Pendamping Python aae: perintah sama persis dengan CLI Rust, untuk bukti uji
saat toolchain Rust belum ada. Stdlib saja."""
import json, os, subprocess, sys
ADB=os.environ.get("ADB","adb"); DRY=os.environ.get("AAE_DRY_RUN")=="1"
def run_adb(args):
    full=(["-s",os.environ["AAE_SERIAL"]] if os.environ.get("AAE_SERIAL") else [])+args
    if DRY: return f"[dry-run] {ADB} {' '.join(full)}"
    r=subprocess.run([ADB]+full,capture_output=True,text=True)
    out=(r.stdout+r.stderr).strip()
    if r.returncode: raise RuntimeError(out)
    return out
def shell(*p): return run_adb(["shell",*p])
def cmd(name,a):
    if name=="list-devices": return run_adb(["devices","-l"])
    if name=="boot":
        emu=os.environ.get("ANDROID_EMULATOR","emulator")
        args=["-avd",a[0],"-no-snapshot-save"]+(["-no-window"] if "--headless" in a else [])
        if DRY: return f"[dry-run] {emu} {' '.join(args)}"
        subprocess.Popen([emu]+args,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        return cmd("wait-boot",[])
    if name=="wait-boot":
        import time
        for _ in range(120):
            if shell("getprop","sys.boot_completed").strip()=="1": return "siap"
            time.sleep(2)
        raise RuntimeError("timeout")
    if name=="screenshot":
        p=a[0] if a else "/tmp/aae-screen.png"; shell("screencap","-p","/sdcard/aae.png")
        run_adb(["pull","/sdcard/aae.png",p]); return f"screenshot: {p}"
    if name=="tap": return shell("input","tap",a[0],a[1])
    if name=="long-press": return shell("input","swipe",a[0],a[1],a[0],a[1],a[2] if len(a)>2 else "800")
    if name=="swipe": return shell("input","swipe",a[0],a[1],a[2],a[3],a[4] if len(a)>4 else "300")
    if name=="text": return shell("input","text"," ".join(a).replace(" ","%s"))
    if name=="key": return shell("input","keyevent",a[0])
    if name=="ui-dump":
        p=a[0] if a else "/tmp/aae-ui.xml"; shell("uiautomator","dump","/sdcard/window_dump.xml")
        run_adb(["pull","/sdcard/window_dump.xml",p]); return f"ui dump: {p}"
    if name=="install": return run_adb(["install","-r",a[0]])
    if name=="uninstall": return run_adb(["uninstall",a[0]])
    if name=="logcat": return run_adb(["logcat","-d","-t",a[0] if a else "200"])
    if name=="record":
        shell("screenrecord","--time-limit",a[0] if a else "10","/sdcard/aae.mp4")
        run_adb(["pull","/sdcard/aae.mp4","/tmp/aae-record.mp4"]); return "rekaman: /tmp/aae-record.mp4"
    if name=="packages": return shell("pm","list","packages")
    raise RuntimeError(f"perintah tidak dikenal: {name}")
def main():
    a=sys.argv[1:]
    if not a or a[0]=="--help":
        print("aae.py — perintah: list-devices boot wait-boot screenshot tap long-press swipe text key ui-dump install uninstall logcat record packages agent-json"); return
    if a[0]=="agent-json":
        for line in sys.stdin:
            if not line.strip(): continue
            req=json.loads(line)
            try: print(json.dumps({"ok":True,"cmd":req.get("cmd"),"output":cmd(req["cmd"],[str(x) for x in req.get("args",[])])}),flush=True)
            except Exception as e: print(json.dumps({"ok":False,"cmd":req.get("cmd"),"error":str(e)}),flush=True)
        return
    try: print(cmd(a[0],a[1:]))
    except Exception as e: print(f"error: {e}",file=sys.stderr); sys.exit(1)
if __name__=="__main__": main()
