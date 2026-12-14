## 简体中文

- 修复超大 JPEG 原图因超过 6711 万像素解码限制而无法保存的问题，例如 2022-07-20 月相壁纸。超大原图按原始字节保存，检查图片格式、尺寸、文件长度（来源提供时）及 JPEG 结束标记；聚焦原图仍校验 SHA-256。缩放和预览继续保留内存安全限制，不强制解码超大原图。
- 下载中心新增独立的「下载类别」，可单独选择必应、聚焦，或同时选择两类。全部历史、当月、收藏和日期范围均根据选中的类别计算任务，不再依赖主页切换。
- 下载任务增加壁纸类别标识；同一天的必应和聚焦图片按各自标识建立任务，不会互相覆盖。
- 版本号进入 0.4.0，后续补丁版本仅使用 0–9，超过 9 时递增次版本。

直接下载 Windows x64 单文件 EXE 后运行，无需解压。附 SHA-256 校验文件及 GPL-3.0 授权声明；未签名 EXE 可能触发 SmartScreen。

## English

- Fixed oversized JPEG originals being rejected by the 64 Mi-pixel decoding limit, such as the Moon Phases wallpaper dated July 20, 2022. Large originals are saved byte-for-byte, with format, dimensions, available content length and JPEG end-marker checks. Spotlight originals retain SHA-256 verification. Resizing and previewing remain subject to memory safety limits.
- The Download Center now has independent category selection: Bing, Spotlight, or both. All history, the current archive month, favorites and date ranges use the selected categories rather than the Home gallery selection.
- Download tasks display their wallpaper category. Bing and Spotlight photos from the same day retain separate task identities.
- Version numbering moves to 0.4.0. Future patch numbers use 0–9 and roll over to the next minor version after 9.

Download and run the standalone Windows x64 EXE directly. SHA-256 checksums and GPL-3.0 notices are included. The unsigned executable may trigger SmartScreen.
