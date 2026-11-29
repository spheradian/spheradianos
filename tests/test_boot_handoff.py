"""Tests for the Path A / Atmosphere B boot-to-SpheradianDE handoff pipeline.

Verifies:
  - plymouth-handoff prepare/finish/cleanup DRM-safe handoff sequence
  - systemd drop-in restricting stock plymouth-quit to console mode
  - spheradian-boot-3d real-time wgpu binary headless rendering of all 4 acts
  - spheradian-continuum-bridge zero-dep wl_shm software fallback rendering #050810
  - install-boot-theme.sh install / status / restore roundtrip
"""

import os
import stat
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CHROOT = ROOT / "config" / "includes.chroot"
HANDOFF = CHROOT / "usr" / "lib" / "spheradianos" / "plymouth-handoff"
BOOT3D_STAGED = CHROOT / "usr" / "lib" / "spheradianos" / "spheradian-boot-3d"
BOOT3D_BUILT = ROOT / "src" / "boot-3d" / "target" / "release" / "spheradian-boot-3d"
BRIDGE_STAGED = CHROOT / "usr" / "lib" / "spheradianos" / "spheradian-continuum-bridge"
BRIDGE_BUILT = ROOT / "src" / "continuum-bridge" / "target" / "release" / "spheradian-continuum-bridge"
LAUNCH = CHROOT / "usr" / "lib" / "spheradianos" / "spheradian-handoff-launch"
INSTALLER = ROOT / "scripts" / "install-boot-theme.sh"
SYSTEMD = CHROOT / "etc" / "systemd" / "system"


def resolve_binary(staged: Path, built: Path, manifest: Path) -> Path:
    if built.is_file():
        return built
    if staged.is_file():
        return staged
    subprocess.run(
        ["cargo", "build", "--manifest-path", str(manifest), "--release", "--locked"],
        check=True,
    )
    return built


FAKE_PLYMOUTH = """#!/bin/sh
echo "$*" >> "$FAKE_LOG"
case "$1" in
--ping)
    [ "$FAKE_ACTIVE" = "1" ] && exit 0
    exit 1
    ;;
esac
exit 0
"""


def make_exec(path: Path, text: str) -> str:
    path.write_text(text, encoding="utf-8")
    path.chmod(path.stat().st_mode | stat.S_IXUSR)
    return str(path)


