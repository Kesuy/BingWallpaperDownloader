# Bing Wallpaper Downloader · 必应壁纸下载器

Windows Fluent 风格桌面应用，基于 PySide6 + QFluentWidgets。

## 功能
- UHD JPEG 下载、起止日期、按最新日期增量下载、按日期跳过已有壁纸。
- 自动清理文件名：2026-12-13 - 夕阳下的冰岛马.jpg。
- 后台线程、暂停/继续、停止、失败重试、进度日志。
- 可选 EXIF 日期写入、本地图片预览、主题切换、保存目录记忆。

开始日期默认不限（必应从 2010-01-01 开始；聚焦读取全部索引），结束日期默认今天；也可指定日期。必应增量模式不会自动补齐历史缺口。已有文件不会自动改名。停止可能需等待当前网络请求退出。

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

## Windows 聚焦（v1.1.0）

- 选择 Windows 聚焦壁纸后，图片保存到所选目录下的 `Spotlight` 子目录，必应图片仍保留在原目录。
- 使用 [pandaligx/bing-wallpaper-lib](https://github.com/pandaligx/bing-wallpaper-lib/blob/main/docs/windows-spotlight.md) 的四份公开归档索引，并在结束日期为今天时补充微软 Iris v4 中国区/美国区实时接口（placement=88000820）。感谢原项目维护者及上游归档贡献者。
- 横图保留原始 JPEG/PNG 字节，至少 1920×1080，不强行放大；SHA-256 验证、同日多图、跨索引去重。文件名包含完整摘要，聚焦不写入 EXIF，以免改变原始字节。
- 日期是索引收录、观察或合集日期，不能保证是微软首发日。历史记录并非每日都有；原图地址可能失效，日志会显示失败或索引不可用。
