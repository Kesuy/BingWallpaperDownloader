# SPDX-License-Identifier: GPL-3.0-only
"""Independent Bing and Spotlight online archive views."""
import json
import re
from datetime import date
from PySide6.QtCore import Qt, QSize, QThread, Signal
from PySide6.QtGui import QIcon, QPixmap
from PySide6.QtWidgets import QWidget, QVBoxLayout, QHBoxLayout, QListWidget, QListWidgetItem, QListView, QDialog, QLabel
from qfluentwidgets import SubtitleLabel, BodyLabel, LineEdit, ComboBox, PushButton, PrimaryPushButton
import requests
from downloader import Control, Cancelled, clean_title
from spotlight import INDEX_ROOT, INDEXES, fetch, merge_rows, original_title

BING_INDEXES = ("zxyongyo-bing-wallpaper.json", "zxyongyo-bing-wallpaper-corrections.json")
PAGE_SIZE = 24

def bing_title(row):
    caption = re.split(r"\s*[（(]\s*©", str(row.get("copyright") or ""), maxsplit=1)[0]
    return clean_title(caption or str(row.get("title") or "")) or row["date"]

def parse_cards(raw):
    if raw[:4] != b"SPC1":
        raise ValueError("未知聚焦缩略图格式")
    pos, result = 4, {}
    while pos < len(raw):
        if pos+36 > len(raw):
            raise ValueError("缩略图记录截断")
        key = "spotlight-"+raw[pos:pos+32].hex()
        size = int.from_bytes(raw[pos+32:pos+36],"little")
        pos += 36
        if size <= 0 or size > 1024*1024 or pos+size > len(raw):
            raise ValueError("缩略图长度异常")
        result[key] = raw[pos:pos+size]
        pos += size
    return result

class ArchiveTask(QThread):
    loaded = Signal(object, str)
    thumbnail = Signal(str, bytes)
    def __init__(self, source, rows=None, parent=None):
        super().__init__(parent)
        self.source, self.rows = source, rows
        self.control = Control()
    def run(self):
        try:
            with requests.Session() as s:
                s.headers.update({"User-Agent":"BingWallpaperDownloader/1.2"})
                if self.rows is None:
                    groups, failures = [], []
                    for name in (INDEXES if self.source else BING_INDEXES):
                        try:
                            obj = json.loads(fetch(s,INDEX_ROOT+name,"index",self.control,16*1024*1024))
                            if not isinstance(obj["images"],list):
                                raise ValueError("未知索引格式")
                            groups.append(obj["images"])
                        except Cancelled:
                            raise
                        except Exception:
                            failures.append(name)
                    if not groups:
                        self.loaded.emit([], "索引加载失败，请刷新重试")
                        return
                    if self.source:
                        rows = merge_rows(groups)
                        for row in rows:
                            row["display"] = original_title(row)
                        rows = [r for r in rows if r["date"] <= date.today().isoformat()]
                    else:
                        merged = {}
                        for group in groups:
                            for row in group:
                                try:
                                    d = date.fromisoformat(row["date"])
                                    if d <= date.today():
                                        merged[row["date"]] = dict(row,id=row["date"],display=bing_title(row))
                                except (ValueError,TypeError,KeyError):
                                    continue
                        rows = sorted(merged.values(),key=lambda r:r["date"],reverse=True)
                    self.loaded.emit(rows,"部分索引不可用："+"、".join(failures) if failures else "")
                else:
                    packs = {}
                    for row in self.rows:
                        self.control.checkpoint()
                        try:
                            if self.source:
                                card = row.get("card","")
                                if not re.fullmatch(r"[0-9a-f]{64}",card):
                                    continue
                                if card not in packs:
                                    raw = fetch(s,INDEX_ROOT+"spotlight-cards/"+card+".bin","index",self.control,16*1024*1024)
                                    packs[card] = parse_cards(raw)
                                raw = packs[card].get(row["id"])
                                if raw is None:
                                    continue
                            else:
                                raw = fetch(s,row["url_preview"],"bingpreview",self.control,2*1024*1024)
                            self.thumbnail.emit(row["id"],raw)
                        except Cancelled:
                            raise
                        except Exception:
                            continue
        except Cancelled:
            pass
        except Exception as exc:
            if self.rows is None:
                self.loaded.emit([],str(exc))

