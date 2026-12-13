# BingWallpaperDownloader · 必应壁纸下载器

[English](README.md) · **简体中文**

一款由 Kesuy 维护的必应每日壁纸与 Windows 聚焦壁纸下载工具。

[![Stars](https://img.shields.io/github/stars/Kesuy/BingWallpaperDownloader)](https://github.com/Kesuy/BingWallpaperDownloader/stargazers)
[![Windows 构建](https://github.com/Kesuy/BingWallpaperDownloader/actions/workflows/native-windows.yml/badge.svg)](https://github.com/Kesuy/BingWallpaperDownloader/actions/workflows/native-windows.yml)
[![GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)

## 功能

- 必应壁纸和 Windows 聚焦独立归档，支持年月浏览、搜索、预览及收藏。
- 支持按月份、日期范围和全部历史批量下载。
- 必应双下载源：官方 CDN 与 `bing.ee123.net`，在设置 → 存储中自由切换。
- 支持原图、4K、2K、1K，实际清晰度取决于来源图片。
- 下载暂停、继续、重试、本地图库、自动更换壁纸。
- 深浅主题及多语言界面。

## 文件命名

```text
2026-12-13 - 夕阳下的冰岛马.jpg
spotlight-2026-12-13 - 警戒的美洲驼.jpg
spotlight-2026-12-13 - Shy sprinter.jpg
```

聚焦没有标题时使用来源文件名；同名冲突追加编号，缩小尺寸的版本保留分辨率后缀。

## 下载与构建

新版 Windows x64 正在验证。构建通过后，可从 [GitHub Actions](https://github.com/Kesuy/BingWallpaperDownloader/actions/workflows/native-windows.yml) 获取本项目的构建产物。之前的 Python 发行版不属于当前原生版。

安装 Rust 和指定版本 NSH 0.9.0 CLI 后，在仓库根目录运行：

```powershell
./scripts/build-nsh-windows.ps1
```

仓库保留 Linux 源码，目前尚未提供经过验证的定制版 Linux 安装包。

## 许可与致谢

本项目为 GPL-3.0 修改版，Kesuy 于 2026 年 12 月进行了修改。版权、来源与修改记录见 [NOTICE](NOTICE.md)，完整许可证见 [LICENSE](LICENSE)。壁纸版权归各自权利人。本软件不提供担保。
