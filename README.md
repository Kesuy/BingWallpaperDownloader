# BingWallpaperDownloader

**English** · [简体中文](README.zh-CN.md)

A desktop wallpaper browser and downloader for Bing daily wallpapers and Windows Spotlight, maintained by Kesuy.

[![Stars](https://img.shields.io/github/stars/Kesuy/BingWallpaperDownloader)](https://github.com/Kesuy/BingWallpaperDownloader/stargazers)
[![Build](https://github.com/Kesuy/BingWallpaperDownloader/actions/workflows/native-windows.yml/badge.svg)](https://github.com/Kesuy/BingWallpaperDownloader/actions/workflows/native-windows.yml)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)

## Features

- Independent Bing and Spotlight galleries with date navigation, search, previews and favorites.
- Batch downloads by month, date range or all available history.
- Two selectable Bing download providers: official Bing CDN and `bing.ee123.net`, configurable in Settings → Storage.
- Original UHD, 4K, 2K and 1K options; actual quality depends on the source image.
- Pause, resume and retry, local gallery and automatic wallpaper scheduling.
- Light/dark themes and multiple interface languages.

## File naming

```text
2026-12-13 - 夕阳下的冰岛马.jpg
spotlight-2026-12-13 - 警戒的美洲驼.jpg
spotlight-2026-12-13 - Shy sprinter.jpg
```

Spotlight originals without titles use the source filename. Same-name conflicts are numbered, and resized variants retain a size suffix.

## Download and build

Windows x64 builds of this edition are available as workflow artifacts after the [Native Windows build](https://github.com/Kesuy/BingWallpaperDownloader/actions/workflows/native-windows.yml) succeeds. The native edition is still being validated; earlier Python releases are not the current native application.

Build with Rust and the pinned NSH 0.9.0 CLI:

```powershell
./scripts/build-nsh-windows.ps1
```

Linux source is included, but this edition does not currently publish a validated Linux package.

## License and credits

This is a modified GPL-3.0 project, modified by Kesuy in December 2026. See [LICENSE](LICENSE) and [NOTICE](NOTICE.md) for copyright, upstream attribution and source details. Wallpaper images remain the property of their respective rights holders. Distributed without warranty.
