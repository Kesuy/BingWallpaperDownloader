import unittest
from archive import bing_title, parse_cards

class ArchiveTests(unittest.TestCase):
    def test_bing_description(self):
        self.assertEqual(bing_title({"date":"2026-12-13","title":"身形虽小，强健坚韧","copyright":"夕阳下的冰岛马 (© Jude Limage/Getty Images)"}),"夕阳下的冰岛马")
    def test_card_format(self):
        key=bytes.fromhex("a"*64)
        self.assertEqual(parse_cards(b"SPC1"+key+(3).to_bytes(4,"little")+b"abc"),{"spotlight-"+"a"*64:b"abc"})
        with self.assertRaises(ValueError):
            parse_cards(b"SPC1"+key+(6).to_bytes(4,"little")+b"abc")
