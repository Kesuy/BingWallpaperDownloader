# SPDX-License-Identifier: GPL-3.0-only
import sys
from datetime import date, timedelta
from pathlib import Path
from PySide6.QtCore import QDate, QSettings, QStandardPaths, QThread, Signal, Qt, QUrl
from PySide6.QtGui import QImageReader, QPixmap, QDesktopServices
from PySide6.QtWidgets import QApplication, QWidget, QVBoxLayout, QHBoxLayout, QFileDialog, QDateEdit, QPlainTextEdit, QListWidget, QLabel, QMessageBox
from qfluentwidgets import FluentWindow, FluentIcon, SubtitleLabel, BodyLabel, PrimaryPushButton, PushButton, LineEdit, CheckBox, ProgressBar, ComboBox, Theme, setTheme
from downloader import FIRST_DATE, existing_dates, Control, Cancelled, download
from spotlight import download_spotlight, picture_files
from archive import ArchivePage

class Worker(QThread):
    log = Signal(str)
    progress = Signal(int, int)
    result = Signal(str)
    def __init__(self, start, end, folder, exif, source, parent, selected=None):
        super().__init__(parent)
        self.args = (start, end, folder)
        self.exif = exif
        self.source = source
        self.selected = selected
        self.control = Control()
    def run(self):
        try:
            if self.source == 0:
                c = download(*self.args, self.control, self.exif, self.log.emit, self.progress.emit, self.selected.get('display') if self.selected else None)
            else:
                c = download_spotlight(*self.args, self.control, self.log.emit, self.progress.emit, [self.selected] if self.selected else None)
            self.result.emit(f"完成：成功 {c['ok']}，跳过 {c['skipped']}，失败 {c['failed']}")
        except Cancelled:
            self.result.emit("已停止，保留已下载图片")
        except Exception as e:
            self.result.emit(f"失败：{e}")

