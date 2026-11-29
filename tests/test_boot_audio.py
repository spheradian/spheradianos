"""Tests for procedural boot audio (BOOT-EXPERIENCE.md B5, ADR-005, ADR-012).

Verifies safe Rust source (#![forbid(unsafe_code)]), budgets (<= 512 KiB safe
binary, -12 dBFS peak cap, non-zero waveform), deterministic per-signature
generation, and hardened systemd/PipeWire gating.
"""

import math
import os
import stat
import struct
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SYNTH_CRATE = ROOT / "src" / "audio-synth"
STAGED_BIN = ROOT / "config" / "includes.chroot" / "usr" / "lib" / "spheradianos" / "spheradian-audio-synth"
BUILT_BIN = SYNTH_CRATE / "target" / "release" / "spheradian-audio-synth"
WRAPPER = ROOT / "config" / "includes.chroot" / "usr" / "lib" / "spheradianos" / "spheradian-boot-audio"
UNIT = ROOT / "config" / "includes.chroot" / "etc" / "systemd" / "system" / "spheradian-boot-audio.service"
WANTS = (
    ROOT
    / "config"
    / "includes.chroot"
    / "etc"
    / "systemd"
    / "system"
    / "multi-user.target.wants"
    / "spheradian-boot-audio.service"
)


def resolve_synth_bin() -> Path:
    if BUILT_BIN.is_file():
        return BUILT_BIN
    if STAGED_BIN.is_file():
        return STAGED_BIN
    subprocess.run(
        ["cargo", "build", "--manifest-path", str(SYNTH_CRATE / "Cargo.toml"), "--release", "--locked"],
        check=True,
    )
    return BUILT_BIN


class AudioSynthBudgets(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.synth_bin = resolve_synth_bin()

    def test_source_forbids_unsafe_and_binary_fits_budget(self) -> None:
        src = (SYNTH_CRATE / "src" / "main.rs").read_text(encoding="utf-8")
        self.assertIn("#![forbid(unsafe_code)]", src)
        self.assertNotIn("unsafe ", src)
        self.assertTrue(self.synth_bin.is_file(), f"Missing compiled synth: {self.synth_bin}")
        self.assertTrue(os.access(self.synth_bin, os.X_OK))
        self.assertLessEqual(self.synth_bin.stat().st_size, 512 * 1024)

    def test_arrival_output_respects_peak_cap_and_duration(self) -> None:
        res = subprocess.run(
            [str(self.synth_bin), "--mode", "arrival", "--signature", "2026", "--wav"],
            capture_output=True,
            check=True,
        )
        data = res.stdout
        self.assertEqual(data[:4], b"RIFF")
        self.assertEqual(data[8:12], b"WAVE")
        samples = struct.unpack("<" + "h" * ((len(data) - 44) // 2), data[44:])
        peak = max(abs(s) for s in samples)
        self.assertGreater(peak, 1000, "Audio output should not be silent")
        dbfs = 20.0 * math.log10(peak / 32767.0)
        self.assertLessEqual(dbfs, -11.9, f"Peak {dbfs:.2f} dBFS exceeds -12 dBFS cap")
        duration = len(samples) / 2 / 44100.0
        self.assertGreater(duration, 4.0)
        self.assertLess(duration, 5.0)

    def test_output_is_deterministic_and_signature_varies(self) -> None:
        a = subprocess.run(
            [str(self.synth_bin), "--mode", "arrival", "--signature", "100"], capture_output=True, check=True
        )
        b = subprocess.run(
            [str(self.synth_bin), "--mode", "arrival", "--signature", "100"], capture_output=True, check=True
        )
        c = subprocess.run(
            [str(self.synth_bin), "--mode", "arrival", "--signature", "200"], capture_output=True, check=True
        )
        self.assertEqual(a.stdout, b.stdout)
        self.assertNotEqual(a.stdout, c.stdout)

    def test_variants_produce_distinct_capped_audio(self) -> None:
        outputs = {}
        for variant in ("normal", "playful", "dojo", "retro", "console"):
            res = subprocess.run(
                [
                    str(self.synth_bin),
                    "--mode",
                    "arrival",
                    "--signature",
                    "2026",
                    "--variant",
                    variant,
                    "--wav",
                ],
                capture_output=True,
                check=True,
            )
            samples = struct.unpack("<" + "h" * ((len(res.stdout) - 44) // 2), res.stdout[44:])
            peak = max(abs(s) for s in samples)
            self.assertGreater(peak, 500, f"Variant {variant} should not be silent")
            dbfs = 20.0 * math.log10(peak / 32767.0)
            self.assertLessEqual(dbfs, -11.9, f"Variant {variant} peak {dbfs:.2f} dBFS exceeds -12 dBFS cap")
            outputs[variant] = res.stdout[44:]
        self.assertEqual(len(set(outputs.values())), len(outputs), "All variants should sound distinct")

    def test_static_ram_and_generation_speed_within_budget(self) -> None:
        import time

        size_res = subprocess.run(["size", str(self.synth_bin)], capture_output=True, text=True, check=True)
        parts = size_res.stdout.splitlines()[1].split()
        total_static = int(parts[3])
        self.assertLessEqual(total_static, 512 * 1024, f"Static footprint {total_static} exceeds 512 KiB")

        t0 = time.monotonic()
        subprocess.run(
            [str(self.synth_bin), "--mode", "arrival", "--signature", "2026"], capture_output=True, check=True
        )
        elapsed = time.monotonic() - t0
        self.assertLess(elapsed, 0.25, f"Synth took {elapsed:.3f}s to render 4.5s of audio")


class BootAudioIntegration(unittest.TestCase):
    def test_wrapper_is_executable_and_non_blocking(self) -> None:
        mode = WRAPPER.stat().st_mode
        self.assertTrue(mode & stat.S_IXUSR)
        text = WRAPPER.read_text(encoding="utf-8")
        self.assertIn(r"spheradian\.(audio|splash)=off", text)
        self.assertIn("/proc/asound/cards", text)
        self.assertIn("pw-play", text)
        self.assertIn("aplay", text)
        self.assertIn("audio-ready", text)
        self.assertIn("spheradian.audio=playful", text)

    def test_systemd_unit_is_unprivileged_hardened_and_enabled(self) -> None:
        text = UNIT.read_text(encoding="utf-8")
        self.assertIn("User=spheradian", text)
        self.assertIn("RuntimeDirectory=spheradian-boot-audio", text)
        self.assertIn("ConditionKernelCommandLine=spheradian.session=console", text)
        self.assertIn("ConditionKernelCommandLine=!spheradian.audio=off", text)
        self.assertIn("NoNewPrivileges=yes", text)
        self.assertIn("ProtectSystem=strict", text)
        self.assertIn("PrivateNetwork=yes", text)
        self.assertTrue(WANTS.is_symlink())
        self.assertEqual(WANTS.resolve(), UNIT.resolve())

    def test_pipewire_packages_in_manifest(self) -> None:
        manifest = (ROOT / "config" / "package-lists" / "spheradianos-base.list.chroot").read_text(
            encoding="utf-8"
        )
        for pkg in ("pipewire", "wireplumber", "pipewire-bin", "alsa-utils"):
            self.assertIn(pkg, manifest)
