# SPDX-License-Identifier: GPL-3.0-only
"""Windows Spotlight using the public index and Microsoft Iris v4.
Protocol and index format documented by pandaligx/bing-wallpaper-lib
(https://github.com/pandaligx/bing-wallpaper-lib/blob/main/docs/windows-spotlight.md).
"""
import hashlib
import json
import os
import tempfile
import re
from datetime import date
from io import BytesIO
from pathlib import Path
from urllib.parse import urlsplit, urljoin, unquote
import requests
from PIL import Image
from downloader import Cancelled, clean_title, save_image

INDEX_ROOT = "https://raw.githubusercontent.com/pandaligx/bing-wallpaper-lib/main/assets/data/"
INDEXES = ("windows-spotlight.json", "windows-spotlight-history.json",
           "windows-spotlight-history-2024.json", "windows-spotlight-supplement.json")
FEED = "https://fd.api.iris.microsoft.com/v4/api/selection"
MS_HOSTS = {"res.public.onecdn.static.microsoft",
            "img-prod-cms-rt-microsoft-com.akamaized.net",
            "cdn-dynmedia-1.microsoft.com"}
ID_RE = re.compile(r"spotlight-([0-9a-f]{64})")
FILE_RE = re.compile(r"\[([0-9a-f]{64})\]\.(jpg|png)$", re.I)

def trusted(url, kind):
    p = urlsplit(url)
    h = p.hostname or ""
    if p.scheme != "https" or p.username or p.password or p.port not in (None,443):
        return False
    if kind == "index":
        return h == "raw.githubusercontent.com" and p.path.startswith("/pandaligx/bing-wallpaper-lib/main/assets/data/")
    if kind == "bingpreview":
        return h in {"cn.bing.com", "www.bing.com", "bing.com", "th.bing.com"}
    if kind == "feed":
        return h == "fd.api.iris.microsoft.com" and p.path == "/v4/api/selection"
    if kind == "live":
        return h in MS_HOSTS
    return h in MS_HOSTS or h == "raw.githubusercontent.com" or h == "archive.org" or h.endswith(".archive.org")

def fetch(s, url, kind, control, limit):
    for redirects in range(6):
        control.checkpoint()
        if not trusted(url, kind):
            raise ValueError("不可信的图片或索引地址")
        with s.get(url, timeout=(8,30), stream=True, allow_redirects=False) as r:
            if r.is_redirect:
                url = urljoin(url, r.headers["Location"])
                continue
            r.raise_for_status()
            data = bytearray()
            for chunk in r.iter_content(131072):
                control.checkpoint()
                data.extend(chunk)
                if len(data) > limit:
                    raise ValueError("响应超过大小限制")
            return bytes(data)
    raise ValueError("重定向次数过多")

def merge_rows(groups):
    result = {}
    for rows in groups:
        for row in rows:
            try:
                ident = row["id"]
                if not ID_RE.fullmatch(ident) or not trusted(row["url"], "image"):
                    continue
                day = date.fromisoformat(row["date"])
                if int(row["width"]) < 1920 or int(row["height"]) < 1080 or int(row["width"]) <= int(row["height"]):
                    continue
                old = result.get(ident)
                if old is None:
                    result[ident] = dict(row, urls=[row["url"]] + [u for u in row.get("urls",[]) if isinstance(u,str) and u != row["url"] and trusted(u,"image")])
                else:
                    if row["url"] not in old["urls"]:
                        old["urls"].append(row["url"])
                    if day < date.fromisoformat(old["date"]):
                        old["date"] = row["date"]
                    if not old.get("title") and row.get("title"):
                        old["title"] = row["title"]
                    if not old.get("card") and row.get("card"):
                        old["card"] = row["card"]
            except (ValueError, TypeError, KeyError, AttributeError):
                continue
    return sorted(result.values(), key=lambda r: (r["date"],r["id"]), reverse=True)

def picture_files(folder):
    return [p for p in Path(folder).glob("*") if p.is_file() and p.suffix.lower() in (".jpg", ".jpeg", ".png")]

def load_hash_index(folder):
    root = Path(folder)
    try:
        old = json.loads((root / ".spotlight-index.json").read_text(encoding="utf-8"))
        if not isinstance(old, dict):
            old = {}
    except (OSError, ValueError):
        old = {}
    result = {}
    for p in picture_files(root):
        try:
            st = p.stat()
            item = old.get(p.name, {})
            if (isinstance(item,dict) and item.get("size") == st.st_size and item.get("mtime") == st.st_mtime_ns
                    and re.fullmatch(r"[0-9a-f]{64}", str(item.get("sha256","")))):
                result[p.name] = item
                continue
            h = hashlib.sha256()
            with p.open("rb") as f:
                for block in iter(lambda: f.read(1024*1024), b""):
                    h.update(block)
            result[p.name] = {"sha256":h.hexdigest(),"size":st.st_size,"mtime":st.st_mtime_ns}
        except OSError:
            continue
    return result

def write_hash_index(folder, index):
    root = Path(folder)
    fd, path = tempfile.mkstemp(dir=root, suffix=".index-part")
    try:
        with os.fdopen(fd,"w",encoding="utf-8") as f:
            json.dump(index,f,ensure_ascii=False)
        os.replace(path,root/".spotlight-index.json")
    finally:
        if os.path.exists(path):
            os.unlink(path)

def saved_ids(folder):
    return {v["sha256"] for v in load_hash_index(folder).values()}

def original_title(row):
    title = str(row.get("title") or "").strip()
    if not title:
        title = Path(unquote(urlsplit(row["url"]).path)).stem
    return clean_title(title) or "Windows 聚焦"

