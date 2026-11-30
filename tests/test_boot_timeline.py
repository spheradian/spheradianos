"""Unit and property tests for SpheradianOS Path A / Atmosphere B boot timeline.

Validates the shared boot-handoff.json v2.0 contract, WCAG AAA contrast,
Stage 0 Plymouth sapphire orb ignition -> wgpu Frame 0 match, Stage 1 real-time
3D camera entry into the geodesic sphere (zero camera roll, monotonic dolly),
ergonomic P0/P1 HUD anchors, and honest systemd readiness progress.
"""

import importlib.util
import random
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def load_timeline():
    path = ROOT / "scripts" / "boot_timeline.py"
    spec = importlib.util.spec_from_file_location("boot_timeline", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


timeline = load_timeline()
RNG = random.Random(20261129)
TIMES = [
    0.0,
    timeline.PRESENCE_END,
    timeline.AWAKEN_END,
    timeline.ORGANIZE_END,
    timeline.ACT1_COALESCE_END,
    timeline.ACT2_CALIBRATE_END,
    timeline.ACT3_ENTER_SPHERE_END,
    timeline.ACT4_SETTLE_END,
] + [RNG.uniform(0.0, 600.0) for _ in range(400)]


class ContractAndAccessibility(unittest.TestCase):
    def test_boot_draws_no_wordmark(self):
        # The sphere is the identity; a flat name over the lit scene was removed.
        self.assertNotIn("brand_wordmark", timeline.CONTRACT)
        self.assertFalse(hasattr(timeline, "wordmark_opacity"))
        self.assertNotIn("wordmark_alpha", timeline.camera_3d_state(1.0))
        self.assertNotIn("wordmark_opacity", timeline.still_frame())
        self.assertEqual(timeline.ATMOSPHERE, "B_obsidian_sapphire")

    def test_background_matches_atmosphere_b_obsidian_contract(self):
        self.assertEqual(timeline.BG_SRGB, (5, 8, 16))
        for p, c in zip(timeline.BG_PLYMOUTH, timeline.BG_SRGB, strict=True):
            self.assertEqual(int(p * 255), c)

    def test_wcag_aaa_contrast_ratios(self):
        # Primary fg (#EBF3FA) on deep obsidian #050810 exceeds WCAG AAA (17:1+).
        self.assertGreaterEqual(timeline.contrast_ratio(timeline.COLOR_FG, timeline.BG_SRGB), 17.0)
        # Muted text (#8EA6C4) and accent (#4EA8FF) on #050810 exceed WCAG AAA (7:1+).
        self.assertGreaterEqual(timeline.contrast_ratio(timeline.COLOR_FG_MUTED, timeline.BG_SRGB), 7.5)
        self.assertGreaterEqual(timeline.contrast_ratio(timeline.COLOR_ACCENT, timeline.BG_SRGB), 7.5)


class Stage0PlymouthIgnition(unittest.TestCase):
    def test_orb_ignites_and_matches_wgpu_frame_zero_on_ready(self):
        self.assertEqual(timeline.orb_opacity(0.0), 0.0)
        self.assertAlmostEqual(timeline.orb_opacity(timeline.PRESENCE_END), 1.0, places=6)
        self.assertAlmostEqual(timeline.orb_opacity(0.2, ready=True), 1.0, places=6)
        self.assertAlmostEqual(timeline.orb_scale(0.2, ready=True), timeline.ORIGIN_FULL_SCALE)

    def test_apparent_angular_size_matches_3d_camera_geometry(self):
        frac = timeline.sphere_screen_radius_fraction()
        # R=1.0 at z=5.2, FOV=52 deg => apparent diameter ~40% of viewport height
        self.assertTrue(0.18 < frac < 0.24)

    def test_early_ready_clears_readiness_capsules(self):
        h = timeline.handoff_frame()
        self.assertEqual(timeline.orb_opacity(0.8, ready=True), h["orb_opacity"])
        self.assertEqual(timeline.ring_opacity(0.8, ready=True), h["ring_opacity"])
        self.assertEqual(timeline.readiness_opacity(0.8, ready=True), 0.0)

    def test_slow_boot_enters_calm_reversible_breath_wcag_safe(self):
        late = 600.0
        self.assertNotEqual(timeline.orb_scale(late), timeline.orb_scale(late + 0.7))
        self.assertLess(sum(a for a, _, _ in timeline.BREATH), 0.06)
        self.assertLess(max(rate for _, rate, _ in timeline.BREATH), 0.70)
        for t in TIMES:
            self.assertTrue(0.5 < timeline.orb_scale(t) <= 1.08)


class Stage1RealTime3DCameraEntry(unittest.TestCase):
    def test_frame_zero_aligns_with_plymouth_handoff(self):
        s0 = timeline.camera_3d_state(0.0)
        self.assertAlmostEqual(s0["cam_z"], timeline.ENTRY_CAMERA_Z, places=5)
        self.assertAlmostEqual(s0["fov_deg"], timeline.ENTRY_FOV_DEG, places=5)
        self.assertAlmostEqual(s0["orb_alpha"], 1.0, places=5)
        self.assertEqual(s0["dome_alpha"], 0.0)
        self.assertEqual(s0["hud_alpha"], 0.0)
        self.assertFalse(s0["settled"])

    def test_camera_enters_sphere_monotonically_to_origin_without_overshoot(self):
        prev_z = timeline.ENTRY_CAMERA_Z + 1.0
        for step in range(85):
            t = step * 0.05
            s = timeline.camera_3d_state(t)
            self.assertLessEqual(s["cam_z"], prev_z + 1e-6)
            self.assertGreaterEqual(s["cam_z"], 0.0)
            prev_z = s["cam_z"]

        end = timeline.camera_3d_state(timeline.ACT4_SETTLE_END)
        self.assertAlmostEqual(end["cam_z"], 0.0, places=5)
        self.assertAlmostEqual(end["fov_deg"], timeline.INTERIOR_FOV_DEG, places=5)
        self.assertAlmostEqual(end["dome_alpha"], 1.0, places=5)
        self.assertAlmostEqual(end["hud_alpha"], 1.0, places=5)
        self.assertEqual(end["orb_alpha"], 0.0)
        self.assertTrue(end["settled"])

    def test_membrane_veil_is_soft_and_never_blinding_white(self):
        peak_veil = max(timeline.camera_3d_state(i * 0.02)["veil_alpha"] for i in range(200))
        self.assertGreater(peak_veil, 0.30)
        self.assertLessEqual(peak_veil, 0.50)

    def test_reduced_motion_starts_settled_at_interior_origin(self):
        s = timeline.camera_3d_state(0.0, reduced_motion=True)
        self.assertEqual(s["cam_z"], 0.0)
        self.assertEqual(s["wave_amp"], 0.0)
        self.assertEqual(s["veil_alpha"], 0.0)
        self.assertEqual(s["dome_alpha"], 1.0)
        self.assertEqual(s["hud_alpha"], 1.0)
        self.assertTrue(s["settled"])


class MultiResolutionAndReadiness(unittest.TestCase):
    VIEWPORTS = (
        (1280, 720),
        (1920, 1080),
        (2560, 1440),
        (3840, 2160),
        (1920, 1200),
        (2560, 1080),
    )
    NAMES = [name for name, _ in timeline.MILESTONES]

    def test_topbar_and_2d_minimap_stay_inside_every_target_viewport(self):
        for w, h in self.VIEWPORTS:
            tx, ty, tw, th = timeline.topbar_rect(w, h)
            self.assertEqual((tx, ty, tw, th), (0.0, 0.0, float(w), float(timeline.TOPBAR_HEIGHT_PX)))
            mx, my, mw, mh = timeline.minimap_rect(w, h)
            self.assertGreaterEqual(mw, timeline.MINIMAP_MIN_W_PX)
            self.assertLessEqual(mw, timeline.MINIMAP_MAX_W_PX)
            self.assertGreater(my, th)
            self.assertAlmostEqual(mx + mw + timeline.MINIMAP_MARGIN_PX, w)
            self.assertAlmostEqual(my + mh + timeline.MINIMAP_MARGIN_PX, h)

    def test_progress_never_goes_backwards_whatever_the_event_order(self):
        vocabulary = self.NAMES + ["noise.service", "other.mount"]
        for _ in range(250):
            events = [RNG.choice(vocabulary) for _ in range(RNG.randint(0, 30))]
            previous = [False] * len(self.NAMES)
            for cut in range(len(events) + 1):
                awake = timeline.readiness(events[:cut])
                for was, now in zip(previous, awake, strict=True):
                    self.assertTrue(now or not was)
                previous = awake
            self.assertEqual(timeline.readiness(events), timeline.readiness(events + events))


if __name__ == "__main__":
    unittest.main()
