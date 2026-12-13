import hashlib
import unittest
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
from PIL import Image
from spotlight import merge_rows, inspect, saved_ids, trusted

class SpotlightTests(unittest.TestCase):
    def test_same_day_multiple_and_same_hash_merge(self):
        def row(h,d):
            return dict(id="spotlight-"+h*64,date=d,width=3840,height=2160,
                        url="https://res.public.onecdn.static.microsoft/x.jpg")
        rows=merge_rows([[row("a","2026-12-13"),row("b","2026-12-13")],
                         [row("a","2020-01-01")]])
        self.assertEqual(len(rows),2)
        self.assertEqual(rows[1]["date"],"2020-01-01")
    def test_original_and_hash(self):
        b=BytesIO()
        Image.new("RGB",(1920,1080)).save(b,format="JPEG")
        raw=b.getvalue()
        digest=hashlib.sha256(raw).hexdigest()
        self.assertEqual(inspect(raw,digest),(digest,1920,1080,".jpg"))
        with self.assertRaises(ValueError):
            inspect(raw,"a"*64)
    def test_saved_ids_and_hosts(self):
        with TemporaryDirectory() as d:
            Path(d,"2026-12-13 - title ["+"b"*64+"].jpg").touch()
            self.assertEqual(saved_ids(d),{"b"*64})
        self.assertFalse(trusted("https://evil.example/image.jpg","image"))
        self.assertTrue(trusted("https://ia800100.us.archive.org/file.jpg","image"))
