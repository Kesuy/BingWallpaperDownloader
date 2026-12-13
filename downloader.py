# SPDX-License-Identifier: GPL-3.0-only
import re
import os
import tempfile
import threading
from pathlib import Path
from datetime import date, timedelta
from io import BytesIO
import requests
from bs4 import BeautifulSoup
from PIL import Image
import piexif

BASE = "https://bing.ee123.net"
FIRST_DATE = date(2010, 1, 1)

def clean_title(name):
    name = re.split(r"必应壁纸", name, maxsplit=1)[0]
    name = re.sub(r"\s*[-_–—【\[]*\s*[（(]\s*\d{4}[-_/]\d{2}[-_/]\d{2}\s*[）)]\s*[-_–—【】\[\]（）\s]*$", "", name)
    name = re.sub(r'[\\/:*?"<>|\x00-\x1f]', '_', name)
    return name.strip(" -_–—【】[]\t\r\n.")[:150].rstrip(" .")

def existing_dates(folder):
    dates = set()
    for p in Path(folder).glob("*"):
        if p.is_file() and p.suffix.lower() in (".jpg", ".jpeg"):
            m = re.match(r"^(\d{4}-\d{2}-\d{2})(?:\D|$)", p.name)
            if m:
                try:
                    dates.add(date.fromisoformat(m.group(1)))
                except ValueError:
                    pass
    return dates

class Cancelled(Exception):
    pass

class Control:
    def __init__(self):
        self.ready = threading.Event()
        self.ready.set()
        self.cancelled = threading.Event()

    def checkpoint(self):
        self.ready.wait()
        if self.cancelled.is_set():
            raise Cancelled()

    def stop(self):
        self.cancelled.set()
        self.ready.set()

def save_image(folder, filename, raw, day, exif, log):
    fd, tmp = tempfile.mkstemp(dir=folder, suffix=".part")
    try:
        with os.fdopen(fd, "wb") as f:
            f.write(raw)
        if exif:
            try:
                try:
                    data = piexif.load(raw)
                except Exception:
                    data = {"0th": {}, "Exif": {}, "GPS": {}, "1st": {}, "thumbnail": None}
                stamp = day.strftime("%Y:%m:%d 00:00:00").encode("ascii")
                data["0th"][piexif.ImageIFD.DateTime] = stamp
                data["Exif"][piexif.ExifIFD.DateTimeOriginal] = stamp
                data["Exif"][piexif.ExifIFD.DateTimeDigitized] = stamp
                piexif.insert(piexif.dump(data), raw, tmp)
            except Exception as exc:
                log(f"[WARN] EXIF: {exc}")
                Path(tmp).write_bytes(raw)
        os.replace(tmp, Path(folder) / filename)
    finally:
        if os.path.exists(tmp):
            os.unlink(tmp)

def fetch_one(s, day, folder, control, exif, log, selected_title=None):
    title = clean_title(selected_title) if selected_title else ""
    try:
        with s.get(f"{BASE}/detail/{day:%Y%m%d}", timeout=(8, 20)) as r:
            r.raise_for_status()
            node = BeautifulSoup(r.text, "html.parser").title
            if node and not selected_title:
                title = clean_title(node.get_text(strip=True)) or title
    except requests.RequestException as exc:
        log(f"[WARN] 标题获取失败 {day}: {exc}")
    for attempt in range(3):
        control.checkpoint()
        try:
            with s.get(f"{BASE}/img/?date={day:%Y%m%d}&size=UHD&imgtype=jpg", timeout=(10, 30), stream=True) as r:
                r.raise_for_status()
                data = bytearray()
                for chunk in r.iter_content(131072):
                    control.checkpoint()
                    data.extend(chunk)
                    if len(data) > 40 * 1024 * 1024:
                        raise ValueError("图片超过 40MB")
            raw = bytes(data)
            with Image.open(BytesIO(raw)) as im:
                w, h = im.size
                if im.format != "JPEG" or max(w, h) > 10000:
                    raise ValueError("图片格式或尺寸异常")
                im.verify()
            if w <= 2900:
                log(f"[SKIP] {day} 分辨率不足 {w}x{h}")
                return "skipped"
            control.checkpoint()
            filename = f"{day} - {title}.jpg" if title else f"{day}.jpg"
            save_image(folder, filename, raw, day, exif, log)
            log(f"[OK] {filename} ({w}x{h})")
            return "ok"
        except Cancelled:
            raise
        except Exception as exc:
            log(f"[ERROR] {day} 第{attempt+1}次: {exc}")
            if attempt < 2 and control.cancelled.wait(1):
                raise Cancelled()
    return "failed"

def download(start, end, folder, control, exif, log, progress, selected_title=None):
    if not FIRST_DATE <= start <= end <= date.today():
        raise ValueError("日期范围无效")
    Path(folder).mkdir(parents=True, exist_ok=True)
    known = existing_dates(folder)
    counts = {"ok": 0, "skipped": 0, "failed": 0}
    total = (end-start).days+1
    with requests.Session() as s:
        s.headers.update({"User-Agent": "Mozilla/5.0"})
        for i in range(total):
            control.checkpoint()
            day = start + timedelta(days=i)
            if day in known:
                status = "skipped"
                log(f"[SKIP] 已存在 {day}")
            else:
                status = fetch_one(s, day, folder, control, exif, log, selected_title if total == 1 else None)
                if control.cancelled.wait(.2):
                    raise Cancelled()
            counts[status] += 1
            progress(i+1, total)
    return counts
