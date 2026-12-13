# BingWallpaperDownloader

**English** · [简体中文](README.zh-CN.md)

Explore Bing daily wallpapers and Windows Spotlight on Windows and Linux. Search by title, place or date, save favorites, batch download 4K photos or change your desktop wallpaper each day.

[![GitHub Stars](https://img.shields.io/github/stars/Kesuy/BingWallpaperDownloader?style=flat&label=GitHub%20Stars&color=916819)](https://github.com/Kesuy/BingWallpaperDownloader/stargazers)
[![Total GitHub release asset downloads](https://img.shields.io/github/downloads/Kesuy/BingWallpaperDownloader/total?style=flat&label=GitHub%20downloads&color=286B78)](https://github.com/Kesuy/BingWallpaperDownloader/releases)
[![Windows build](https://github.com/Kesuy/BingWallpaperDownloader/actions/workflows/native-windows.yml/badge.svg)](https://github.com/Kesuy/BingWallpaperDownloader/actions/workflows/native-windows.yml)
[![Rust + NSH](docs/badges/project.svg)](https://github.com/Kesuy/BingWallpaperDownloader/tree/main/desktop)

## Download

[![Free download for Windows x64](docs/badges/download-windows-en.svg)](https://github.com/Kesuy/BingWallpaperDownloader/releases)

| System | Getting started |
| --- | --- |
| Windows x64 | Download the standalone portable EXE and run it directly. Older releases distributed as ZIP require extraction. Target: Windows 10 1809 or later. |
| Linux x86_64 | Linux source is included; a validated AppImage for this project is not yet published. |

Download the native Windows edition from [GitHub Releases](https://github.com/Kesuy/BingWallpaperDownloader/releases). Future releases provide a standalone EXE and SHA-256 checksum; older native releases may still be ZIP packages. Earlier Python release packages are not the current native edition.

## The home gallery

**Light mode.** The latest Bing photo takes the center of the home page. Use the arrows to explore the past two weeks or pick a month in the sidebar. The screenshots below illustrate the inherited desktop gallery layout; they are reference images, not screenshots from the current build.

[![Light home gallery in English, with the December 2 cover above the photo grid](docs/screenshots/0.3.1/home-en-light.webp)](docs/screenshots/0.3.1/home-en-light.webp)

## Browse and download

- Search both collections with the magnifier in the title bar. Spotlight includes built-in thumbnails and shows loading progress for full-resolution previews. In China, recent Spotlight photos use Microsoft’s Office CDN first.
- Start with the latest photo or jump to any month in the sidebar. The archive opens offline and refreshes every 30 minutes when connected. Use the arrow keys to browse 1080p previews and Escape to return.
- Choose a month, all history, favorites or a date range in the download center, then select **Start download**. Original UHD is the default. You can also choose 4K, 2K or 1K. Pause, retry or clear tasks. Matching photos already on disk are reused.
- Enable the optional independent minimum resolution filter (1K, 2K or 4K). With filtering off, lower-resolution originals are allowed; images are never upscaled by the application.
- In Settings → Storage, switch the Bing download provider between the official Bing CDN and `bing.ee123.net`. Spotlight continues to use its own original sources.
- Browse downloaded Bing and Spotlight images separately in the local gallery, with individual counts and no file moves. Open your download folder to preview photos, set wallpaper or select multiple files for deletion. The confirmation shows how many files you selected.

**Dark mode.** The sidebar, title bar and gallery share a dark background. Dates and photo captions stay visible as you browse.

[![Dark home gallery in English, showing the same cover and dated thumbnails](docs/screenshots/0.3.1/home-en-dark.webp)](docs/screenshots/0.3.1/home-en-dark.webp)

## File naming

Bing downloads use the date and original image description. Spotlight downloads add the `spotlight-` prefix and retain the original image title.

```text
2026-12-13 - 夕阳下的冰岛马.jpg
spotlight-2026-12-13 - 警戒的美洲驼.jpg
spotlight-2026-12-13 - Shy sprinter.jpg
spotlight-2026-12-13 - Moor to love.jpg
```

When a Spotlight title is missing, the source filename is used. Same-name conflicts are numbered, and resized variants retain their resolution suffix.

## Automatic wallpaper and preferences

Set a daily time or change wallpaper every 1–1439 minutes after login. The repeating schedule can use the latest image on its first successful run each day and then choose from history or favorites. Windows and Plasma support individual monitors. GNOME sets the whole desktop. Other Linux desktops use the wallpaper portal when available.

Appearance and language follow the system by default. Choose light or dark mode, adjust the font size, and change the download folder, login startup or tray behavior in Settings. The interface supports Chinese, English, Japanese, Korean, Russian and French.

The palette and language buttons in the title bar work while the gallery stays open. This recording switches from light to dark and from Chinese to English, then back.

![The running app switching theme and interface language from the title bar](docs/screenshots/0.3.1/theme-language.webp)

## Development and build

The desktop application uses Rust + NSH and the built-in gosh-dl download engine. Install Rust and the pinned NSH 0.9.0 CLI, then run from the repository root:

```powershell
./scripts/build-nsh-windows.ps1
```

The native edition uses its own [Windows build workflow](https://github.com/Kesuy/BingWallpaperDownloader/actions/workflows/native-windows.yml). Automatic software updates are disabled until an independently signed update channel is configured.

## License and credits

The bundled archive incorporates verified corrections and supports offline browsing. Photographs belong to their photographers and respective rights holders. [Corrections](assets/data/zxyongyo-bing-wallpaper-corrections.json)

Maintained and modified by Kesuy · [GPL-3.0](LICENSE) · [Copyright, source and modification notices](NOTICE.md) · Distributed without warranty.
