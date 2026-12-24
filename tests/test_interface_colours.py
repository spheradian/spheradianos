"""Interface colours must not be mistaken for trust-domain colours (ADR-019 §5.4 and §5.6).

Reads the interface palette and the domain colours from ADR-019 and checks its CIEDE2000 distance to every
trust-domain colour, and the distance between the domain colours themselves.
"""

import itertools
import math
import re
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
ADR = REPO_ROOT / "docs/adr/ADR-019-fixed-desktop-spherical-transitions.md"

MINIMUM_DISTANCE = 20.0
MINIMUM_CONTRAST = 4.5
CANVAS = "#0B1020"

DOMAIN_ROW = re.compile(r"^\| `([A-Z][A-Za-z]+)` \| `(#[0-9A-F]{6})` \|", re.MULTILINE)
TOKEN_ROW = re.compile(r"^\| `([a-z.]+)` \| `(#[0-9A-F]{6})` \|", re.MULTILINE)


def linear_rgb(colour):
    channels = [int(colour[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    return [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in channels]


def luminance(colour):
    red, green, blue = linear_rgb(colour)
    return 0.2126729 * red + 0.7151522 * green + 0.0721750 * blue


def contrast(first, second):
    lighter, darker = sorted((luminance(first), luminance(second)), reverse=True)
    return (lighter + 0.05) / (darker + 0.05)


def lab(colour):
    """CIE L*a*b* under D65."""
    red, green, blue = linear_rgb(colour)
    x = 0.4124564 * red + 0.3575761 * green + 0.1804375 * blue
    z = 0.0193339 * red + 0.1191920 * green + 0.9503041 * blue

    def f(t):
        return t ** (1 / 3) if t > 216 / 24389 else (24389 / 27 * t + 16) / 116

    fx, fy, fz = f(x / 0.95047), f(luminance(colour)), f(z / 1.08883)
    return 116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz)


def ciede2000(first, second):
    """Colour difference between two L*a*b* colours (Sharma, Wu and Dalal, 2005)."""
    (l1, a1, b1), (l2, a2, b2) = first, second
    mean_c7 = ((math.hypot(a1, b1) + math.hypot(a2, b2)) / 2) ** 7
    g = 0.5 * (1 - math.sqrt(mean_c7 / (mean_c7 + 25**7)))
    a1, a2 = a1 * (1 + g), a2 * (1 + g)
    c1, c2 = math.hypot(a1, b1), math.hypot(a2, b2)
    h1 = math.degrees(math.atan2(b1, a1)) % 360
    h2 = math.degrees(math.atan2(b2, a2)) % 360

    delta_h = 0.0
    mean_h = h1 + h2
    if c1 * c2:
        delta_h = (h2 - h1 + 180) % 360 - 180
        mean_h = (h1 + delta_h / 2) % 360
    delta_big_h = 2 * math.sqrt(c1 * c2) * math.sin(math.radians(delta_h / 2))
    mean_l, mean_c = (l1 + l2) / 2, (c1 + c2) / 2

    t = (
        1
        - 0.17 * math.cos(math.radians(mean_h - 30))
        + 0.24 * math.cos(math.radians(2 * mean_h))
        + 0.32 * math.cos(math.radians(3 * mean_h + 6))
        - 0.20 * math.cos(math.radians(4 * mean_h - 63))
    )
    s_l = 1 + 0.015 * (mean_l - 50) ** 2 / math.sqrt(20 + (mean_l - 50) ** 2)
    s_c = 1 + 0.045 * mean_c
    s_h = 1 + 0.015 * mean_c * t
    rotation = 2 * math.sqrt(mean_c**7 / (mean_c**7 + 25**7))
    r_t = -rotation * math.sin(math.radians(60 * math.exp(-(((mean_h - 275) / 25) ** 2))))
    dl, dc, dh = (l2 - l1) / s_l, (c2 - c1) / s_c, delta_big_h / s_h
    return math.sqrt(dl**2 + dc**2 + dh**2 + r_t * dc * dh)


def distance(first, second):
    return ciede2000(lab(first), lab(second))


def colours(row):
    section = ADR.read_text(encoding="utf-8").split("### 5.6 ", 1)[1].split("\n## ", 1)[0]
    return dict(row.findall(section))


def interface_colours():
    return colours(TOKEN_ROW)


def domain_colours():
    return colours(DOMAIN_ROW)


class InterfaceColours(unittest.TestCase):
    def test_formula_matches_published_reference_pairs(self):
        pairs = [
            ((50, 2.6772, -79.7751), (50, 0, -82.7485), 2.0425),
            ((50, 2.5, 0), (73, 25, -18), 27.1492),
            ((50, 2.5, 0), (50, 3.2592, 0.3350), 1.0000),
            ((22.7233, 20.0904, -46.6940), (23.0331, 14.9730, -42.5619), 2.0373),
        ]
        for first, second, expected in pairs:
            with self.subTest(first=first, second=second):
                self.assertAlmostEqual(ciede2000(first, second), expected, places=3)

    def test_the_palette_is_found(self):
        self.assertEqual(
            set(interface_colours()),
            {"accent.primary", "accent.focus", "status.warn", "text.primary", "text.muted"},
        )

    def test_all_five_domains_are_read(self):
        self.assertEqual(len(domain_colours()), 5)

    def test_interface_colours_are_far_from_every_domain_colour(self):
        for token, colour in interface_colours().items():
            for domain, domain_colour in domain_colours().items():
                with self.subTest(token=token, domain=domain):
                    self.assertGreaterEqual(distance(colour, domain_colour), MINIMUM_DISTANCE)

    def test_domain_colours_are_far_from_each_other(self):
        for (first, a), (second, b) in itertools.combinations(domain_colours().items(), 2):
            with self.subTest(first=first, second=second):
                self.assertGreaterEqual(distance(a, b), MINIMUM_DISTANCE)

    def test_interface_colours_are_readable_on_the_canvas(self):
        for token, colour in interface_colours().items():
            with self.subTest(token=token):
                self.assertGreaterEqual(contrast(colour, CANVAS), MINIMUM_CONTRAST)


if __name__ == "__main__":
    unittest.main()
