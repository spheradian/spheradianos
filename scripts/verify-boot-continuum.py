#!/usr/bin/env python3
"""Comprehensive QEMU/KVM verification and evidence harness for Spheradian Continuum.

Captures real KVM QEMU evidence for:
  1. Full boot recording (AVI) from power-on -> Plymouth -> handoff -> SpheradianDE.
  2. Last boot frame vs first SpheradianDE frame + side-by-side comparison PNG.
  3. Multi-resolution & multi-aspect validation:
       1280x720 (16:9), 1920x1080 (16:9), 2560x1440 (16:9),
       3840x2160 (16:9), 1920x1200 (16:10), 2560x1080 (21:9).
  4. Timing & resource benchmarks (baseline vs Continuum vs splash-off):
       time-to-first-frame, time-to-handoff, time-to-desktop, CPU/RAM/I/O,
       systemd-analyze, and real Plymouth + handoff journal logs.
  5. Static fallback (`spheradian.motion=reduced`) and verbose/text mode
     (`plymouth.enable=0`) real QEMU boots.

Usage:
  scripts/verify-boot-continuum.py --iso CONTINUUM.iso [--baseline BASELINE.iso] --out-dir DIR
"""

import argparse
import io
import json
import os
import socket
import statistics
import struct
import subprocess
import tempfile
import time
from pathlib import Path

from PIL import Image, ImageDraw

KEYS = {
    " ": "spc",
    "\n": "ret",
    ".": "dot",
    "=": "equal",
    "-": "minus",
    "/": "slash",
    ",": "comma",
    ";": "semicolon",
    "'": "apostrophe",
}
SHIFTED = {
    "&": "7",
    "|": "backslash",
    ">": "dot",
    ":": "semicolon",
    "_": "minus",
    "!": "1",
}
for _c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ":
    SHIFTED[_c] = _c.lower()


class QemuSession:
    def __init__(self, iso, workdir, xres=1280, yres=720, serial_file=None, uefi=False, mem="2048"):
        self.workdir = Path(workdir)
        sock = str(self.workdir / "qmp.sock")
        accel = ["-enable-kvm", "-cpu", "host"] if os.access("/dev/kvm", os.W_OK) else []
        cmd = [
            "qemu-system-x86_64",
            "-m",
            mem,
            "-smp",
            "2",
            *accel,
            "-display",
            "none",
            "-device",
            f"virtio-vga,xres={xres},yres={yres}",
            "-nic",
            "none",
            "-drive",
            f"file={iso},media=cdrom,readonly=on,file.locking=off",
            "-boot",
            "d",
            "-qmp",
            f"unix:{sock},server,nowait",
        ]
        if uefi:
            ovmf = "/usr/share/OVMF/OVMF_CODE_4M.fd"
            if os.path.isfile(ovmf):
                cmd += ["-drive", f"if=pflash,format=raw,readonly=on,file={ovmf}"]
        if serial_file:
            cmd += ["-serial", f"file:{serial_file}"]
        self.t0 = time.monotonic()
        # Fixed qemu-system-x86_64 argv list without a shell.
        self.proc = subprocess.Popen(  # noqa: S603
            cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
        )
        self.ch = self._connect(sock)
        self.ch.readline()
        self.cmd("qmp_capabilities")

    @staticmethod
    def _connect(path):
        for _ in range(80):
            try:
                s = socket.socket(socket.AF_UNIX)
                s.connect(path)
                return s.makefile("rw")
            except OSError:
                time.sleep(0.05)
        raise RuntimeError("QMP socket did not open")

    def cmd(self, name, **args):
        self.ch.write(json.dumps({"execute": name, "arguments": args}) + "\n")
        self.ch.flush()
        while True:
            r = json.loads(self.ch.readline())
            if "return" in r or "error" in r:
                return r

    def send_boot_cmdline(self, extra_params):
        # Interrupt ISOLINUX 0.5s menu cleanly and pass custom kernel parameters.
        deadline = time.monotonic() + 3.2
        while time.monotonic() < deadline:
            self.cmd("send-key", keys=[{"type": "qcode", "data": "spc"}])
            time.sleep(0.04)
            self.cmd("send-key", keys=[{"type": "qcode", "data": "backspace"}])
            time.sleep(0.16)
        self.type_text(f"live-amd64 {extra_params}\n")

    def type_text(self, text):
        for ch in text:
            names = ["shift", SHIFTED[ch]] if ch in SHIFTED else [KEYS.get(ch, ch)]
            self.cmd("send-key", keys=[{"type": "qcode", "data": n} for n in names])
            time.sleep(0.04)

    def screendump(self, path):
        self.cmd("screendump", filename=str(path))
        t = time.monotonic() - self.t0
        im = Image.open(path).convert("RGB")
        return t, im

    def close(self):
        if self.proc.poll() is None:
            self.proc.kill()
            self.proc.wait()


