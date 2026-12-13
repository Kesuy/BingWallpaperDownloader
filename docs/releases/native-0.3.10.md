## 简体中文

- 移除 Windows 桌面版启动时的强制管理员提权，正常打开软件不再主动弹出 UAC。
- 周期自动换壁纸任务改为当前用户普通权限运行，与每日任务保持一致。
- 保留独立的最低分辨率过滤、双必应下载源、原图保存和本地图库分类功能。
- 若旧版本已创建最高权限的计划任务，普通权限可能无法修改它。遇到拒绝访问时，可在管理员权限下手动运行新版一次并重新保存相关计划设置，随后恢复普通启动，无需关闭系统 UAC。
- 直接下载 Windows x64 单文件 EXE，无需解压。未签名程序仍可能受到 SmartScreen 检查（与 UAC 不同）。

## English

- Removed mandatory administrator elevation at Windows desktop startup. Normal launches no longer request UAC elevation.
- Periodic wallpaper tasks now run with the current user's standard privileges, consistent with daily tasks.
- Retained the independent minimum-resolution filter, two Bing providers, original image saving and separate local galleries.
- Standard privileges may be insufficient to edit an elevated scheduled task created by an older version. If access is denied, run the new version as administrator once and save the schedule again, then resume normal launches. There is no need to disable UAC.
- Download the standalone Windows x64 EXE directly without extraction. The unsigned executable may still trigger a SmartScreen check, which is separate from UAC.
