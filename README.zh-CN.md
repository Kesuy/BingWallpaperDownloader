# BingWallpaperDownloader · 必应壁纸下载器

[English](README.md) · **简体中文**

在 Windows 和 Linux 上浏览必应每日壁纸与 Windows 聚焦。按标题、地点或日期搜索历年照片，收藏喜欢的风景，批量下载 4K 壁纸，或让桌面每天自动换一张。

[![GitHub Stars](https://img.shields.io/github/stars/Kesuy/BingWallpaperDownloader?style=flat&label=GitHub%20Stars&color=916819)](https://github.com/Kesuy/BingWallpaperDownloader/stargazers)
[![GitHub 发行附件累计下载量](https://img.shields.io/github/downloads/Kesuy/BingWallpaperDownloader/total?style=flat&label=GitHub%20downloads&color=286B78)](https://github.com/Kesuy/BingWallpaperDownloader/releases)
[![Windows 构建](https://github.com/Kesuy/BingWallpaperDownloader/actions/workflows/native-windows.yml/badge.svg)](https://github.com/Kesuy/BingWallpaperDownloader/actions/workflows/native-windows.yml)
[![Rust + NSH](docs/badges/project.svg)](https://github.com/Kesuy/BingWallpaperDownloader/tree/main/desktop)

## 下载

[![免费下载 Windows x64 便携版](docs/badges/download-windows-zh.svg)](https://github.com/Kesuy/BingWallpaperDownloader/releases)

| 系统 | 如何运行 |
| --- | --- |
| Windows x64 | 下载单文件 EXE 后直接运行；旧版 ZIP 仍需解压。目标系统为 Windows 10 1809 及以上。 |
| Linux x86_64 | 保留 Linux 源码，目前尚未发布经过验证的 AppImage 安装包。 |

在 [GitHub Releases](https://github.com/Kesuy/BingWallpaperDownloader/releases) 下载 Rust + NSH 原生版。后续版本直接发布单文件 EXE，并附 SHA-256 校验文件；已有原生版 ZIP 保持不变。此前的 Python 发行附件不属于当前原生版。

## 首页图库

**白天模式。** 最新的必应壁纸居中展示。点左右箭头翻看最近两周的照片，也可以从左侧选一个月份，直接回到那段时间。以下为现有图库布局的参考画面，并非当前构建的实测截图。

[![白天模式的中文首页，12 月 2 日首图下方按日期排列历史壁纸](docs/screenshots/0.3.1/home-zh-light.webp)](docs/screenshots/0.3.1/home-zh-light.webp)

## 浏览与下载

- 点标题栏的放大镜可同时搜索必应与聚焦。聚焦图库内置缩略图，打开照片后可查看高清预览加载进度。中国区优先通过微软 Office CDN 加载近期聚焦原图。
- 首页从最新日期开始，可按年、月跳转。离线时能浏览归档，联网后每 30 分钟刷新。打开 1080p 预览后用方向键切图，按 Esc 返回。
- 在下载中心选择当月、全部历史、收藏或日期范围，再点「开始下载」。默认下载 UHD 原图，也可选择 4K、2K 或 1K，可以暂停、重试或清理任务。符合条件的已有图片会直接复用。
- 在设置中可开启「跳过低分辨率壁纸」，独立选择最低下载分辨率 1K、2K 或 4K。关闭时允许保存当前来源提供的较低分辨率原图，任何模式都不主动放大图片。
- 在「设置 → 存储」中选择必应下载来源，可在必应官方 CDN 与 `bing.ee123.net` 之间切换，默认使用官方 CDN。Windows 聚焦的下载来源不受影响。
- 本地图库按必应和聚焦分别显示已下载的图片及各自数量，不移动现有文件。读取你选择的文件夹。可以预览、设为壁纸或批量删除，删除前会显示所选数量。

**夜间模式。** 侧栏、标题栏和图库共用深色背景。照片的日期和标题依然清晰，适合晚上慢慢翻看。

[![夜间模式的中文首页，同一张首图和历史壁纸切换到深色背景](docs/screenshots/0.3.1/home-zh-dark.webp)](docs/screenshots/0.3.1/home-zh-dark.webp)

## 文件命名

必应壁纸采用「日期 - 原壁纸名」，聚焦壁纸采用「spotlight-日期 - 原壁纸名」，不添加宣传标题、版权信息或重复日期。

```text
2026-12-13 - 夕阳下的冰岛马.jpg
spotlight-2026-12-13 - 警戒的美洲驼.jpg
spotlight-2026-12-13 - Shy sprinter.jpg
spotlight-2026-12-13 - Moor to love.jpg
```

聚焦历史图片没有标题时使用来源文件名；同名冲突追加编号，缩小尺寸的版本保留分辨率后缀。

## 自动壁纸与设置

可在固定时间每日换图，也可在登录后每 1～1439 分钟更换。周期模式支持当天首次成功使用最新图，之后从历史或收藏中随机挑选。Windows 和 Plasma 可指定显示器，GNOME 可设置整个桌面。其他 Linux 桌面使用可用的 Wallpaper Portal。

外观和界面语言默认跟随系统，另支持手动切换明暗模式和中、英、日、韩、俄、法六种语言。可在设置中调整字号、下载位置、自启和托盘。

在标题栏点调色盘切换明暗，再点「文/A」切换语言。下面是从白天切到夜间、从中文切到英文，再切回来的实机画面。

![在打开的图库中切换白天和夜间模式，再从中文切换到英文](docs/screenshots/0.3.1/theme-language.webp)

## 开发与构建

桌面版使用 Rust + NSH，下载由内置的 gosh-dl 处理。安装 Rust 与指定版本的 NSH 0.9.0 CLI 后，在仓库根目录执行：

```powershell
./scripts/build-nsh-windows.ps1
```

本项目使用独立的 [Windows 自动构建流程](https://github.com/Kesuy/BingWallpaperDownloader/actions/workflows/native-windows.yml)。暂未启用独立签名的自动软件更新渠道。

## 许可与来源

内置归档合并已核实的纠错记录，支持离线浏览。照片版权归摄影师及相应权利人所有。[纠错数据](assets/data/zxyongyo-bing-wallpaper-corrections.json)

Kesuy 维护与修改 · [GPL-3.0](LICENSE) · [版权、来源与修改声明](NOTICE.md) · 本软件不提供担保。