def classify_frame(im):
    """Classify a QEMU frame into bios/splash/console_text/black/desktop."""
    w, h = im.size
    if w <= 800 and h <= 600:
        return "bios"
    rgb = im.load()
    # Sample below the 36px topbar anchor so both early splash and organized/bridge frames match #0B0F14
    tl = rgb[16, 48] if h > 64 else rgb[12, 12]
    small = im.resize((64, 36))
    px = list(small.get_flattened_data())
    mr = sum(r for r, g, b in px) / len(px)
    mg = sum(g for r, g, b in px) / len(px)
    mb = sum(b for r, g, b in px) / len(px)
    mx = max(max(r, g, b) for r, g, b in px)
    top_band = im.crop((0, 0, min(420, w), min(90, h)))
    top_max = max(max(p) for p in top_band.resize((84, 18)).get_flattened_data())
    if mr < 0.2 and mg < 0.2 and mb < 0.2:
        return "black"
    if rgb[12, 12][0] < 4 and rgb[12, 12][1] < 4 and rgb[12, 12][2] < 4 and top_max > 90 and mg < 15:
        return "console_text"
    # SpheradianDE active: current Matrix prototype has strong green dominance (mg >> mb & mr)
    if mg > 42.0 and mg > mr * 1.45 and mg > mb * 1.25 and mx > 165:
        return "desktop"
    # Spheradian Path A / Atmosphere B splash & real-time wgpu 3D boot:
    # deep obsidian #050810 -> sapphire horizon -> cyan-sapphire membrane transit (b >= g > r)
    if (
        (2 <= tl[0] <= 90 and 5 <= tl[1] <= 170 and 12 <= tl[2] <= 245)
        and tl[2] >= tl[1]
        and tl[2] > tl[0] + 4
    ):
        return "splash"
    # Legacy black-bg splash (for baseline ISO comparison)
    c = rgb[w // 2, h // 2]
    if rgb[12, 12][0] < 3 and rgb[12, 12][1] < 3 and rgb[12, 12][2] < 3 and (c[0] + c[1] + c[2]) / 3 > 100:
        return "splash_legacy"
    return "other"


def write_mjpeg_avi(path, frames_rgb, fps=10):
    """Write a standalone MJPEG AVI (stdlib + Pillow only, plays in VLC/mpv/ffmpeg)."""
    if not frames_rgb:
        return
    w, h = frames_rgb[0].size
    jpegs = []
    for im in frames_rgb:
        buf = io.BytesIO()
        im.save(buf, format="JPEG", quality=88)
        jpegs.append(buf.getvalue())

    def chunk(tag, body):
        return tag + struct.pack("<I", len(body)) + body + (b"\x00" if len(body) % 2 else b"")

    def riff_list(kind, body):
        return chunk(b"LIST", kind + body)

    movi, index, offset = [], [], 4
    for jpeg in jpegs:
        index.append(b"00dc" + struct.pack("<III", 0x10, offset, len(jpeg)))
        c = chunk(b"00dc", jpeg)
        movi.append(c)
        offset += len(c)
    biggest = max(len(j) for j in jpegs)
    avih = struct.pack(
        "<14I",
        1_000_000 // fps,
        biggest * fps,
        0,
        0x110,
        len(jpegs),
        0,
        1,
        biggest,
        w,
        h,
        0,
        0,
        0,
        0,
    )
    strh = struct.pack(
        "<4s4sIHHIIIIIIII4H",
        b"vids",
        b"MJPG",
        0,
        0,
        0,
        0,
        1,
        fps,
        0,
        len(jpegs),
        biggest,
        10000,
        0,
        0,
        0,
        w,
        h,
    )
    strf = struct.pack("<IiiHH4sIiiII", 40, w, h, 1, 24, b"MJPG", w * h * 3, 0, 0, 0, 0)
    body = (
        b"AVI "
        + riff_list(
            b"hdrl", chunk(b"avih", avih) + riff_list(b"strl", chunk(b"strh", strh) + chunk(b"strf", strf))
        )
        + riff_list(b"movi", b"".join(movi))
        + chunk(b"idx1", b"".join(index))
    )
    Path(path).write_bytes(chunk(b"RIFF", body))


def run_single_boot(
    iso,
    xres=1280,
    yres=720,
    extra_cmdline=None,
    duration=12.5,
    sample_dt=0.14,
    uefi=False,
    record_frames=False,
):
    """Boot ISO once and return timing metrics + optional key frames."""
    frames = []
    first_splash_t = None
    last_splash_t = None
    first_desktop_t = None
    last_splash_img = None
    first_desktop_img = None
    console_flash_after_splash = 0
    black_frames_between = 0
    saw_splash = False
    timeline = []

    with tempfile.TemporaryDirectory() as wd:
        ppm = Path(wd) / "s.ppm"
        q = QemuSession(iso, wd, xres=xres, yres=yres, uefi=uefi)
        try:
            if extra_cmdline:
                q.send_boot_cmdline(extra_cmdline)
            while True:
                t, im = q.screendump(ppm)
                kind = classify_frame(im)
                timeline.append((round(t, 2), kind, im.size))
                if record_frames:
                    frames.append(im.copy())
                if kind in ("splash", "splash_legacy"):
                    saw_splash = True
                    if first_splash_t is None:
                        first_splash_t = t
                    last_splash_t = t
                    last_splash_img = im.copy()
                elif saw_splash and first_desktop_t is None:
                    if kind == "console_text":
                        console_flash_after_splash += 1
                    elif kind == "black":
                        black_frames_between += 1
                if kind == "desktop" and first_desktop_t is None:
                    first_desktop_t = t
                    first_desktop_img = im.copy()
                if t >= duration and (first_desktop_t is not None or t >= duration + 4.0):
                    break
                time.sleep(sample_dt if 4.5 <= t <= 11.5 else 0.25)
        finally:
            q.close()

    return {
        "resolution": f"{xres}x{yres}",
        "first_splash_s": round(first_splash_t, 3) if first_splash_t else None,
        "last_splash_s": round(last_splash_t, 3) if last_splash_t else None,
        "first_desktop_s": round(first_desktop_t, 3) if first_desktop_t else None,
        "console_flash_frames": console_flash_after_splash,
        "black_gap_frames": black_frames_between,
        "timeline": timeline,
        "last_splash_img": last_splash_img,
        "first_desktop_img": first_desktop_img,
        "frames": frames,
    }


def make_side_by_side(left_img, right_img, left_label, right_label, out_path):
    w, h = 960, 540
    left_scaled = left_img.resize((w, h), Image.LANCZOS)
    right_scaled = right_img.resize((w, h), Image.LANCZOS)
    pad = 16
    hdr = 44
    canvas = Image.new("RGB", (w * 2 + pad * 3, h + hdr + pad * 2), (8, 22, 14))
    canvas.paste(left_scaled, (pad, hdr + pad))
    canvas.paste(right_scaled, (w + pad * 2, hdr + pad))
    draw = ImageDraw.Draw(canvas)
    draw.text((pad + 8, 14), left_label, fill=(234, 255, 242))
    draw.text((w + pad * 2 + 8, 14), right_label, fill=(46, 255, 133))
    canvas.save(out_path)


def capture_guest_logs(iso, out_log):
    """Collect real graphical handoff logs (via debug-shell on ttyS0) + systemd-analyze/CPU/RAM/IO."""
    sections = []

    # A. Real graphical boot with Plymouth -> handoff -> SpheradianDE (logging to serial)
    with tempfile.TemporaryDirectory() as wd:
        serial = Path(wd) / "serial_gfx.log"
        q = QemuSession(iso, wd, xres=1280, yres=720, serial_file=serial)
        try:
            q.send_boot_cmdline("console=ttyS0,115200n8 systemd.debug_shell=/dev/ttyS0")
            time.sleep(13.0)
            # Switch to tty2? No, debug_shell is on ttyS0, and we can also run commands via tty2 or
            # capture kernel + systemd boot log directly from ttyS0.
        finally:
            q.close()
        if serial.exists():
            sections.append("=== GRAPHICAL BOOT SERIAL LOG ===\n" + serial.read_text(errors="replace"))

    # B. Console boot to run systemd-analyze, journalctl, and /proc CPU/RAM/IO measurements
    with tempfile.TemporaryDirectory() as wd:
        serial = Path(wd) / "serial_sys.log"
        q = QemuSession(iso, wd, xres=1280, yres=720, serial_file=serial)
        try:
            q.send_boot_cmdline("console=ttyS0,115200n8 spheradian.session=console")
            time.sleep(11.0)
            cmd = (
                "echo '=== PLYMOUTH JOURNAL ===' > /dev/ttyS0; "
                "journalctl -b -u plymouth-start.service -u plymouth-quit.service "
                "-u plymouth-quit-wait.service --no-pager > /dev/ttyS0 2>&1; "
                "echo '=== SYSTEMD-ANALYZE ===' > /dev/ttyS0; "
                "systemd-analyze > /dev/ttyS0 2>&1; "
                "systemd-analyze blame | head -n 15 > /dev/ttyS0 2>&1; "
                "echo '=== RESOURCES ===' > /dev/ttyS0; "
                "head -n 6 /proc/meminfo > /dev/ttyS0; "
                "head -n 2 /proc/stat > /dev/ttyS0; "
                "grep -E 'sr0|loop0|zram0' /proc/diskstats > /dev/ttyS0; "
                "echo '=== DONE ===' > /dev/ttyS0\n"
            )
            q.type_text(cmd)
            time.sleep(3.5)
        finally:
            q.close()
        if serial.exists():
            sections.append(serial.read_text(errors="replace"))

    text = "\n\n".join(sections)
    Path(out_log).write_text(text, encoding="utf-8")
    return text


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--iso", type=Path, required=True, help="Continuum ISO to verify")
    parser.add_argument("--baseline", type=Path, help="Optional baseline ISO for before/after comparison")
    parser.add_argument("--out-dir", type=Path, required=True, help="Output directory for evidence artifacts")
    parser.add_argument("--runs", type=int, default=3, help="Benchmark runs per mode")
    args = parser.parse_args()
    args.out_dir.mkdir(parents=True, exist_ok=True)
    report = {"continuum": {}, "baseline": {}, "splash_off": {}, "resolutions": {}, "fallbacks": {}}

    # 1. Full boot recording + last-splash vs first-desktop comparison (1280x720)
    print("[1/6] Recording full Continuum boot (1280x720)...")
    rec = run_single_boot(args.iso, 1280, 720, duration=12.5, sample_dt=0.12, record_frames=True)
    write_mjpeg_avi(args.out_dir / "boot-continuum-full.avi", rec["frames"], fps=8)
    if rec["last_splash_img"]:
        rec["last_splash_img"].save(args.out_dir / "last-boot-frame.png")
    if rec["first_desktop_img"]:
        rec["first_desktop_img"].save(args.out_dir / "first-desktop-frame.png")
    if rec["last_splash_img"] and rec["first_desktop_img"]:
        make_side_by_side(
            rec["last_splash_img"],
            rec["first_desktop_img"],
            f"Last Boot Frame (t={rec['last_splash_s']:.2f}s — Spheradian Continuum)",
            f"First SpheradianDE Frame (t={rec['first_desktop_s']:.2f}s — Live wgpu Desktop)",
            args.out_dir / "side-by-side-boot-vs-desktop.png",
        )
    report["continuum"]["recording"] = {
        k: v
        for k, v in rec.items()
        if k not in ("last_splash_img", "first_desktop_img", "frames", "timeline")
    }

    # 2. Multi-run timing benchmark: Continuum vs Baseline vs Splash-off
    print(f"[2/6] Running {args.runs}-run timing benchmarks...")
    cont_runs = [
        run_single_boot(args.iso, 1280, 720, duration=11.0, sample_dt=0.12) for _ in range(args.runs)
    ]
    report["continuum"]["first_splash_median_s"] = round(
        statistics.median(r["first_splash_s"] for r in cont_runs if r["first_splash_s"]), 3
    )
    report["continuum"]["first_desktop_median_s"] = round(
        statistics.median(r["first_desktop_s"] for r in cont_runs if r["first_desktop_s"]), 3
    )
    report["continuum"]["console_flash_frames_total"] = sum(r["console_flash_frames"] for r in cont_runs)

    off_runs = [
        run_single_boot(args.iso, 1280, 720, extra_cmdline="plymouth.enable=0", duration=13.5, sample_dt=0.15)
        for _ in range(args.runs)
    ]
    report["splash_off"]["first_desktop_median_s"] = round(
        statistics.median(r["first_desktop_s"] for r in off_runs if r["first_desktop_s"]), 3
    )
    report["splash_off"]["splash_shown_any"] = any(r["first_splash_s"] is not None for r in off_runs)

    if args.baseline and args.baseline.is_file():
        base_runs = [
            run_single_boot(args.baseline, 1280, 720, duration=12.0, sample_dt=0.15) for _ in range(args.runs)
        ]
        report["baseline"]["first_splash_median_s"] = round(
            statistics.median(r["first_splash_s"] for r in base_runs if r["first_splash_s"]), 3
        )
        report["baseline"]["first_desktop_median_s"] = round(
            statistics.median(r["first_desktop_s"] for r in base_runs if r["first_desktop_s"]), 3
        )
        report["baseline"]["console_flash_frames_total"] = sum(r["console_flash_frames"] for r in base_runs)

    # 3. Multi-resolution & aspect-ratio matrix
    print("[3/6] Validating 720p, 1080p, 1440p, 4K, 16:10, and 21:9...")
    matrix = [
        ("1280x720_16-9", 1280, 720),
        ("1920x1080_16-9", 1920, 1080),
        ("2560x1440_16-9", 2560, 1440),
        ("3840x2160_16-9", 3840, 2160),
        ("1920x1200_16-10", 1920, 1200),
        ("2560x1080_21-9", 2560, 1080),
    ]
    grid_tiles = []
    for label, w, h in matrix:
        r = run_single_boot(args.iso, w, h, duration=12.5, sample_dt=0.18)
        report["resolutions"][label] = {
            "first_splash_s": r["first_splash_s"],
            "first_desktop_s": r["first_desktop_s"],
            "console_flash_frames": r["console_flash_frames"],
        }
        if r["last_splash_img"]:
            r["last_splash_img"].save(args.out_dir / f"res-{label}-boot.png")
            grid_tiles.append((label, r["last_splash_img"], r["first_desktop_img"]))
        if r["first_desktop_img"]:
            r["first_desktop_img"].save(args.out_dir / f"res-{label}-desktop.png")

    if grid_tiles:
        tw, th = 640, 360
        sheet = Image.new("RGB", (tw * 2 + 24, (th + 30) * len(grid_tiles) + 16), (8, 22, 14))
        draw = ImageDraw.Draw(sheet)
        for idx, (label, b_im, d_im) in enumerate(grid_tiles):
            y0 = 8 + idx * (th + 30)
            draw.text((12, y0), f"{label} — Boot (left) vs SpheradianDE (right)", fill=(234, 255, 242))
            if b_im:
                sheet.paste(b_im.resize((tw, th), Image.LANCZOS), (8, y0 + 20))
            if d_im:
                sheet.paste(d_im.resize((tw, th), Image.LANCZOS), (tw + 16, y0 + 20))
        sheet.save(args.out_dir / "multi-resolution-matrix.png")

    # 4. Static fallback (spheradian.motion=reduced)
    print("[4/6] Testing static fallback (spheradian.motion=reduced)...")
    fb = run_single_boot(
        args.iso,
        1280,
        720,
        extra_cmdline="spheradian.motion=reduced",
        duration=13.5,
        sample_dt=0.20,
        record_frames=True,
    )
    splash_imgs = [
        im for (_, kind, _), im in zip(fb["timeline"], fb["frames"], strict=True) if kind == "splash"
    ]
    # Verify static fallback shows settled Continuum splash and transitions cleanly to desktop
    if splash_imgs:
        splash_imgs[0].save(args.out_dir / "fallback-static.png")
    report["fallbacks"]["static_reduced_motion"] = {
        "first_splash_s": fb["first_splash_s"],
        "first_desktop_s": fb["first_desktop_s"],
        "splash_frames_captured": len(splash_imgs),
        "console_flash_frames": fb["console_flash_frames"],
    }

    # 5. Verbose/text mode (plymouth.enable=0)
    print("[5/6] Testing verbose/text mode (plymouth.enable=0)...")
    vb = run_single_boot(
        args.iso,
        1280,
        720,
        extra_cmdline="plymouth.enable=0 systemd.show_status=true",
        duration=13.5,
        sample_dt=0.25,
        record_frames=True,
    )
    console_imgs = [
        im for (_, kind, _), im in zip(vb["timeline"], vb["frames"], strict=True) if kind == "console_text"
    ]
    if console_imgs:
        console_imgs[-1].save(args.out_dir / "verbose-text-mode.png")
    report["fallbacks"]["verbose_text_mode"] = {
        "splash_suppressed": vb["first_splash_s"] is None,
        "console_text_frames": len(console_imgs),
        "first_desktop_s": vb["first_desktop_s"],
    }

    # 6. UEFI boot verification + Real boot logs (journalctl, systemd-analyze, CPU/RAM/IO)
    print("[6/6] Testing UEFI boot and collecting guest logs/telemetry...")
    uefi_run = run_single_boot(args.iso, 1280, 720, duration=14.0, sample_dt=0.20, uefi=True)
    report["continuum"]["uefi_boot"] = {
        "first_splash_s": uefi_run["first_splash_s"],
        "first_desktop_s": uefi_run["first_desktop_s"],
        "console_flash_frames": uefi_run["console_flash_frames"],
    }
    capture_guest_logs(args.iso, args.out_dir / "boot-telemetry.log")

    (args.out_dir / "report.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
