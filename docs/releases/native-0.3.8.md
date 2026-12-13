## 简体中文

- 设置新增「跳过低于所选分辨率的壁纸」开关，默认关闭。开启后，UHD / 4K 至少为 3840 × 2160，2K 为 2560 × 1440，1K 为 1920 × 1080。分辨率不足的任务标记为已跳过，不保存低清图片，适用于必应和聚焦。
- 本地图库分为必应和聚焦两个分类，分别统计数量，支持分类内搜索、预览、全选和批量删除。兼容新旧文件名，不移动已有图片。
- 修复必应官方 CDN 历史图片 UHD 地址解析错误，避免误下载 1080P 图片或将低分辨率文件误判为 UHD。原图模式保留实际原图尺寸。
- 清晰度角标随必应下载来源重新检测，保留官方 CDN 和 bing.ee123.net 两个独立来源。
- 聚焦壁纸采用 `spotlight-日期 - 原壁纸名` 命名。通用标题优先提取来源文件中的景物名称，无有效标题时使用来源文件名。
- 修复并发下载时的聚焦文件名冲突（Windows error 183），同名自动编号，不覆盖已有文件。
- 下载 Windows x64 便携版 ZIP，解压后运行 `BingWallpaperDownloader.exe`。可通过 `SHA256SUMS.txt` 校验完整性。EXE 未签名，暂未启用独立签名自动更新渠道。GPL-3.0 授权及来源见 LICENSE 和 NOTICE.md。

## English

- Added an optional setting to skip wallpapers below the selected resolution, disabled by default. When enabled, UHD / 4K requires at least 3840 × 2160, 2K requires 2560 × 1440, and 1K requires 1920 × 1080. Smaller images are marked as skipped and not saved. Applies to both Bing and Spotlight.
- Separated the local gallery into Bing and Spotlight collections, with independent counts, search, previews, selection and bulk deletion. Existing filenames are supported without moving files.
- Fixed historical Bing CDN UHD URL parsing to avoid downloading 1080p assets by mistake or reusing low-resolution files as UHD. Original mode preserves the actual original dimensions.
- Resolution badges now recheck the selected Bing download provider. The official CDN and bing.ee123.net remain independent sources.
- Spotlight filenames use `spotlight-date - original title`. Generic titles fall back to the subject in the source filename, or the source filename itself when no meaningful title is available.
- Fixed concurrent Spotlight filename collisions (Windows error 183). Conflicting names receive a numeric suffix without overwriting existing files.
- Download the Windows x64 portable ZIP, extract it and run `BingWallpaperDownloader.exe`. Verify integrity with `SHA256SUMS.txt`. The EXE is unsigned and independent signed auto-updates are not enabled. See LICENSE and NOTICE.md for GPL-3.0 licensing and source notices.
