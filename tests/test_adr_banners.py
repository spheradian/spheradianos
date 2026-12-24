"""Proposed-amendment banners may only point at ADRs that are still Proposed or Accepted.

Documents describe decided behaviour only (docs/ENGINEERING-PLAN.md §2.4). A banner that
announces a proposed change is allowed while its ADR is under review; once the ADR is
rejected or superseded, the banner must go with it.
"""

import re
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
DOCS = REPO_ROOT / "docs"
ADR_DIR = DOCS / "adr"

BANNER = re.compile(r"\*\*Proposed (?:amendment|change):\*\*\s*\[ADR-\d+\]\(([^)]+)\)")
STATUS = re.compile(r"^\*\*Status:\*\*\s*(\w+)", re.MULTILINE)
ALLOWED_STATUSES = {"Proposed", "Accepted"}


def banners():
    """Yield (document, linked ADR path) for every proposed-amendment banner under docs/."""
    for document in sorted(DOCS.rglob("*.md")):
        for match in BANNER.finditer(document.read_text(encoding="utf-8")):
            yield document, (document.parent / match.group(1)).resolve()


class ProposedAmendmentBanners(unittest.TestCase):
    def test_every_banner_points_at_an_existing_adr(self):
        for document, adr in banners():
            with self.subTest(document=str(document.relative_to(REPO_ROOT))):
                self.assertTrue(adr.is_file(), f"banner links to a missing ADR: {adr}")
                self.assertEqual(adr.parent, ADR_DIR.resolve())

    def test_every_banner_points_at_a_proposed_or_accepted_adr(self):
        for document, adr in banners():
            with self.subTest(document=str(document.relative_to(REPO_ROOT)), adr=adr.name):
                match = STATUS.search(adr.read_text(encoding="utf-8"))
                self.assertIsNotNone(match, f"{adr.name} has no Status line")
                self.assertIn(match.group(1), ALLOWED_STATUSES)

    def test_the_banner_check_finds_the_current_banners(self):
        # Guards against the pattern silently matching nothing.
        self.assertGreater(len(list(banners())), 0)


if __name__ == "__main__":
    unittest.main()