def spotlight_filename(row, ext, folder):
    title = original_title(row)[:100].rstrip(" .")
    prefix = f"spotlight-{row['date']} - {title}"
    candidate = prefix + ext
    n = 2
    while (Path(folder)/candidate).exists():
        candidate = f"{prefix} ({n}){ext}"
        n += 1
    return candidate

def inspect(raw, expected=None):
    digest = hashlib.sha256(raw).hexdigest()
    if expected and digest != expected:
        raise ValueError("SHA-256 与索引不一致")
    with Image.open(BytesIO(raw)) as im:
        w,h = im.size
        if im.format not in ("JPEG","PNG") or w < 1920 or h < 1080 or w <= h or w*h > 64_000_000:
            raise ValueError("不是有效的高清横版原图")
        im.load()
        return digest, w, h, ".jpg" if im.format == "JPEG" else ".png"

def live_rows(s, control, log):
    rows = []
    raw_cache = {}
    for country, locale in (("CN","zh-CN"),("US","en-US")):
        url = f"{FEED}?placement=88000820&bcnt=4&country={country}&locale={locale}&fmt=json"
        try:
            payload = json.loads(fetch(s,url,"feed",control,4_000_000))
            items = payload["batchrsp"]["items"]
            if not isinstance(items,list) or not items:
                raise ValueError("空响应")
            for item in items[:16]:
                control.checkpoint()
                try:
                    ad = json.loads(item["item"])["ad"]
                    url = ad["landscapeImage"]["asset"]
                    raw = fetch(s,url,"live",control,32*1024*1024)
                    digest,w,h,_ = inspect(raw)
                    ident = "spotlight-"+digest
                    if ident not in raw_cache:
                        raw_cache[ident] = raw
                        rows.append({"id":ident,"date":date.today().isoformat(),"url":url,
                                     "width":w,"height":h,"title":ad.get("title","")})
                except Cancelled:
                    raise
                except Exception as exc:
                    log(f"[WARN] 聚焦 {country} 单图：{exc}")
        except Cancelled:
            raise
        except Exception as exc:
            log(f"[WARN] 聚焦实时接口 {country}：{exc}")
    return rows,raw_cache

def download_spotlight(start,end,folder,control,log,progress,selected_rows=None):
    if start > end or end > date.today():
        raise ValueError("日期范围无效")
    Path(folder).mkdir(parents=True,exist_ok=True)
    index = load_hash_index(folder)
    known = {v['sha256'] for v in index.values()}
    counts = {"ok":0,"skipped":0,"failed":0}
    groups = []
    with requests.Session() as s:
        s.headers.update({"User-Agent":"BingWallpaperDownloader/1.1"})
        for index_name in (() if selected_rows is not None else INDEXES):
            try:
                obj = json.loads(fetch(s,INDEX_ROOT+index_name,"index",control,16*1024*1024))
                if obj["version"] != 1 or not isinstance(obj["images"],list):
                    raise ValueError("未知索引格式")
                groups.append(obj["images"])
                log(f"[INDEX] {index_name}：{len(obj['images'])} 条")
            except Cancelled:
                raise
            except Exception as exc:
                log(f"[WARN] 索引读取失败 {index_name}：{exc}")
        cache = {}
        if selected_rows is not None:
            groups.append(selected_rows)
        elif end == date.today():
            rows,cache = live_rows(s,control,log)
            if rows:
                groups.append(rows)
        if not groups:
            raise RuntimeError("全部聚焦数据源不可用")
        rows = [r for r in merge_rows(groups) if start <= date.fromisoformat(r["date"]) <= end]
        total = len(rows)
        log(f"[INDEX] 日期范围内去重后 {total} 张；历史日期不一定是首次发布日期")
        for i,row in enumerate(rows,1):
            control.checkpoint()
            digest = row["id"][10:]
            if digest in known:
                counts["skipped"] += 1
                log(f"[SKIP] 已存在 {row['date']} {digest[:12]}")
            else:
                success = False
                for url in row["urls"]:
                    for attempt in range(2):
                        try:
                            raw = cache.get(row["id"])
                            if raw is None:
                                raw = fetch(s,url,"image",control,40*1024*1024)
                            _,w,h,ext = inspect(raw,digest)
                            filename = spotlight_filename(row,ext,folder)
                            control.checkpoint()
                            save_image(folder,filename,raw,date.fromisoformat(row["date"]),False,log)
                            known.add(digest)
                            stat = (Path(folder)/filename).stat()
                            index[filename] = {"sha256":digest,"size":stat.st_size,"mtime":stat.st_mtime_ns}
                            try:
                                write_hash_index(folder,index)
                            except OSError as exc:
                                log(f"[WARN] 去重索引保存失败，下次将重新扫描：{exc}")
                            counts["ok"] += 1
                            log(f"[OK] {filename} ({w}x{h})")
                            success = True
                            break
                        except Cancelled:
                            raise
                        except Exception as exc:
                            log(f"[ERROR] {row['date']} {digest[:12]} 第{attempt+1}次：{exc}")
                            if control.cancelled.wait(.5):
                                raise Cancelled()
                    if success:
                        break
                if not success:
                    counts["failed"] += 1
            progress(i,total)
            if control.cancelled.wait(.2):
                raise Cancelled()
    try:
        write_hash_index(folder,index)
    except OSError as exc:
        log(f"[WARN] 去重索引保存失败：{exc}")
    if not rows:
        log("[INFO] 所选日期没有可用聚焦记录")
    return counts
