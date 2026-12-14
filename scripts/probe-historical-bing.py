"""Small, read-only availability probe. Do not bulk-download third-party archives."""
import hashlib
import io
import json
import time
from urllib.parse import parse_qs, urlparse, urlencode
import requests
from PIL import Image

session = requests.Session()
session.headers["User-Agent"] = "BingWallpaperDownloader historical availability check"
dates = ["2010-01-01", "2010-01-02", "2012-01-28", "2015-08-19", "2016-03-05", "2018-09-11"]
def fetch(url, cap=20*1024*1024):
    with session.get(url, timeout=(8, 18), stream=True) as response:
        response.raise_for_status()
        data = bytearray()
        for chunk in response.iter_content(65536):
            data.extend(chunk)
            if len(data)>cap:
                raise ValueError("response too large")
        return bytes(data), response.url, response.headers.get("Content-Type","")
def image(url):
    try:
        data, final, mime = fetch(url)
        with Image.open(io.BytesIO(data)) as im:
            fmt, size = im.format, im.size
            im.verify()
        with Image.open(io.BytesIO(data)) as im:
            im.load()
        return {"ok":True,"format":fmt,"size":size,"bytes":len(data),"sha256":hashlib.sha256(data).hexdigest(),"final":final,"mime":mime}
    except Exception as e:
        return {"ok":False,"error":str(e)[:350]}
try:
    data, _, _ = fetch("https://bing.npanuhin.me/CN-zh.json")
    raw = json.loads(data)
    if isinstance(raw,dict): raw=raw.get("images",[])
    records = {r["date"]:r for r in raw if isinstance(r,dict) and "date" in r}
    print("METADATA",len(records),"first",min(records,default="none"),"last",max(records,default="none"),flush=True)
except Exception as e:
    records = {}
    print("METADATA_ERROR",str(e),flush=True)
for date in dates:
    d = date.replace("-","")
    record = records.get(date,{})
    print("DATE",date,"metadata",json.dumps({k:record.get(k) for k in ("title","caption","copyright","bing_url")},ensure_ascii=False),flush=True)
    for size in ("UHD","1920x1080"):
        url = "https://bing.ee123.net/img/?" + urlencode({"date":d,"size":size,"imgtype":"jpg"})
        print("EE123",date,size,json.dumps(image(url),ensure_ascii=False),flush=True)
        time.sleep(1)
    url = record.get("bing_url")
    if not url and date=="2016-03-05":
        url="https://cn.bing.com/th?id=OHR.LaurelMoss_ZH-CN9578543974_1920x1080.jpg"
    if isinstance(url,str) and urlparse(url).hostname in ("bing.com","www.bing.com","cn.bing.com","th.bing.com"):
        print("OFFICIAL",date,json.dumps(image(url),ensure_ascii=False),flush=True)
        time.sleep(1)
    else:
        print("OFFICIAL",date,"no trusted original URL",flush=True)
