import unittest
from downloader import clean_title

class TitleTests(unittest.TestCase):
    def test_suffixes(self):
        expected = "夕阳下的冰岛马"
        for suffix in ("", " (2026_12_13)_", " (2026_12_13)_必应壁纸 - 每日一图_必应美图_必应API", " 【(2026_12_13)_必应壁纸 - 每日一图_必应美图_必应API】", "（2026_12_13）_", " - 必应壁纸"):
            self.assertEqual(clean_title(expected + suffix), expected)
