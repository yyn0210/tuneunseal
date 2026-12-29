# 打包图标资源

本目录的安装包图标全部由现有应用图标 `crates/tuneunseal-app/assets/tray.ico` 派生，没有引入或重绘其他视觉素材。

`tray.ico` 含 16×16 与 32×32 两档帧；生成脚本只取其中最大的 32×32 帧作为全部图标的唯一母版，先以 Lanczos 放大到 1024×1024 作为大尺寸母版，再按目标尺寸缩放（16/24 从 32×32 直接缩小，32 保持原尺寸，48 及以上从 1024×1024 缩小）。不会使用 16×16 帧，也不会拼接其他帧。

| 文件 | 用途 | 生成方式 |
| --- | --- | --- |
| `tuneunseal.ico` | Windows 安装包、开始菜单/桌面快捷方式（由 `.iss` 写入安装目录） | 以 1024×1024 母版缩为 256×256 基图，Pillow 写入 16 / 24 / 32 / 48 / 64 / 128 / 256 px 多尺寸 ICO |
| `tuneunseal.icns` | macOS `AppIcon.icns` | 以 1024×1024 母版缩放生成 PNG 数据块，封装为 ICNS，包含 icp4–icp6、ic07–ic10、ic11–ic14（16–1024 px 及 16–256 的 @2x 档位） |
| `icons/<N>x<N>/tuneunseal.png` | Linux `.deb` 的 hicolor 图标与 `.tar.gz` 的 `icons/` 目录 | 以 32×32 母版 / 1024×1024 母版用 Lanczos 输出 16 / 24 / 32 / 48 / 64 / 128 / 256 px PNG |

## 可复现生成

生成脚本已入库：`packaging/assets/generate-icons.py`（Python 3.11 + Pillow，Lanczos 重采样）。在本仓库根目录执行：

```bash
python packaging/assets/generate-icons.py
```

脚本只读取 `crates/tuneunseal-app/assets/tray.ico` 并覆盖写入本目录的 `tuneunseal.ico`、`tuneunseal.icns` 与 `icons/<N>x<N>/tuneunseal.png`；它不是打包时的运行依赖，仅在替换应用图标时手工执行。生成后可用以下方式校验：Pillow 读取 ICO/ICNS 尺寸列表，Linux 通过 `desktop-file-validate` 与 `dpkg-deb --contents` 确认安装后的 PNG 图标存在。