class Window(FluentWindow):
    def __init__(self):
        super().__init__()
        self.setWindowTitle("必应壁纸下载器 v1.2.0")
        self.resize(1080, 760)
        self.setMinimumSize(760, 580)
        self.settings = QSettings("Kesuy", "BingWallpaperDownloader")
        self.worker = None
        self.paused = False
        self.download_page, v = self.page("download", "壁纸下载")
        self.source = ComboBox()
        self.source.addItems(["必应每日壁纸", "Windows 聚焦壁纸"])
        self.source.setCurrentIndex(0)
        v.addWidget(self.source)
        self.stats = BodyLabel("")
        v.addWidget(self.stats)
        v.addWidget(BodyLabel("保存目录"))
        row = QHBoxLayout()
        self.folder = LineEdit()
        default = str(Path(QStandardPaths.writableLocation(QStandardPaths.StandardLocation.PicturesLocation))/"BingWallpapers")
        self.folder.setText(self.settings.value("folder", default))
        self.browse = PushButton("选择目录")
        self.browse.clicked.connect(self.choose)
        self.folder.editingFinished.connect(self.refresh)
        row.addWidget(self.folder, 1)
        row.addWidget(self.browse)
        v.addLayout(row)
        row = QHBoxLayout()
        self.start, self.end = QDateEdit(), QDateEdit()
        for name, widget in (("开始日期", self.start), ("结束日期", self.end)):
            row.addWidget(BodyLabel(name))
            widget.setCalendarPopup(True)
            widget.setDisplayFormat("yyyy-MM-dd")
            widget.setDateRange(QDate(2010,1,1), QDate.currentDate())
            row.addWidget(widget, 1)
        self.unlimited = CheckBox("开始日期不限（全部历史）")
        self.unlimited.setChecked(True)
        self.unlimited.toggled.connect(self.update_date_controls)
        self.start.setDate(QDate(2010,1,1))
        self.end.setDate(QDate.currentDate())
        self.incremental = PushButton("自动增量")
        self.incremental.clicked.connect(self.set_incremental)
        row.addWidget(self.incremental)
        v.addLayout(row)
        v.addWidget(self.unlimited)
        self.source_note = BodyLabel("")
        self.source_note.setWordWrap(True)
        v.addWidget(self.source_note)
        self.exif = CheckBox("写入 EXIF 日期")
        self.exif.setChecked(self.settings.value("exif", True, type=bool))
        self.exif.toggled.connect(lambda x: self.settings.setValue("exif", x))
        v.addWidget(self.exif)
        row = QHBoxLayout()
        self.go = PrimaryPushButton("开始下载")
        self.pause = PushButton("暂停")
        self.stop = PushButton("停止")
        self.go.clicked.connect(self.start_download)
        self.pause.clicked.connect(self.toggle)
        self.stop.clicked.connect(self.cancel)
        for b in (self.go, self.pause, self.stop):
            row.addWidget(b)
        v.addLayout(row)
        self.bar = ProgressBar()
        self.bar.setRange(0,100)
        self.bar.setValue(0)
        v.addWidget(self.bar)
        self.status = BodyLabel("就绪")
        v.addWidget(self.status)
        v.addWidget(BodyLabel("下载日志"))
        self.logs = QPlainTextEdit()
        self.logs.setReadOnly(True)
        self.logs.setMaximumBlockCount(3000)
        v.addWidget(self.logs, 1)
        self.gallery, g = self.page("gallery", "本地壁纸")
        self.local_source = ComboBox()
        self.local_source.addItems(["必应每日壁纸", "Windows 聚焦壁纸"])
        g.addWidget(self.local_source)
        row = QHBoxLayout()
        b = PushButton("刷新列表")
        b.clicked.connect(self.refresh_gallery)
        row.addWidget(b)
        b = PushButton("打开目录")
        b.clicked.connect(self.open_folder)
        row.addWidget(b)
        g.addLayout(row)
        row = QHBoxLayout()
        self.items = QListWidget()
        self.items.currentTextChanged.connect(self.preview_image)
        self.preview = QLabel("选择图片预览")
        self.preview.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self.preview.setMinimumWidth(260)
        row.addWidget(self.items, 2)
        row.addWidget(self.preview, 3)
        g.addLayout(row,1)
        self.config, c = self.page("settings", "软件设置")
        c.addWidget(BodyLabel("外观主题"))
        theme = ComboBox()
        theme.addItems(["跟随系统", "浅色", "深色"])
        mode = self.settings.value("theme", "跟随系统")
        theme.setCurrentIndex(max(0, theme.findText(mode)))
        theme.currentTextChanged.connect(self.apply_theme)
        c.addWidget(theme)
        c.addWidget(BodyLabel("v1.2.0 · GPL-3.0 · 第三方数据源 bing.ee123.net"))
        c.addStretch()
        self.bing_archive = ArchivePage(0,self)
        self.spotlight_archive = ArchivePage(1,self)
        self.bing_archive.download.connect(self.archive_download)
        self.spotlight_archive.download.connect(self.archive_download)
        self.addSubInterface(self.download_page, FluentIcon.DOWNLOAD, "下载中心")
        self.addSubInterface(self.bing_archive, FluentIcon.PHOTO, "必应归档")
        self.addSubInterface(self.spotlight_archive, FluentIcon.PHOTO, "聚焦归档")
        self.addSubInterface(self.gallery, FluentIcon.FOLDER, "本地壁纸")
        self.addSubInterface(self.config, FluentIcon.SETTING, "设置")
        self.apply_theme(mode)
        self.source.currentIndexChanged.connect(self.source_changed)
        self.local_source.currentIndexChanged.connect(self.refresh_gallery)
        self.source_changed(0)
        self.switchTo(self.download_page)
        self.busy(False)

    def page(self, name, title):
        p = QWidget()
        p.setObjectName(name)
        v = QVBoxLayout(p)
        v.setContentsMargins(24,20,24,20)
        v.setSpacing(12)
        v.addWidget(SubtitleLabel(title))
        return p,v

    def apply_theme(self, mode):
        setTheme({"浅色":Theme.LIGHT,"深色":Theme.DARK}.get(mode,Theme.AUTO))
        self.settings.setValue("theme",mode)

    def choose(self):
        d = QFileDialog.getExistingDirectory(self,"选择目录",self.folder.text())
        if d:
            self.folder.setText(d)
            self.refresh()

    def active_folder(self, source=None):
        root = self.folder.text().strip()
        if not root:
            return ""
        return str(Path(root) / "Spotlight") if (self.source.currentIndex() if source is None else source) == 1 else root

    def update_date_controls(self, *_):
        running = self.worker is not None
        self.start.setEnabled(not running and not self.unlimited.isChecked())
        self.incremental.setEnabled(not running and self.source.currentIndex() == 0)
        self.exif.setEnabled(not running and self.source.currentIndex() == 0)

    def source_changed(self, *_):
        spotlight = self.source.currentIndex() == 1
        self.source_note.setText("聚焦：微软 CN/US 最新接口 + 历史索引；原始横图、SHA-256 去重，保存到 Spotlight 子目录；日期为归档/观察日期。" if spotlight else "必应：UHD JPEG，按日期跳过已下载壁纸。不限从 2010-01-01 开始。")
        self.update_date_controls()
        self.refresh()

    def update_stats(self):
        folder = self.active_folder()
        if self.source.currentIndex() == 1:
            count = len(picture_files(folder)) if folder else 0
            self.stats.setText(f"已下载 {count} 张聚焦壁纸")
            return set()
        days = existing_dates(folder) if folder else set()
        self.stats.setText(f"已下载 {len(days)} 天 · 最新日期 {max(days) if days else '无'}")
        return days

    def refresh(self):
        self.settings.setValue("folder",self.folder.text().strip())
        self.update_stats()
        self.refresh_gallery()

    def set_incremental(self):
        days = self.update_stats()
        start = min(date.today(), max(days)+timedelta(days=1)) if days else FIRST_DATE
        self.unlimited.setChecked(False)
        self.start.setDate(QDate(start.year,start.month,start.day))
        self.end.setDate(QDate.currentDate())

    def refresh_gallery(self, *_):
        self.items.clear()
        self.preview.setText("选择图片预览")
        if not self.folder.text().strip():
            return
        try:
            self.items.addItems(sorted([p.name for p in Path(self.active_folder(self.local_source.currentIndex())).iterdir() if p.is_file() and p.suffix.lower() in (".jpg",".jpeg",".png")],reverse=True))
        except OSError:
            pass

    def preview_image(self,name):
        if not name:
            return
        reader = QImageReader(str(Path(self.active_folder(self.local_source.currentIndex()))/name))
        size = reader.size()
        if size.isValid():
            size.scale(max(240,self.preview.width()-10),max(180,self.preview.height()-10),Qt.AspectRatioMode.KeepAspectRatio)
            reader.setScaledSize(size)
        img = reader.read()
        if img.isNull():
            self.preview.setText("无法读取图片")
        else:
            self.preview.setPixmap(QPixmap.fromImage(img))

    def open_folder(self):
        if self.folder.text().strip():
            p = Path(self.active_folder(self.local_source.currentIndex()))
            try:
                p.mkdir(parents=True,exist_ok=True)
                QDesktopServices.openUrl(QUrl.fromLocalFile(str(p.resolve())))
            except OSError as exc:
                QMessageBox.warning(self,"目录错误",str(exc))

    def busy(self, value):
        for w in (self.go,self.folder,self.browse,self.start,self.end,self.incremental,self.exif,self.unlimited,self.source):
            w.setEnabled(not value)
        self.pause.setEnabled(value)
        self.stop.setEnabled(value)
        self.update_date_controls()

    def archive_download(self,source,row):
        if self.worker:
            QMessageBox.information(self,"下载中","请先完成或停止当前任务")
            return
        self.source.setCurrentIndex(source)
        d = QDate.fromString(row["date"],"yyyy-MM-dd")
        self.unlimited.setChecked(False)
        self.start.setDate(d)
        self.end.setDate(d)
        self.switchTo(self.download_page)
        self.start_download(selected=row)

    def start_download(self, checked=False, selected=None):
        if self.worker:
            return
        folder = self.active_folder()
        start = FIRST_DATE if self.unlimited.isChecked() else self.start.date().toPython()
        end = self.end.date().toPython()
        if not folder or start>end:
            QMessageBox.warning(self,"参数错误","检查保存目录和日期范围")
            return
        self.settings.setValue("folder",self.folder.text().strip())
        self.logs.clear()
        self.bar.setValue(0)
        self.status.setText("下载中")
        self.worker = Worker(start,end,folder,self.exif.isChecked(),self.source.currentIndex(),self,selected)
        self.worker.log.connect(self.logs.appendPlainText)
        self.worker.progress.connect(self.progress)
        self.worker.result.connect(self.status.setText)
        self.worker.finished.connect(self.finished)
        self.busy(True)
        self.worker.start()

    def progress(self,i,total):
        self.bar.setValue(int(i*100/total))
        self.status.setText(f"已处理 {i}/{total}" + (" 张" if self.source.currentIndex() == 1 else " 天"))

    def toggle(self):
        if not self.worker:
            return
        self.paused = not self.paused
        if self.paused:
            self.worker.control.ready.clear()
            self.pause.setText("继续")
            self.status.setText("暂停中")
        else:
            self.worker.control.ready.set()
            self.pause.setText("暂停")

    def cancel(self):
        if self.worker:
            self.worker.control.stop()
            self.pause.setEnabled(False)
            self.stop.setEnabled(False)
            self.status.setText("正在停止，等待网络请求退出…")

    def finished(self):
        worker = self.worker
        self.worker = None
        if worker:
            worker.deleteLater()
        self.paused = False
        self.pause.setText("暂停")
        self.busy(False)
        self.update_stats()
        self.local_source.setCurrentIndex(self.source.currentIndex())
        self.refresh_gallery()

    def closeEvent(self,event):
        if self.worker:
            self.cancel()
            event.ignore()
        else:
            a = self.bing_archive.stop()
            b = self.spotlight_archive.stop()
            if not (a and b):
                event.ignore()
                return
            self.settings.sync()
            super().closeEvent(event)

if __name__ == "__main__":
    app = QApplication(sys.argv)
    window = Window()
    if "--smoke-test" in sys.argv:
        assert window.bing_archive.source == 0 and window.spotlight_archive.source == 1
        assert window.unlimited.isChecked() and not window.start.isEnabled()
        assert window.end.date() == QDate.currentDate()
        window.source.setCurrentIndex(1)
        assert window.active_folder().endswith("Spotlight") and not window.exif.isEnabled()
        window.unlimited.setChecked(False)
        assert window.start.isEnabled()
        window.close()
        sys.exit(0)
    window.show()
    sys.exit(app.exec())