class ArchivePage(QWidget):
    download = Signal(int, object)
    def __init__(self,source,parent=None):
        super().__init__(parent)
        self.source = source
        self.setObjectName("spotlightArchive" if source else "bingArchive")
        self.rows,self.visible_rows,self.cards = [],[],{}
        self.page_no = 0
        self.task = None
        self.pending = False
        self.initialized = False
        v = QVBoxLayout(self)
        v.setContentsMargins(24,20,24,20)
        v.setSpacing(10)
        v.addWidget(SubtitleLabel("Windows 聚焦归档" if source else "必应每日壁纸归档"))
        self.info = BodyLabel("按年月浏览、搜索并选择下载。")
        self.info.setWordWrap(True)
        v.addWidget(self.info)
        row = QHBoxLayout()
        self.month = ComboBox()
        self.month.addItem("全部月份")
        self.month.currentIndexChanged.connect(self.filter_rows)
        row.addWidget(self.month)
        self.search = LineEdit()
        self.search.setPlaceholderText("搜索壁纸名或日期")
        self.search.textChanged.connect(self.filter_rows)
        row.addWidget(self.search,1)
        self.reload = PushButton("刷新归档")
        self.reload.clicked.connect(self.refresh)
        row.addWidget(self.reload)
        v.addLayout(row)
        self.grid = QListWidget()
        self.grid.setViewMode(QListView.ViewMode.IconMode)
        self.grid.setResizeMode(QListView.ResizeMode.Adjust)
        self.grid.setMovement(QListView.Movement.Static)
        self.grid.setWrapping(True)
        self.grid.setIconSize(QSize(192,108))
        self.grid.setGridSize(QSize(216,148))
        self.grid.setWordWrap(True)
        self.grid.itemDoubleClicked.connect(self.preview)
        v.addWidget(self.grid,1)
        row = QHBoxLayout()
        self.prev = PushButton("上一页")
        self.prev.clicked.connect(lambda: self.change_page(-1))
        self.next = PushButton("下一页")
        self.next.clicked.connect(lambda: self.change_page(1))
        self.page_label = BodyLabel("0 / 0")
        self.get = PrimaryPushButton("下载选中壁纸")
        self.get.clicked.connect(self.download_current)
        for w in (self.prev,self.page_label,self.next):
            row.addWidget(w)
        row.addStretch()
        row.addWidget(self.get)
        v.addLayout(row)
        self.get.setEnabled(False)
        self.grid.currentItemChanged.connect(lambda *_: self.get.setEnabled(self.grid.currentItem() is not None))
        self.render()

    def showEvent(self,event):
        super().showEvent(event)
        if not self.initialized:
            self.initialized = True
            self.refresh()

    def refresh(self):
        if self.task is not None:
            return
        self.initialized = True
        self.info.setText("正在读取在线归档索引……")
        self.reload.setEnabled(False)
        self.task = ArchiveTask(self.source,parent=self)
        self.task.loaded.connect(self.accept_rows)
        self.task.finished.connect(self.done)
        self.task.start()

    def accept_rows(self,rows,warning):
        self.rows = rows
        self.info.setText(f"共 {len(rows)} 张 · " + (warning or "按归档月份浏览"))
        self.month.blockSignals(True)
        self.month.clear()
        self.month.addItem("全部月份")
        self.month.addItems(sorted({r["date"][:7] for r in rows},reverse=True))
        self.month.setCurrentIndex(0)
        self.month.blockSignals(False)
        self.filter_rows()

    def filter_rows(self,*_):
        if not hasattr(self,"grid"):
            return
        month = self.month.currentText()
        q = self.search.text().casefold().strip()
        self.visible_rows = [r for r in self.rows if (month=="全部月份" or r["date"].startswith(month))
                             and (not q or q in (r["date"]+" "+r["display"]).casefold())]
        self.page_no = 0
        self.render()

    def change_page(self,delta):
        self.page_no += delta
        self.render()

    def render(self):
        self.grid.clear()
        self.cards = {}
        max_page = max(0,(len(self.visible_rows)-1)//PAGE_SIZE)
        self.page_no = min(max(0,self.page_no),max_page)
        self.prev.setEnabled(self.page_no>0)
        self.next.setEnabled(self.page_no<max_page)
        self.page_label.setText(f"{self.page_no+1 if self.visible_rows else 0} / {max_page+1 if self.visible_rows else 0}")
        self.page_rows = self.visible_rows[self.page_no*PAGE_SIZE:(self.page_no+1)*PAGE_SIZE]
        for r in self.page_rows:
            item = QListWidgetItem(r["date"]+"\n"+r["display"])
            item.setToolTip(r["display"])
            item.setData(Qt.ItemDataRole.UserRole,r)
            self.grid.addItem(item)
            self.cards[r["id"]] = item
        self.get.setEnabled(False)
        if self.task is not None:
            self.pending = True
        else:
            self.load_thumbnails()

    def load_thumbnails(self):
        self.pending = False
        if not self.page_rows:
            return
        self.reload.setEnabled(False)
        self.task = ArchiveTask(self.source,list(self.page_rows),self)
        self.task.thumbnail.connect(self.put_thumbnail)
        self.task.finished.connect(self.done)
        self.task.start()

    def put_thumbnail(self,key,raw):
        item = self.cards.get(key)
        if item is not None:
            pm = QPixmap()
            if pm.loadFromData(raw):
                item.setIcon(QIcon(pm))

    def done(self):
        task,self.task = self.task,None
        if task:
            task.deleteLater()
        self.reload.setEnabled(True)
        if self.pending:
            self.load_thumbnails()

    def download_current(self):
        item = self.grid.currentItem()
        if item:
            self.download.emit(self.source,item.data(Qt.ItemDataRole.UserRole))

    def preview(self,item):
        row = item.data(Qt.ItemDataRole.UserRole)
        dialog = QDialog(self)
        dialog.setWindowTitle(row["display"])
        layout = QVBoxLayout(dialog)
        pic = QLabel()
        pic.setAlignment(Qt.AlignmentFlag.AlignCenter)
        if not item.icon().isNull():
            pic.setPixmap(item.icon().pixmap(QSize(768,432)))
        else:
            pic.setText("缩略图尚不可用")
        layout.addWidget(pic)
        layout.addWidget(BodyLabel(row["date"]+" · "+row["display"]))
        b = PrimaryPushButton("下载原图")
        b.clicked.connect(lambda: (dialog.accept(),self.download.emit(self.source,row)))
        layout.addWidget(b)
        dialog.exec()

    def stop(self):
        self.pending = False
        if self.task:
            self.task.control.stop()
            return False
        return True