class PlymouthHandoffTests(unittest.TestCase):
    def test_prepare_and_finish_deactivate_then_retain_splash(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            log = tmp / "plymouth.log"
            state = tmp / "state"
            fake = make_exec(tmp / "plymouth", FAKE_PLYMOUTH)
            r1 = subprocess.run(
                [str(HANDOFF), "prepare"],
                env={
                    **os.environ,
                    "SPHERADIAN_PLYMOUTH": fake,
                    "SPHERADIAN_HANDOFF_DIR": str(state),
                    "SPHERADIAN_HANDOFF_SETTLE": "0",
                    "FAKE_LOG": str(log),
                    "FAKE_ACTIVE": "1",
                },
                capture_output=True,
                text=True,
            )
            self.assertEqual(r1.returncode, 0, r1.stderr)
            self.assertEqual(
                log.read_text(encoding="utf-8").splitlines(),
                ["--ping", "update --status=spheradian-ready", "deactivate"],
            )
            r2 = subprocess.run(
                [str(HANDOFF), "finish"],
                env={
                    **os.environ,
                    "SPHERADIAN_PLYMOUTH": fake,
                    "SPHERADIAN_HANDOFF_DIR": str(state),
                    "SPHERADIAN_HANDOFF_WAIT_STEPS": "0",
                    "SPHERADIAN_HANDOFF_FINISH_GRACE": "0",
                    "FAKE_LOG": str(log),
                    "FAKE_ACTIVE": "1",
                },
                capture_output=True,
                text=True,
            )
            self.assertEqual(r2.returncode, 0, r2.stderr)
            self.assertEqual(
                log.read_text(encoding="utf-8").splitlines(),
                [
                    "--ping",
                    "update --status=spheradian-ready",
                    "deactivate",
                    "--ping",
                    "quit --retain-splash",
                ],
            )
            telemetry = (state / "handoff-ready").read_text(encoding="utf-8")
            self.assertIn("deactivated=1", telemetry)
            self.assertIn("quit_retain=", telemetry)

    def test_prepare_is_noop_when_splash_disabled_or_verbose(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            log = tmp / "plymouth.log"
            fake = make_exec(tmp / "plymouth", FAKE_PLYMOUTH)
            res = subprocess.run(
                [str(HANDOFF), "prepare"],
                env={
                    **os.environ,
                    "SPHERADIAN_PLYMOUTH": fake,
                    "SPHERADIAN_HANDOFF_SETTLE": "0",
                    "FAKE_LOG": str(log),
                    "FAKE_ACTIVE": "0",
                },
                capture_output=True,
                text=True,
            )
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertEqual(log.read_text(encoding="utf-8").splitlines(), ["--ping"])

    def test_cleanup_forces_plain_quit_if_splash_still_running(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            log = tmp / "plymouth.log"
            fake = make_exec(tmp / "plymouth", FAKE_PLYMOUTH)
            res = subprocess.run(
                [str(HANDOFF), "cleanup"],
                env={
                    **os.environ,
                    "SPHERADIAN_PLYMOUTH": fake,
                    "FAKE_LOG": str(log),
                    "FAKE_ACTIVE": "1",
                },
                capture_output=True,
                text=True,
            )
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertEqual(log.read_text(encoding="utf-8").splitlines(), ["--ping", "quit"])

    def test_finish_quits_without_retain_if_wayland_socket_never_appears(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            log = tmp / "plymouth.log"
            fake = make_exec(tmp / "plymouth", FAKE_PLYMOUTH)
            res = subprocess.run(
                [str(HANDOFF), "finish"],
                env={
                    **os.environ,
                    "SPHERADIAN_PLYMOUTH": fake,
                    "SPHERADIAN_HANDOFF_SOCKET": str(tmp / "missing-wayland-0"),
                    "SPHERADIAN_HANDOFF_WAIT_STEPS": "1",
                    "SPHERADIAN_HANDOFF_FINISH_GRACE": "0",
                    "FAKE_LOG": str(log),
                    "FAKE_ACTIVE": "1",
                },
                capture_output=True,
                text=True,
            )
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertEqual(log.read_text(encoding="utf-8").splitlines(), ["--ping", "quit"])


class SystemdHandoffWiringTests(unittest.TestCase):
    def test_plymouth_quit_dropin_scopes_stock_quit_to_console_only(self) -> None:
        dropin = (SYSTEMD / "plymouth-quit.service.d" / "spheradian-handoff.conf").read_text(encoding="utf-8")
        self.assertIn("ConditionKernelCommandLine=spheradian.session=console", dropin)

    def test_plymouth_failsafe_covers_rescue_emergency_and_session_failure(self) -> None:
        session_unit = (SYSTEMD / "spheradian-session.service").read_text(encoding="utf-8")
        self.assertIn("OnFailure=spheradian-plymouth-failsafe.service", session_unit)
        failsafe = (SYSTEMD / "spheradian-plymouth-failsafe.service").read_text(encoding="utf-8")
        self.assertIn("/usr/lib/spheradianos/plymouth-handoff cleanup", failsafe)
        for target in ("rescue.target.wants", "emergency.target.wants"):
            link = SYSTEMD / target / "spheradian-plymouth-failsafe.service"
            self.assertTrue(link.is_symlink(), f"Missing symlink {link}")
            self.assertEqual(os.readlink(link), "../spheradian-plymouth-failsafe.service")

    def test_session_service_owns_handoff_and_launch_wires_boot_3d(self) -> None:
        unit = (SYSTEMD / "spheradian-session.service").read_text(encoding="utf-8")
        self.assertNotIn("plymouth-quit-wait.service", unit)
        self.assertIn("plymouth-start.service", unit)
        self.assertIn("ExecStartPre=+/usr/lib/spheradianos/plymouth-handoff prepare", unit)
        self.assertIn("ExecStopPost=+/usr/lib/spheradianos/plymouth-handoff cleanup", unit)
        launch_txt = LAUNCH.read_text(encoding="utf-8")
        self.assertIn("spheradian-boot-3d", launch_txt)
        self.assertIn("spheradian-continuum-bridge", launch_txt)
        self.assertTrue(os.access(HANDOFF, os.X_OK))
        self.assertTrue(os.access(LAUNCH, os.X_OK))


class Boot3DAndFallbackBridgeTests(unittest.TestCase):
    def test_both_shipped_crates_forbid_unsafe_code(self) -> None:
        boot3d_toml = (ROOT / "src" / "boot-3d" / "Cargo.toml").read_text(encoding="utf-8")
        self.assertIn('unsafe_code = "forbid"', boot3d_toml)
        bridge_rs = (ROOT / "src" / "continuum-bridge" / "src" / "main.rs").read_text(encoding="utf-8")
        self.assertIn("#![forbid(unsafe_code)]", bridge_rs)
        self.assertNotIn("unsafe ", bridge_rs)

    def test_boot_3d_headless_renders_all_acts_in_atmosphere_b(self) -> None:
        boot3d = resolve_binary(BOOT3D_STAGED, BOOT3D_BUILT, ROOT / "src" / "boot-3d" / "Cargo.toml")
        self.assertTrue(boot3d.is_file(), f"Missing wgpu 3D boot binary: {boot3d}")
        self.assertTrue(os.access(boot3d, os.X_OK))
        self.assertEqual(boot3d.read_bytes()[:4], b"\x7fELF")
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            res = subprocess.run(
                [str(boot3d), "--dump-frames", str(out), "--size", "640x360"],
                capture_output=True,
                text=True,
            )
            if res.returncode != 0 and ("no headless wgpu adapter" in res.stderr or "GLIBC_" in res.stderr):
                self.skipTest(f"Headless GPU adapter unavailable in CI: {res.stderr.strip()}")
            self.assertEqual(res.returncode, 0, res.stderr)
            for fname in (
                "act0_ignition.ppm",
                "act1_coalesce.ppm",
                "act2_calibrate.ppm",
                "act3_entering_sphere.ppm",
                "act4_interior_pure.ppm",
                "act5_brush_handoff.ppm",
                "reduced_motion.ppm",
            ):
                p = out / fname
                self.assertTrue(p.is_file(), fname)
                data = p.read_bytes()
                pixels = data[len(data) - 640 * 360 * 3 :]
                self.assertEqual(len(pixels), 640 * 360 * 3)

            # Act 1 center must be luminous sapphire/cyan orb (blue channel >> obsidian bg).
            act1 = (out / "act1_coalesce.ppm").read_bytes()
            px1 = act1[len(act1) - 640 * 360 * 3 :]
            mid = ((180 * 640) + 320) * 3
            self.assertGreater(px1[mid + 2], 180)
            # Corner pixel must remain deep obsidian (#050810 ± 4).
            self.assertLessEqual(px1[0], 12)
            self.assertLessEqual(px1[2], 24)

            # Act 4 pure 3D geodesic interior: NO simulated desktop HUD bar at top,
            # dark calm obsidian ready for real SpheradianDE windows.
            act4 = (out / "act4_interior_pure.ppm").read_bytes()
            px4 = act4[len(act4) - 640 * 360 * 3 :]
            quiet = ((140 * 640) + 260) * 3
            self.assertLessEqual(px4[quiet], 35)
            self.assertLessEqual(px4[quiet + 2], 65)
            # Top edge (y=12) must remain pure deep obsidian sky (no simulated topbar).
            top_px = ((12 * 640) + 80) * 3
            self.assertLessEqual(px4[top_px], 12)

    def test_software_fallback_bridge_renders_exact_obsidian_across_aspects(self) -> None:
        bridge = resolve_binary(BRIDGE_STAGED, BRIDGE_BUILT, ROOT / "src" / "continuum-bridge" / "Cargo.toml")
        self.assertTrue(bridge.is_file(), f"Missing fallback bridge binary: {bridge}")
        self.assertTrue(os.access(bridge, os.X_OK))
        with tempfile.TemporaryDirectory() as td:
            for w, h in ((1280, 720), (1920, 1200), (2560, 1080)):
                ppm = Path(td) / f"bridge_{w}x{h}.ppm"
                res = subprocess.run(
                    [str(bridge), "--dump-ppm", str(ppm), str(w), str(h)],
                    capture_output=True,
                    text=True,
                )
                self.assertEqual(res.returncode, 0, res.stderr)
                header, pixels = ppm.read_bytes().split(b"\n255\n", 1)
                self.assertEqual(header, f"P6\n{w} {h}".encode())
                self.assertEqual(len(pixels), w * h * 3)
                idx_canvas = (48 * w + 16) * 3
                self.assertEqual(
                    (pixels[idx_canvas], pixels[idx_canvas + 1], pixels[idx_canvas + 2]),
                    (5, 8, 16),
                )


class InstallAndRollbackTests(unittest.TestCase):
    def test_install_status_and_restore_roundtrip(self) -> None:
        resolve_binary(BOOT3D_STAGED, BOOT3D_BUILT, ROOT / "src" / "boot-3d" / "Cargo.toml")
        resolve_binary(BRIDGE_STAGED, BRIDGE_BUILT, ROOT / "src" / "continuum-bridge" / "Cargo.toml")
        self.assertTrue(os.access(INSTALLER, os.X_OK))
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            old_conf = root / "etc" / "plymouth" / "plymouthd.conf"
            old_conf.parent.mkdir(parents=True)
            old_conf.write_text("[Daemon]\nTheme=spinner\n", encoding="utf-8")

            r1 = subprocess.run(
                [str(INSTALLER), "install", "--root", str(root), "--no-initramfs"],
                capture_output=True,
                text=True,
            )
            self.assertEqual(r1.returncode, 0, r1.stderr)
            self.assertIn("Theme=spheradian", old_conf.read_text(encoding="utf-8"))
            self.assertTrue((root / "usr/share/plymouth/themes/spheradian/spheradian.script").is_file())
            self.assertTrue((root / "usr/lib/spheradianos/spheradian-boot-3d").is_file())

            r2 = subprocess.run(
                [str(INSTALLER), "status", "--root", str(root)],
                capture_output=True,
                text=True,
            )
            self.assertEqual(r2.returncode, 0, r2.stderr)
            self.assertIn("[OK] /usr/lib/spheradianos/spheradian-boot-3d", r2.stdout)

            r3 = subprocess.run(
                [str(INSTALLER), "restore", "--root", str(root), "--no-initramfs"],
                capture_output=True,
                text=True,
            )
            self.assertEqual(r3.returncode, 0, r3.stderr)
            self.assertEqual(old_conf.read_text(encoding="utf-8"), "[Daemon]\nTheme=spinner\n")
            self.assertFalse((root / "usr/share/plymouth/themes/spheradian").exists())
            self.assertFalse((root / "usr/lib/spheradianos/spheradian-boot-3d").exists())


if __name__ == "__main__":
    unittest.main()
