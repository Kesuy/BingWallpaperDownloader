# Bing Wallpaper Downloader · 必应壁纸下载器

Windows Fluent 风格桌面应用，基于 PySide6 + QFluentWidgets。

## 功能
- UHD JPEG 下载、起止日期、按最新日期增量下载、按日期跳过已有壁纸。
- 自动清理文件名：2026-12-13 - 夕阳下的冰岛马.jpg。
- 后台线程、暂停/继续、停止、失败重试、进度日志。
- 可选 EXIF 日期写入、本地图片预览、主题切换、保存目录记忆。

首次下载前可调整日期范围；增量模式不会自动补齐历史缺口。已有文件不会自动改名。停止可能需等待当前网络请求退出。

## 源码运行（Windows PowerShell）

    py -3.12 -m pip install -r requirements.txt
    py -3.12 -m unittest discover -s tests
    py -3.12 app.py

## 打包

    py -3.12 -m PyInstaller --noconfirm --clean --onefile --windowed --name BingWallpaperDownloader --collect-data qfluentwidgets app.py

输出 dist/BingWallpaperDownloader.exe。首版未签名。第三方依赖许可证需随分发包提供。

## 许可与声明

GPL-3.0-only；QFluentWidgets 使用 GPLv3 开源授权。壁纸与标题来源为第三方 bing.ee123.net，非微软官方软件；壁纸版权归各权利人。请遵守服务条款和版权要求。

[Releases](https://github.com/Kesuy/BingWallpaperDownloader/releases)
