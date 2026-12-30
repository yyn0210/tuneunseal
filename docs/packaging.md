# 打包与分发

本文档说明 TuneUnseal 三平台安装包的本地构建方法、产物命名、CI 工作流与未包含范围。README 的“安装包构建与分发”一节给出速览。

## 共享约定

- **版本号唯一来源**：根 `Cargo.toml` 的 `[workspace.package].version`（当前 `0.6.1`；支持 `x.y.z` 与 semver 预发布 `x.y.z-<prerelease>`）。打包脚本启动时调用 `packaging/check-version.sh`（Windows 为 `packaging/check-version.ps1`）校验它与以下位置一致，不一致会输出中文错误并以非 0 退出：
  - `crates/tuneunseal-core/src/model.rs` 的 `APP_VERSION` 与 `APP_USER_AGENT`；
  - `crates/tuneunseal-app/src/cli.rs` 的 `HELP_TEXT`；
  - `crates/tuneunseal-app/tests/cli_tests.rs` 的版本断言；
  - `Cargo.lock` 中 `tuneunseal-app` / `tuneunseal-core` / `tuneunseal-player` 的版本（构建使用 `--locked`，修改 `Cargo.toml` 版本后需运行 `cargo update --workspace --offline` 同步，否则脚本会提示锁定文件版本不一致并拒绝继续）；
  - 构建出的 release 二进制 `tuneunseal --version` 输出（`tuneunseal <version>`）。
- **构建命令**：`cargo build --release --locked -p tuneunseal-app --bin tuneunseal`（Windows 产物为 `target/release/tuneunseal.exe`，Unix 为 `target/release/tuneunseal`；macOS 按目标架构位于 `target/<target>/release/tuneunseal`）。打包脚本只打包该 release 二进制与必要元数据，不打包 `target/`、PDB、调试符号、源码或本地工具目录；支持 `--skip-build`（Windows 为 `-SkipBuild`）复用已构建二进制，Windows `-BinaryPath` 会把指定的二进制校验 `--version` 后实际传入 Inno Setup 打包，Linux/macOS 的 `--binary` 同理。
- **预发布版本兼容**：workspace 版本允许 semver 预发布（如 `0.2.0-beta.1`）。不同安装格式对版本字段的限制不同，脚本按以下规则映射，稳定版本映射前后完全相同：
  - Linux `.deb`：Debian 版本不允许用 `-` 表示 semver 预发布（`0.2.0-beta.1` 会被 dpkg 当作修订号并排序高于 `0.2.0`）；`build-linux.sh` / `verify-linux.sh` 将首个 `-` 及其后缀映射为 `~`（后续 `-` 转 `.`），即 `0.2.0-beta.1` → `0.2.0~beta.1`，保证预发布排在正式版之前。文件名与 `tuneunseal --version` 仍使用完整 workspace 版本。
  - macOS `Info.plist`：`CFBundleShortVersionString` 与 `CFBundleVersion` 均写入数值核心版本（去掉 `-` 及后缀，如 `0.2.0`），因为 Apple 要求 `CFBundleShortVersionString` 为三段点分整数（仅数字与点号），`CFBundleVersion` 也需为数字点分格式；完整预发布版本仍保留在 dmg 文件名与 `tuneunseal --version` 输出中。`build-macos.sh` 替换模板中的 `@SHORT_VERSION@` 与 `@BUILD_VERSION@`，`verify-macos.sh` 均断言为数值核心版本。
  - Windows 安装包：`AppVersion` 写入完整 workspace 版本，`NumericVersion` 写入数值核心版本（`/DNumericVersion`），详见下文 Inno Setup 小节。
- **产物目录**：仓库根目录 `dist/`（已加入 `.gitignore`，不提交二进制）。文件名均包含版本号与平台：
  - Windows：`TuneUnseal-<version>-Setup.exe`（与自动更新清单示例 `TuneUnseal-<version>-Setup.exe` 口径一致）
  - Linux：`TuneUnseal-<version>-linux-x86_64.deb`、`TuneUnseal-<version>-linux-x86_64.tar.gz`
  - macOS：`TuneUnseal-<version>-macos-universal.dmg`（universal 模式），或 `TuneUnseal-<version>-macos-arm64.dmg` + `TuneUnseal-<version>-macos-x64.dmg`（dual 模式）
  - 每个平台同时生成校验和文件：`dist/SHA256SUMS-windows.txt`、`dist/SHA256SUMS-linux.txt`、`dist/SHA256SUMS-macos.txt`。
  - 每个平台同时在 `dist/` 生成 CycloneDX 1.5 SBOM `tuneunseal-sbom-<version>.cdx.json`，并复制 8 份合规文件（`LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md`、`PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md`），供 CI artifact 与 GitHub Release 资产使用；Windows/macOS 还写入 `SIGNING_STATUS-*.txt`。Linux 没有签名状态文件，也不涉及平台代码签名。
- **法律与合规文件**：三平台安装包均随包附带仓库根目录 8 份合规文件。`LICENSE` 为 NO CLAUDE License 1.0（NCL-1.0，SPDX：`LicenseRef-NCL-1.0`，含 Part A NO CLAUDE Rider 与 Part B Apache License 2.0）；其余为 `NOTICE`、`THIRD_PARTY_NOTICES.md`、`PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md`。`build-*` 在打包前 fail-fast 检查 8 份文件存在且非空，`verify-*` 校验随包内容、SBOM、NCL-1.0 标识、`与各音乐平台无任何关联、未获授权或认可` 声明及 `MPL-2.0` 等许可说明。第三方依赖或 `Cargo.lock` 变更后须运行 `python tools/generate_third_party_notices.py` 更新清单，CI `preflight` 运行 `--check` 校验同步；SBOM 由 `python tools/generate_sbom.py` 从 `cargo metadata --offline --locked` 确定性生成，CI `sbom` job 与 `lint` 运行 `--check`；合规文件与声明由 `python tools/check_compliance_artifacts.py --repo-only` / `--release-assets` 校验；打包脚本只打包仓库已入库文件，不引用本地目录。
- **共享资源**：`packaging/assets/` 下的图标均由现有 `crates/tuneunseal-app/assets/tray.ico` 的最大 32×32 帧转换得到（`tuneunseal.ico` 多尺寸、`tuneunseal.icns`、`icons/<N>x<N>/tuneunseal.png`），可用入库脚本 `packaging/assets/generate-icons.py` 复现，细节见 `packaging/assets/README.md`；另有 `packaging/linux/tuneunseal.desktop`、`packaging/macos/Info.plist` 模板与 `packaging/windows/tuneunseal.iss`。
- **错误处理**：缺少打包工具、目录不可写、版本不一致、二进制缺失时脚本输出明确中文错误并以非 0 退出。脚本只依赖仓库已入库文件，不引用 `target/` 之外的本地目录、`.comet/`、`docs/comet/`、`.agents/` 或 `AGENTS.md`。

## Windows（Inno Setup）

**依赖**：Rust stable（MSVC 工具链与 Windows SDK，见 README“前置条件”）；Inno Setup 5 或 6。脚本按以下顺序探测 `ISCC.exe`：`-IsccPath` 参数 → 环境变量 `ISCC` → `PATH` 中的 `ISCC.exe` → 先在所有常用安装位置（`Program Files (x86)`、`Program Files`、`%LOCALAPPDATA%\Programs`，含 `%LOCALAPPDATA%\Programs\Inno Setup 6`）查找 `Inno Setup 6`，全部未找到后再查找 `Inno Setup 5`。缺失时给出中文错误并以非 0 退出。

**本地命令**：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\build-windows.ps1
# 复用已构建 release 二进制
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\build-windows.ps1 -SkipBuild
# 指定 ISCC 路径（或设置环境变量 ISCC）
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\build-windows.ps1 -IsccPath "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
```

**安装包行为**（`packaging/windows/tuneunseal.iss`）：

- 稳定 `AppId` 为 `{8F5C2D3A-6B7E-4A1D-9C0F-2E4B7A6D1C93}`，后续版本覆盖同一安装与卸载项；`build-windows.ps1` 通过 `/DAppVersion=<完整 workspace 版本>` 与 `/DNumericVersion=<数值核心版本>` 传入 `.iss`；`AppVersion` 与安装包文件名写入完整 workspace 版本，`VersionInfoProductVersion` 与 `VersionInfoTextVersion` 写入 `NumericVersion`（稳定版与 workspace 版本相同），`VersionInfoVersion` 为 `<NumericVersion>.0`。Windows 版本资源统一使用数值核心版本，因此预发布版本（如 `0.2.0-beta.1`）的 `ProductVersion` 与 `FileVersion` 均为 `0.2.0`，完整预发布字符串保留在安装包文件名与显示版本（`AppVersion` / `AppVerName`）中。
- **最低系统版本为 Windows 10**（`MinVersion=10.0`）；`ArchitecturesAllowed=x64` 只允许 64 位 x64 Windows。为同时兼容 Inno Setup 5 与 6，脚本保留 `x64` 标识：Inno Setup 6.3+ 可能给出该标识已弃用的编译警告（6.3+ 将其映射为 `x64os`），它不等同于 `x64compatible`，因此不支持 Arm64 Windows 上的 x64 模拟运行；这是已知限制，如需支持需改用 Inno Setup 6.3+ 专属标识并放弃 Inno 5 兼容。
- 系统默认（英文）安装向导；按用户安装（`PrivilegesRequired=lowest`，无需管理员/UAC），默认目录 `%LOCALAPPDATA%\Programs\TuneUnseal`；创建开始菜单快捷方式、可选桌面快捷方式（默认不勾选）、卸载程序和“应用和功能”条目；安装向导、快捷方式与卸载项使用应用图标。
- 安装 `tuneunseal.exe`、`tuneunseal.ico` 与 `docs\` 下 `README.md`、`LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md`、`PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md` 以及 `tuneunseal-sbom-<version>.cdx.json`；`-BinaryPath` 指定的二进制会经 `/DBinaryPath` 传入 `.iss` 的 `[Files] Source` 并安装为 `{app}\tuneunseal.exe`，不会回退打包默认路径文件。卸载只移除安装目录、快捷方式与卸载注册项，不删除应用实际使用的用户数据目录：`%LOCALAPPDATA%\TuneUnseal\TuneUnseal\data`（设置/曲库）、`%LOCALAPPDATA%\TuneUnseal\TuneUnseal\cache`（封面/更新缓存）。
- **可选 Authenticode 签名钩子**：设置 `TUNEUNSEAL_SIGN_CERT_PFX`（PFX 路径）、`TUNEUNSEAL_SIGN_CERT_PASSWORD`（可选 `TUNEUNSEAL_SIGN_TIMESTAMP_URL`，默认 `http://timestamp.digicert.com`）且 `signtool.exe` 可用时，脚本在打包后签名并用 `signtool verify /pa` 校验，写入 `dist/SIGNING_STATUS-windows.txt` 的 `SIGNING_STATUS: signed (Authenticode)`。凭证未配置时**不伪造已签名状态**：安装包保持未签名，脚本输出中文提示并写入 `SIGNING_STATUS: blocked (Windows Authenticode certificate not configured; unsigned installer; transitional auto-install disabled)`；安装时可能触发 Windows SmartScreen“未知发布者”提示，属预期行为。`verify-windows.ps1 -RequireSigned` 或环境变量 `TUNEUNSEAL_REQUIRE_SIGNING=1` 会拒绝未签名安装包。签名/公证凭证未全部就绪期间，应用内自动安装更新关闭（见 README“自动更新”过渡策略）。

**GUI 子系统与 CLI**：Windows release 二进制使用 Windows GUI 子系统（`crates/tuneunseal-app/src/main.rs` 的 `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]`），因此双击、快捷方式与 `Start-Process`（无参数）启动不会创建控制台窗口；debug 构建保持控制台子系统。释放版带 CLI 参数时会调用 `AttachConsole(ATTACH_PARENT_PROCESS)`（仅在尚无控制台且标准句柄缺失时）并把缺失的标准句柄绑定到 `CONOUT$`/`CONIN$`，已存在的管道/重定向句柄保持原样，因此 cmd 直接调用与管道/`2>&1`/重定向、PowerShell/Windows Terminal 通过管道或 `Start-Process -Wait` 调用时，`--help`/`--version`/插件 CLI 子命令/参数错误的输出与退出码（0/1/2）仍可用。`packaging/pe-subsystem.ps1` 读取 PE 可选头 `Subsystem` 字段（无需外部工具）：`build-windows.ps1` 打包前要求待打包二进制为 `Subsystem=2`，`verify-windows.ps1` 对 `target\release\tuneunseal.exe`（存在时）与安装后的 `tuneunseal.exe` 再次断言 `Subsystem=2`。Windows PowerShell 5.1 调用 GUI 子系统程序时不会等待直接调用返回，`check-version.ps1` 与 `verify-windows.ps1` 的版本校验使用 `& $exe --version 2>&1 | Out-String` 等待并捕获输出（仍保留 `2>&1`）；用户脚本需要同步等待或读取 `$LASTEXITCODE` 时也应使用管道或 `Start-Process -Wait`。

**验证**（`packaging/verify-windows.ps1`）：

```powershell
# 结构与元数据校验（不安装）
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\verify-windows.ps1
# 静默安装 → CLI 版本 → 快捷方式/卸载项 →（可选 GUI 冒烟）→ 静默卸载 → 清理与用户数据保留
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\verify-windows.ps1 -Install -SmokeGui
```

`verify-windows.ps1` 在稳定版断言安装包 `ProductVersion`/`FileVersion` 等于 workspace 版本，在预发布版断言二者为数值核心版本（`NumericVersion`，`FileVersion` 允许 `<NumericVersion>` 或 `<NumericVersion>.0`）；还会校验仓库与 `.iss` 的 8 份合规文件、`dist/` SBOM JSON 与版本、安装包 Authenticode 状态（`-RequireSigned` 时未签名/无效签名直接失败，否则未签名时输出明确的 `SIGNING_STATUS: blocked`），以及安装后的合规文件、SBOM、免责声明与许可关键词。`-Install` 模式会在应用真实的 `data` 与 `cache` 目录写入临时标记，卸载后验证目录和标记均保留，再清理这些临时标记。

也可手工执行：

```powershell
Start-Process .\dist\TuneUnseal-0.6.1-Setup.exe -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART' -Wait
& "$env:LOCALAPPDATA\Programs\TuneUnseal\tuneunseal.exe" --version   # tuneunseal 0.6.1
& "$env:LOCALAPPDATA\Programs\TuneUnseal\unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
```

## Linux（`.deb` + `.tar.gz`，x86_64）

**依赖**（Ubuntu 22.04+）：Rust stable、`build-essential pkg-config clang`、`dpkg`、`dpkg-dev`、`desktop-file-utils`（可选，用于 `desktop-file-validate`），以及 GPUI/音频所需开发包：

```bash
sudo apt-get install -y --no-install-recommends \
  build-essential pkg-config clang \
  libasound2-dev libfontconfig1-dev libfreetype6-dev \
  libx11-dev libx11-xcb-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev \
  libxcb-xfixes0-dev libxcb-xkb-dev libxcb-randr0-dev libxcb-shm0-dev libxcb-sync-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libxcursor-dev libxrandr-dev libxi-dev \
  libvulkan-dev libegl1-mesa-dev libgl1-mesa-dev \
  dpkg-dev desktop-file-utils
```

根 `Cargo.toml` 为 `gpui_platform` 启用了 `wayland` 与 `x11` 特性，否则 Linux 上的 GPUI 只有 headless 平台、无法打开窗口；这两个特性只作用于 Linux/FreeBSD 目标，不影响 Windows/macOS 构建，`Cargo.lock` 已同步更新。

**本地命令**：

```bash
./packaging/build-linux.sh            # 构建 release 并生成 .deb / .tar.gz / SHA256SUMS-linux.txt
./packaging/build-linux.sh --skip-build
./packaging/build-linux.sh --binary /path/to/tuneunseal
./packaging/verify-linux.sh           # 结构与解包运行校验（不安装）
sudo ./packaging/verify-linux.sh --install   # 额外实际安装 .deb、执行 tuneunseal --version 后移除
```

**`.deb` 元数据**：包名 `tuneunseal`、版本字段为 workspace 版本对应的 Debian 版本（稳定版与 workspace 版本相同；预发布版将 `-<prerelease>` 映射为 `~<prerelease>`，如 `0.2.0-beta.1` → `0.2.0~beta.1`，保证 dpkg 排序正确）、架构 `amd64`、`Section: sound`、`Maintainer`、`Description`、`Installed-Size`。`Depends` 在打包时根据实际链接库生成：优先使用 `dpkg-shlibdeps -O`（需要 `dpkg-dev`）；不可用时回退到 `ldd` + `dpkg-query -S` 推断包名。`md5sums` 一并生成。

注意 `Depends` 只覆盖 ELF 直接链接（`DT_NEEDED`）的库；GPUI/图形栈在运行时通过 `dlopen` 加载的库不会自动出现在 `Depends` 中，例如 Wayland 的 `libwayland-client0`、Vulkan/EGL/GL 的 `libvulkan1`/`libegl1`/`libgl1`、字体相关的 `libfontconfig1`/`libfreetype6`，以及 X11 会话可能用到的 `libx11-6` 等。常见桌面发行版默认已安装这些运行库；在精简容器或最小化系统中，请按会话类型手动安装（例如 X11/Wayland 桌面至少需要对应的 `libwayland-client0` 或 `libx11-6`、`libfontconfig1`、`libfreetype6` 与 `libvulkan1`/Mesa）。本期未把这些 dlopen 库写入 `Depends` 或 `Recommends`，属于已知限制。安装路径：

- `/usr/bin/tuneunseal`
- `/usr/share/applications/tuneunseal.desktop`
- `/usr/share/icons/hicolor/{16x16,24x24,32x32,48x48,64x64,128x128,256x256}/apps/tuneunseal.png`
- `/usr/share/doc/tuneunseal/README.md`、`/usr/share/doc/tuneunseal/LICENSE`、`/usr/share/doc/tuneunseal/NOTICE`、`/usr/share/doc/tuneunseal/THIRD_PARTY_NOTICES.md`、`/usr/share/doc/tuneunseal/PRIVACY.md`、`/usr/share/doc/tuneunseal/TERMS.md`、`/usr/share/doc/tuneunseal/COPYRIGHT.md`、`/usr/share/doc/tuneunseal/TAKEDOWN.md`、`/usr/share/doc/tuneunseal/SECURITY.md`、`/usr/share/doc/tuneunseal/tuneunseal-sbom-<version>.cdx.json`、`/usr/share/doc/tuneunseal/copyright`（`copyright` 中 `License` 字段为 `LicenseRef-NCL-1.0`，并指向 `LICENSE`/`THIRD_PARTY_NOTICES.md`）

**`.desktop` 入口**：`Type=Application`、`Name=TuneUnseal`、`Comment`（英文 + 中文）、`Exec=tuneunseal %U`、`Icon=tuneunseal`、`Terminal=false`、`Categories=AudioVideo;Audio;Player;`、`StartupWMClass=tuneunseal`、`StartupNotify=true`。应用在 `WindowOptions` 中显式设置 `app_id = Some("tuneunseal")`，GPUI Linux 后端会据此在 X11 写入 `WM_CLASS`（instance 与 class 均为 `tuneunseal`），在 Wayland 调用 `xdg_toplevel.set_app_id("tuneunseal")`，与 `.desktop` 的 `StartupWMClass` 保持一致，供任务栏分组、图标关联与窗口固定使用。运行时复核方式：X11 会话中运行 `tuneunseal` 后执行 `xprop WM_CLASS`（应显示 `"tuneunseal", "tuneunseal"`）；Wayland 会话中执行 `WAYLAND_DEBUG=client tuneunseal 2>&1 | grep set_app_id`（应显示 `xdg_toplevel@...set_app_id("tuneunseal")`）。本次 WSLg 验证仅完成协议握手与 `xdg_toplevel` 创建，未完成窗口显示，未取得该运行时证据。若桌面环境未刷新图标缓存，可重新登录或执行 `gtk-update-icon-cache` / `update-desktop-database`。

**`.tar.gz` 结构**：顶层目录 `TuneUnseal-<version>/`，包含 `tuneunseal`（可执行权限）、`README.md`、8 份合规文件（`LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md`、`PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md`）、`tuneunseal-sbom-<version>.cdx.json`、`tuneunseal.desktop` 与 `icons/<N>x<N>/tuneunseal.png`。解压后可直接运行 `./TuneUnseal-<version>/tuneunseal`。`verify-linux.sh` 同时校验 `.deb`/`.tar.gz` 内容、解包与安装后的合规文件、SBOM、免责声明与许可关键词；仓库检查包含 `LICENSE`/`NOTICE`/`THIRD_PARTY_NOTICES.md` 以及五份 M2 合规文件存在且非空。

**安装与卸载**：

```bash
sudo apt-get install -y ./dist/TuneUnseal-0.6.1-linux-x86_64.deb
tuneunseal --version
sudo apt-get remove -y tuneunseal
```

CI 在 `ubuntu-22.04` 原生 runner 上执行 `dpkg-deb --info/--contents/--field`、`tuneunseal --version`、`ldd`（无 `not found`）与 `desktop-file-validate`。运行 GUI 需要桌面会话、GPU/Vulkan 与 X11/Wayland 环境，CI 不做完整桌面交互测试。

## macOS（`.app` + `.dmg`，最低 macOS 11.0）

**依赖**：macOS（Xcode Command Line Tools 提供 `lipo`、`codesign`、`hdiutil`、`plutil`）、Rust stable 及两个目标：

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
```

**本地命令**：

```bash
./packaging/build-macos.sh                 # 默认 universal：分别构建 arm64/x86_64，lipo 合并后打包 dmg
./packaging/build-macos.sh --skip-build
./packaging/build-macos.sh --mode dual     # 若 universal 不可行：分别产出 arm64 与 x64 两个 dmg
./packaging/verify-macos.sh                # 自动识别 universal 或 dual，校验 plist/lipo/codesign/hdiutil
```

**构建流程**：分段使用 `cargo build --release --locked -p tuneunseal-app --bin tuneunseal --target <target>` 构建 `aarch64-apple-darwin` 与 `x86_64-apple-darwin`；两个单架构二进制均先用 `file` 与 `lipo -archs` 静态校验架构，再按 `uname -m` 只执行与当前主机架构一致的那个做 `--version` 校验（Intel 主机执行 `x86_64`，Apple Silicon 执行 `arm64`），不会在 Intel 主机上执行 arm64 二进制。universal 模式随后用 `lipo -create` 合并并用 `lipo -archs` 确认同时含 `arm64` 与 `x86_64`，再在主机上执行合并后的通用二进制校验 `--version`（通用二进制在两种 Mac 上均可运行对应切片）。dual 模式同样只执行主机架构二进制，另一架构依赖静态格式与校验和验证。切换 `universal` / `dual` 模式时 `build-macos.sh` 会清理 `dist/` 中相反模式的旧 dmg，`verify-macos.sh` 的 `auto` 模式在同时存在 universal 与 dual 产物时会报错并要求显式指定 `--mode`，且仅接受当前 `SHA256SUMS-macos.txt` 中列出的 dmg。应用包 `TuneUnseal.app` 结构：

- `Contents/MacOS/tuneunseal`
- `Contents/Info.plist`（由 `packaging/macos/Info.plist` 模板替换 `@SHORT_VERSION@` 与 `@BUILD_VERSION@` 为数值核心版本生成）
- `Contents/Resources/AppIcon.icns`（来自共享图标 `packaging/assets/tuneunseal.icns`）
- `Contents/Resources/README.md`
- `Contents/Resources/LICENSE`
- `Contents/Resources/NOTICE`
- `Contents/Resources/THIRD_PARTY_NOTICES.md`
- `Contents/Resources/PRIVACY.md`
- `Contents/Resources/TERMS.md`
- `Contents/Resources/COPYRIGHT.md`
- `Contents/Resources/TAKEDOWN.md`
- `Contents/Resources/SECURITY.md`
- `Contents/Resources/tuneunseal-sbom-<version>.cdx.json`
- `Contents/PkgInfo`

`Info.plist` 关键字段：`CFBundleName` / `CFBundleDisplayName` = `TuneUnseal`、`CFBundleExecutable` = `tuneunseal`、`CFBundleIdentifier` = `com.janeluo.tuneunseal`、`CFBundleShortVersionString` 与 `CFBundleVersion` 均等于数值核心版本（如 `0.2.0`；Apple 要求 `CFBundleShortVersionString` 为三段点分整数，仅允许数字与点号，因此预发布后缀不写入 plist，完整版本保留在 dmg 文件名与 `tuneunseal --version`）、`CFBundleIconFile` = `AppIcon`、`LSMinimumSystemVersion` = `11.0`（构建时默认设置 `MACOSX_DEPLOYMENT_TARGET=11.0` 与之对齐）、`LSApplicationCategoryType` = `public.app-category.music`、`NSHighResolutionCapable` = `true`。未写入任何伪造的签名或公证字段。

**可选 Developer ID 签名与公证钩子**：设置 `TUNEUNSEAL_MACOS_SIGN_IDENTITY` 与 `TUNEUNSEAL_MACOS_NOTARY_PROFILE`（可选 `TUNEUNSEAL_MACOS_KEYCHAIN` 指定 keychain）后，`build-macos.sh` 使用 `codesign --force --deep --options runtime --timestamp --sign <identity>` 做 hardened runtime 签名并校验，随后 `xcrun notarytool submit <dmg> --keychain-profile <profile> --wait`、`stapler staple` 与 `stapler validate`，写入 `dist/SIGNING_STATUS-macos.txt` 的 `SIGNING_STATUS: signed (Developer ID + notarization)`。未配置凭证时回退 **ad-hoc 签名**（`codesign --force --deep --sign -`，`codesign --verify --deep --strict` 通过），并在 `dist/SIGNING_STATUS-macos.txt` 输出 `SIGNING_STATUS: blocked（未配置 ...，仅 ad-hoc 签名，未公证；过渡版本自动安装更新已关闭）`，不伪造公证或 Developer ID 状态。

随后用 `hdiutil create -format UDZO` 生成只读压缩 dmg，内含 `TuneUnseal.app` 与 `/Applications` 符号链接；构建脚本执行 `hdiutil verify` 并挂载只读检查后卸载。`verify-macos.sh` 再次校验 plist 字段、`lipo -archs`、挂载内容、`tuneunseal --version`、8 份合规文件、SBOM、免责声明与许可关键词；已配置开发者签名时要求 Developer ID、hardened runtime、TeamIdentifier 与 `spctl` 通过，仅 ad-hoc 时允许但在 `TUNEUNSEAL_REQUIRE_SIGNING=1` 下失败并输出明确阻塞信息。

**架构策略**：默认 `universal`（优先）。若当前依赖或工具链导致 universal 合并/构架不可行，可在 `workflow_dispatch` 选择 `dual` 或本地使用 `--mode dual`，产出 `TuneUnseal-<version>-macos-arm64.dmg` 与 `TuneUnseal-<version>-macos-x64.dmg`；两者包含相同的 `.app` 结构与校验步骤。

**Gatekeeper 与未签名说明**：若发布时未配置 Apple Developer ID 签名与 notarization（公证）凭证（当前仓库默认状态，`SIGNING_STATUS: blocked`），不能保证“双击即可安装”；此时应用内自动安装更新按过渡策略关闭，安装包仅供按 `SHA256SUMS.txt` 与签名状态核对后手动安装。首次打开时 Gatekeeper 可能提示“无法验证开发者”，可：

1. 在 Finder 中右键 `TuneUnseal.app` →“打开”→ 再次确认“打开”；或
2. 打开“系统设置 → 隐私与安全性”，在“安全性”区域点击“仍要打开”。

从网络下载的 dmg 若被隔离，也可对已复制到“应用程序”的应用执行 `xattr -dr com.apple.quarantine /Applications/TuneUnseal.app`（非必需，仅用于本地自用排查）。

## CI 工作流（`.github/workflows/package.yml`）

- **触发**：`workflow_dispatch`（可选 `macos_mode: universal | dual`，默认 `universal`；`publish` 默认 `false`）与推送 `v*` tag。普通分支 push、PR 不触发。**推送 `v*` tag 只做构建、校验、SBOM 与合规扫描，永不发布 Release**；只有 `workflow_dispatch` 在匹配 tag 上显式 `publish=true` 并经 `release` environment 人工审批后才发布。
- **权限**：顶层 `permissions: contents: read`；只有 `publish` job 单独声明 `contents: write` 并绑定 `environment: release`，使用内置 `GITHUB_TOKEN`，不新增 PAT；签名凭证为可选 secrets/vars，未配置时输出明确阻塞信息。日志不打印 token。
- **preflight job**（`needs` 起点，`packaging/release-preflight.sh`）：校验 tag 与 `Cargo.toml` / `APP_VERSION` / `APP_USER_AGENT` / `HELP_TEXT` / CLI 测试断言 / `Cargo.lock` workspace 包版本一致；运行 `python3 tools/generate_third_party_notices.py --check` 确认 `LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md` 及五份 M2 合规文件存在且非空；运行 `python3 tools/check_compliance_artifacts.py --repo-only` 与 `node tools/scan-sensitive.mjs source`。`release-preflight.sh` 对 `push` 事件始终输出 `publish=false`；`workflow_dispatch` 默认 `publish=false`，`publish=true` 仅允许在匹配的 `v*` tag 与 `yyn0210/tuneunseal` 仓库执行，否则明确失败；输出 `version`、`tag`、`prerelease`、`publish`。
- **sbom job**（`needs: preflight`）：安装 Rust stable、`cargo fetch --locked`，运行 `python3 tools/generate_sbom.py --version "$VERSION" --output dist/tuneunseal-sbom-$VERSION.cdx.json` 并立即 `--check` 验证确定性重生成，上传 `TuneUnseal-sbom` artifact。
- **原生 runner 矩阵**（均 `needs: preflight`）：
  - `windows`（`windows-latest`）：安装 Rust stable、缓存 Cargo、`choco install innosetup` 安装 Inno Setup 6 → 可选导入 Authenticode PFX 到 runner 临时目录（未配置 secrets 时跳过并输出 blocker）→ `packaging/build-windows.ps1`（生成 SBOM、复制合规文件、可选签名并写 `SIGNING_STATUS-windows.txt`）→ `packaging/verify-windows.ps1 -Install`（静默安装、CLI 版本、卸载清理、合规/SBOM/签名状态检查）→ `node tools/scan-sensitive.mjs artifacts` 扫描 → 上传 `TuneUnseal-windows-x64` artifact（`TuneUnseal-*-Setup.exe`、`SHA256SUMS-windows.txt`、`SIGNING_STATUS-windows.txt`、SBOM 与 8 份合规文件）。
  - `linux`（`ubuntu-22.04`）：安装 Rust stable、缓存 Cargo、安装 GPUI/打包系统依赖 → `packaging/build-linux.sh`（生成 SBOM、复制合规文件）→ `packaging/verify-linux.sh --install`（`dpkg-deb`、`ldd`、`desktop-file-validate`、实际安装后执行 `tuneunseal --version` 再移除、合规/SBOM 内容检查）→ `node tools/scan-sensitive.mjs artifacts` → 上传 `TuneUnseal-linux-x86_64` artifact（`.deb`、`.tar.gz`、`SHA256SUMS-linux.txt`、SBOM 与 8 份合规文件）。
  - `macos`（`macos-15-intel`，Intel runner；`macos-14` 已于 2026-11-02 由 GitHub 退役，arm64 runner 曾因容量不足排队 15 分钟被取消）：安装 Rust stable 与 `aarch64-apple-darwin`、`x86_64-apple-darwin`、缓存 Cargo → 可选导入 Developer ID 证书到临时 keychain 并用 `notarytool store-credentials` 创建 `tuneunseal-notary` profile（缺少任一 secret 时跳过并输出 blocker）→ `packaging/build-macos.sh`（交叉编译两架构并 lipo 合并为 universal，生成 SBOM/复制合规文件，可选 Developer ID 签名+公证，否则 ad-hoc 并写 `SIGNING_STATUS-macos.txt`）→ `packaging/verify-macos.sh`（plist/lipo/签名或公证状态/合规文件/SBOM/hdiutil）→ `node tools/scan-sensitive.mjs artifacts` → 上传 `TuneUnseal-macos` artifact（`TuneUnseal-*-macos-*.dmg`、`SHA256SUMS-macos.txt`、`SIGNING_STATUS-macos.txt`、SBOM 与 8 份合规文件）。macOS 自带 `/bin/bash` 为 3.2，`set -u` 下 `$VAR` 后紧跟全角/中文等非 ASCII 字符时会把该字符首字节并入变量名并报 `unbound variable`；`packaging/*.sh` 对后接非 ASCII 的变量统一写 `${VAR}`，`test-release-scripts.sh` 含对应扫描断言。
- **compliance job**（`needs: [preflight, windows, linux, macos, sbom]`）：下载全部 `TuneUnseal-*` artifact 合并到 `release-assets/`；确认 SBOM 存在且与确定性生成一致；确认 8 份合规文件已随平台 artifacts 打包；运行 `node tools/scan-sensitive.mjs artifacts release-assets` 与 `python3 tools/check_compliance_artifacts.py --release-assets release-assets --version "$VERSION"`（校验三平台安装包命名、必需文档、CycloneDX SBOM 结构/版本/禁用依赖、`SHA256SUMS*.txt`）；通过后上传 `TuneUnseal-release-bundle` artifact。任一平台或合规检查失败，后续 `publish` 不会运行。
- **Artifact 名称**：`TuneUnseal-sbom`、`TuneUnseal-windows-x64`、`TuneUnseal-linux-x86_64`、`TuneUnseal-macos`、`TuneUnseal-release-bundle`。平台 artifact 内附带该平台的 `SHA256SUMS-*.txt`、SBOM 与 8 份合规文件；签名状态文件按平台写入 `dist/SIGNING_STATUS-*.txt`。
- **publish job**：`needs: [preflight, windows, linux, macos, sbom, compliance]`，`environment: release`（需在仓库 Settings → Environments 为 `release` 配置 required reviewers，实现人工审批），仅当 `github.event_name == 'workflow_dispatch'`、`publish=true`、`github.repository == 'yyn0210/tuneunseal'`、`github.ref_type == 'tag'` 且 tag 与 preflight 输出一致时运行；同一 tag 通过 `concurrency` 串行化。下载 `TuneUnseal-release-bundle` 到 `release-assets/`，再次运行敏感扫描后调用 `packaging/release.sh`：
  - 校验三平台安装包齐全且非空（macOS universal 或 dual 成对，拒绝混合/不完整），要求 SBOM 与 8 份合规文件存在且非空，若含平台 `SHA256SUMS-*.txt` 则先校验；
  - 按实际下载的全部发布资产生成统一 `SHA256SUMS.txt`（裸文件名、不包含自身；安装包、SBOM 与合规文件均计入），并在本地自检；
  - 通过 `releases/generate-notes` API 获取上一 tag 以来的变更/合并记录并嵌入中文 Release 正文（不可用时回退本地 `git log`），正文包含合规文件与 SBOM 列表、安装包表格、架构与最低系统要求、安装/首次打开说明、校验命令、按实际 `SIGNING_STATUS-*.txt` 生成的签名/公证状态与过渡策略提示、`tuneunseal.update.v2` 说明和文档链接；
  - 使用 GraphQL `repository(owner, name).release(tagName:)` 查询同 tag 的 Release（REST `GET /releases/tags/{tag}` 对 draft 返回 404，不能用于首轮发布查找）：不存在则 `gh release create --draft` 创建并再次经 GraphQL 取得 `databaseId`；存在则复用（包括 draft 重跑）。查询结果用非空白 ASCII 单元分隔符（`\u001f`）序列化，避免 Release 标题为空/null 时 bash `read` 折叠空字段导致列错位；
  - **draft 路径**：`gh release upload --clobber` 上传全部资产与 `SHA256SUMS.txt`（draft 尚未公开，`--clobber` 失败最多使 draft 暂时缺资产，重跑会重新上传并恢复），随后分页查询远端资产名并逐个下载：既用本地 `SHA256SUMS.txt` 校验所有资产，又逐字节比对下载的 `SHA256SUMS.txt` 与本地生成内容；若远端存在非预期资产（如残留 `staging-*`/`backup-*` 或旧 dmg）则明确失败并要求手动清理；
  - **已发布 Release 重跑路径**（绝不使用 `--clobber`）：先分页列出远端资产并拒绝任何非预期资产（残留 `staging-*`/`backup-*`、切换 macOS universal/dual 模式遗留的旧 dmg 等），再下载本次预期资产到临时备份目录并与本地逐个比对 SHA-256，仅名称缺失或内容变化的资产进入替换集合；未变化的资产不重传。变化资产先以唯一的 `staging-<run_id>-<attempt>-<random>-*` 名称上传并下载校验，全部通过后才把旧资产改名为 `backup-<run_id>-<attempt>-<random>-*`、再把 `staging-*` 改名为正式名称；随后再次下载全部资产复核（含 `SHA256SUMS.txt` 逐字节比对），通过后才删除 `backup-*` 并再次确认无残留资产。上传失败时按本次 token 清理 `staging-*`，清理失败会如实提示远端可能残留 `staging-*`（不会误报“已清理”）；改名或最终复核失败时删除本次新资产，并按远端 `backup-<token>-*` 列表对账把旧资产改回原名（改名/删除响应丢失都会查询远端确认），原资产字节与名称保持不变；swap 关键阶段收到 TERM/INT 时会尽力执行同一回滚（SIGKILL 等无法捕获的中断或清理旧备份阶段被中断时，可能留下 `staging-*`/`backup-*`，下次运行会明确拒绝并要求手动清理）。若远端资产与本次产物完全一致则跳过替换，仅刷新说明；
  - 核对通过后刷新标题/正文：GitHub REST `PATCH /repos/{owner}/{repo}/releases/{id}` 的 Release 标题字段是 `name`（API 不存在 `title` 字段），脚本发送 `-F "name=$TITLE"`。仅在 draft → 发布时设置 `make_latest`（正式版 `prerelease=false, make_latest=true`；semver 预发布 tag 如 `v0.2.0-beta.1` 为 `prerelease=true, make_latest=false`）；已发布 Release 重跑只刷新标题/正文与 `prerelease`，不传 `make_latest`，因此重跑旧 tag 不会把仓库 latest 指针移回旧版本；
  - `release.sh` 直接调用时也会经 `packaging/check-version.sh` 复核 `--version` 与仓库版本一致，并限制 `--repo` 只能为 `yyn0210/tuneunseal`；所有失败路径捕获 `gh` stdout/stderr 并脱敏 `GH_TOKEN` 后输出，日志不打印 token；
  - 失败语义：新 Release 在发布前失败保持 draft（不会留下已发布的不完整 Release，重跑经 GraphQL 找到同一 draft 并继续）；已发布 Release 重跑在任一阶段失败都不会删除、清空或改变既有资产的字节与名称（替换走 staging/backup 可回滚流程）。不执行删除 Release 等管理动作；若远端存在非预期残留资产则拒绝继续并要求手动清理。
- 工作流只调用仓库内脚本，不在 YAML 中内联构建/发布逻辑；某平台失败时对应 job 独立标红，且 publish job 因 `needs` 不会运行。
- **静态检查**（`.github/workflows/lint.yml`）：在 `push`、`pull_request` 与 `workflow_dispatch` 上运行，`permissions: contents: read`，使用 `ubuntu-latest`；通过 `go install github.com/rhysd/actionlint/cmd/actionlint@v1.7.12` 安装并运行 `actionlint -color -verbose` 检查 `.github/workflows/*.yml`；运行 `shellcheck -S warning packaging/*.sh`；运行 `python3 tools/generate_third_party_notices.py --check`、`python3 tools/generate_sbom.py` 与 `--check`、`python3 tools/check_compliance_artifacts.py --repo-only`、`node tools/scan-sensitive.mjs source`；独立 `license-policy` job 通过 `taiki-e/install-action@v2` 安装 `cargo-deny` 并运行 `cargo deny check licenses bans sources`（`deny.toml` 允许 MIT/Apache-2.0/BSD/ISC/MPL-2.0 等并禁止已移除依赖回流）；最后运行 `bash packaging/test-release-scripts.sh` 执行发布脚本回归套件（依赖 runner 预装的 bash/coreutils/grep/sed/awk 等，不访问 GitHub）。
- **本地测试**：`bash packaging/test-release-scripts.sh`（187 项断言）使用 mock `gh` 覆盖 tag/版本不一致、非 tag ref、fork、push tag 永不发布、缺产物、不完整 macOS 产物、`SHA256SUMS.txt` 生成与自检、SBOM 与 8 份合规文件资产及校验和覆盖、首次发布（draft 对 REST `releases/tags` 返回 404、GraphQL 可发现）、draft 上传失败重跑恢复、`--clobber` 先删除同名旧资产的失败时序、已发布 Release 变化/未变化重跑、临时上传失败/改名失败/最终远端校验失败后的逐字节回滚、远端 `SHA256SUMS.txt` 内容比对、旧 tag 不被设为 latest、Release PATCH 仅接受 `name` 并拒绝 `title`、已发布 Release 标题不同/为空时刷新标题、清理失败如实提示残留 `staging-*`、拒绝非预期残留资产、改名/删除响应丢失后远端确认与 `backup-*` 对账回滚、分页与 run token 命名、`gh` stderr 透出及 mock 真正泄露 token 时的脱敏等场景，并扫描 `packaging/*.sh` 拒绝 `$VAR`/`$1` 后紧跟非 ASCII 字符的未加花括号写法（确保 macOS 自带 bash 3.2 在 `set -u` 下不会把全角标点首字节并入变量名），以及工作流静态一致性（`lint.yml` 含 `cargo-deny`/SBOM/合规检查、`package.yml` 绑定 `release` 人工审批环境且禁止 push 自动发布、`deny.toml` 策略与签名状态输出），不访问 GitHub。

## 发布流程（GitHub Releases）

发布流程的详细说明见 README“发布版本”与 [`docs/release-checklist.md`](release-checklist.md)，要点如下：

- 仅面向 `yyn0210/tuneunseal`；tag 必须为 `v<workspace Cargo.toml 版本>`，并与 `APP_VERSION`、`APP_USER_AGENT`、`HELP_TEXT`、CLI 测试断言及构建产物 `tuneunseal --version` 一致。
- 推送 `v*` tag 只触发构建/校验/SBOM/合规扫描，**禁止自动发布**；发布必须由维护者在匹配 tag 上 `workflow_dispatch` 并设置 `publish=true`，通过受保护的 `release` environment 人工审批后执行。
- 正式版 Release 标题 `TuneUnseal v<version>`，已发布状态、`prerelease=false`、draft→发布时 `make_latest=true`；预发布 tag 标记 `prerelease=true` 且 `make_latest=false`。
- 同一 tag 重复运行复用已有 Release（draft 经 GraphQL 发现后继续发布），不产生重复 Release；draft 使用 `--clobber` 重新上传并校验，已发布 Release 不使用 `--clobber`：内容未变化的资产不重传，变化资产经 `staging-*` 上传、旧资产改名 `backup-*`、切换正式名称并复核，失败自动回滚，原有资产字节与名称保持不变；已发布重跑不传 `make_latest`，标题/正文经 PATCH 的 `name`/`body` 字段刷新；远端存在非预期残留资产时拒绝继续。
- Release 资产包含三平台安装包（macOS universal 或 dual 成对）、统一 `SHA256SUMS.txt`、`tuneunseal-sbom-<version>.cdx.json` 与 8 份合规文件（`LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md`、`PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md`）；正文按实际 `SIGNING_STATUS-windows.txt` / `SIGNING_STATUS-macos.txt` 如实展示已签名或 `blocked` 状态与过渡策略，不伪造签名/公证状态。
- 签名/公证凭证通过可选 secrets（`TUNEUNSEAL_WIN_SIGN_CERT_B64`、`TUNEUNSEAL_WIN_SIGN_CERT_PASSWORD`、`TUNEUNSEAL_MACOS_CERT_P12_B64`、`TUNEUNSEAL_MACOS_CERT_PASSWORD`、`TUNEUNSEAL_MACOS_SIGN_IDENTITY`、`TUNEUNSEAL_MACOS_NOTARY_APPLE_ID`、`TUNEUNSEAL_MACOS_NOTARY_TEAM_ID`、`TUNEUNSEAL_MACOS_NOTARY_PASSWORD`）配置；缺失时构建继续但输出 `SIGNING_STATUS: blocked`，应用过渡策略关闭自动安装（`AUTO_INSTALL_ENABLED = false`）。
- 不包含：自动更新清单（`tuneunseal.update.v2`）生成/上传、修改默认更新地址、差分更新、回滚与后台更新服务、winget/Homebrew/apt 上架、删除 Release 等。

## 未包含范围

- 真实代码签名证书与公证账号本身（仓库仅提供可选签名/公证钩子、校验与显式阻塞输出，凭证须由发布方在 secrets 中配置）；未配置期间安装包为未签名/ad-hoc，应用自动安装更新关闭；
- 上架 winget、Homebrew、apt 等软件仓库；
- 自动更新清单（`tuneunseal.update.v2`，Ed25519 签名）的部署/上传（应用无默认更新地址，需自行部署 HTTPS 清单与签名安装包，示例与签名工具见 `docs/examples/update-manifest.example.json` / `tools/sign-update-manifest.py`）、差分更新、回滚与后台更新服务；
- 删除 Release、手动重排/剪裁已发布资产等 Release 管理动作（自动化仅创建/复用 Release、对 draft 重新上传、对已发布 Release 做可回滚的变化资产替换并刷新说明）；
- 32 位、Linux arm64、`.rpm`、AppImage；
- 平台账号、在线音源或内容分发服务；应用内合规与自动更新安全加固已包含在 M2 范围（见 README）。

## 验证状态说明

> 以下 PRODUCT-80 / PRODUCT-111 历史记录对应 M1 之前版本的自动发布流程（当时推送 tag 会自动发布、无人工审批，资产为 5 个）；M2 已改为手动触发 + `release` environment 人工审批、禁止 tag 自动发布，并新增 SBOM、8 份合规文件与签名状态资产。M2 最新本地验证见本节末尾。

- Windows：本机（Windows，Rust 1.100.1 stable）已完成 Inno Setup 5.5.9 与 Inno Setup 6.7.4 实机验证。Inno Setup 6.7.4 通过 per-user 安装、不传 `-IsccPath` 自动探测（`build-windows.ps1` 优先于 PATH 中的 Inno 5 找到 `%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe`）：稳定版执行完整 `build-windows.ps1`（含真实 `cargo build --release --locked`）生成 `dist/TuneUnseal-0.1.0-Setup.exe`（8.56 MiB，SHA-256 `2d84e2ae1654ccb3984fc39548044f44d6dfc7067fa6a362593086786103c9ed`），`verify-windows.ps1 -Install -SmokeGui` 退出 0，`ProductVersion`/`FileVersion` 均为 `0.1.0`，CLI 输出 `tuneunseal 0.1.0`；预发布版在临时副本中将 4 处版本改为 `0.2.0-beta.1` 并运行 `cargo update --workspace --offline` 同步 `Cargo.lock`，执行完整 `build-windows.ps1`（真实 release 二进制）生成 `TuneUnseal-0.2.0-beta.1-Setup.exe`（8.56 MiB，SHA-256 `7f7369c104afab4c130db93cc06d9b781fe0ba0df93287ade5e883a672cf3266`），`verify-windows.ps1 -Install -SmokeGui` 退出 0，`ProductVersion`/`FileVersion` 均为 `0.2.0`，卸载注册表 `DisplayVersion=0.2.0-beta.1`，CLI 输出 `tuneunseal 0.2.0-beta.1`。另在临时副本以桩 exe 与 Inno 6.7.4 验证 `-SkipBuild -BinaryPath` 路径同样通过，且以含空格自定义路径 `-BinaryPath` 打包后安装的 `tuneunseal.exe` SHA-256 与源二进制一致；篡改 `model.rs` 版本后 `check-version.ps1 -PrintVersionOnly`、`build-windows.ps1 -SkipBuild` 与 `verify-windows.ps1` 均非 0 退出并输出中文错误；卸载后 `%LOCALAPPDATA%\TuneUnseal\TuneUnseal\data` 与 `...\cache` 均保留。以上稳定版/预发布版验证均包含静默安装、开始菜单/桌面快捷方式、卸载注册项、GUI 启动冒烟、静默卸载。Inno Setup 6.7.4 编译 `ArchitecturesAllowed=x64` 时只输出已记录的弃用警告，构建与校验均通过。GitHub Actions `windows-latest` runner（Rust 1.101.0、`choco install innosetup` 安装 Inno Setup 6）在稳定版运行 `51997455473` 与预发布版运行 `51999908901` 中均完成真实 release 构建与 `verify-windows.ps1 -Install`（静默安装、`tuneunseal.exe --version` 分别输出 `tuneunseal 0.1.0` / `tuneunseal 0.2.0-beta.1`、产物版本资源核对、静默卸载）并通过。
- Linux：本机在 WSL Ubuntu 20.04（原生 ext4）与 GitHub Actions `ubuntu-22.04` runner 上均用真实 release 二进制验证。GitHub Actions 稳定版运行 `51997455473` 与预发布版运行 `51999908901` 的 `Linux x86_64 packages` job 均成功完成 `build-linux.sh`（含 `--locked` 真实 release 构建）、`verify-linux.sh --install`（`dpkg-deb`、`ldd`、`desktop-file-validate`、`.deb`/`.tar.gz` 解包运行 `tuneunseal --version` 分别输出 `tuneunseal 0.1.0` / `tuneunseal 0.2.0-beta.1`、实际安装后再执行 `tuneunseal --version` 并移除）并上传 `TuneUnseal-linux-x86_64` artifact；本地 WSL 另覆盖 `dpkg-shlibdeps` 主路径与 `dpkg-dev` 缺失时的 `ldd + dpkg-query` 回退路径。无桌面交互测试；`WAYLAND_DEBUG=client` 探测确认二进制向 WSLg Wayland compositor 发出 `wl_display.get_registry` 并创建了 `xdg_toplevel`，但受 WSLg 渲染初始化限制未完成窗口显示，因此未实测到 `set_app_id`/X11 `WM_CLASS`，运行时复核方式见上文 `.desktop` 小节。
- macOS：`Info.plist` 模板按 Apple 对 `CFBundleShortVersionString` 的三段点分整数要求写入数值核心版本（与 `CFBundleVersion` 一致），并以 Python `plistlib` 分别渲染校验稳定版 `0.1.0` 与预发布版 `0.2.0-beta.1`（渲染后两字段均为 `0.2.0`）；`.icns` 经 Pillow 识别出 16–512(@2x) 档位。`macos-14` 已于 2026-11-02 由 GitHub 退役且 arm64 runner 曾因容量不足排队被取消，CI 改用 `macos-15-intel`。首次真实 macOS 运行暴露了 bash 3.2 缺陷：`packaging/verify-macos.sh` 在 `set -u` 下 `$VERSION` 后紧跟全角冒号被并入变量名，报 `VERSION： unbound variable`；已修复为对后接非 ASCII 字符的变量统一写 `${VAR}` 并在 `test-release-scripts.sh` 增加扫描断言。修复后 GitHub Actions `macos-15-intel` 在稳定版运行 `51997455473`、预发布版运行 `51999908901`、同 tag 重跑 `52004863285`（universal）与 `52006644944`（dual）中均成功完成真实 release 交叉编译与 universal 合并、`lipo -archs` 输出 `x86_64 arm64`、ad-hoc 签名校验（`Signature=adhoc`）、`hdiutil verify` 通过、plist 数值版本检查以及解包后 universal 可执行文件 `tuneunseal --version` 输出对应完整版本；未交互启动 macOS 应用，x86_64 主机未原生执行 arm64 slice（arm64 侧仅由 `lipo`/`codesign` 校验），ad-hoc 签名未公证。
- 自动发布与静态检查（PRODUCT-80）：`actionlint` v1.7.12（带本地 `shellcheck` 0.11.0）对 `.github/workflows/package.yml` 与 `.github/workflows/lint.yml` 报 **0 错误**；`shellcheck -S warning packaging/*.sh` 全部通过；`bash -n packaging/*.sh` 与 PowerShell 语法解析通过；`bash packaging/test-release-scripts.sh` 完成 **181 项断言全部通过**（新增 `Cargo.lock` 版本不一致拒绝、macOS plist 数值版本占位符/渲染/断言、`macos-15-intel` runner 与 `lint.yml` 静态一致性、后接非 ASCII 字符变量必须使用花括号等检查）。GitHub `Lint` 工作流在 `master`（`97bb89a`，运行 `51997389058`）、tag `v0.1.0`（运行 `51997455407`）与 tag `v0.2.0-beta.1`（运行 `51999908911`）上均成功。真实 tag 发布 E2E 已执行：
  - 稳定版：推送 tag `v0.1.0`（`97bb89a`）触发运行 `51997455473`（<https://github.com/yyn0210/tuneunseal/actions/runs/51997455473>）成功；`preflight → Windows/Linux/macOS → publish` 全部成功，创建 Release `id=498791600`（<https://github.com/yyn0210/tuneunseal/releases/tag/v0.1.0>，`draft=false`、`prerelease=false`、latest 为 `v0.1.0`），5 个资产齐全；重新下载全部资产核对 `SHA256SUMS.txt` 与 GitHub API digest 一致，Release 中文正文（变更、安装包表、安装说明、校验命令、未签名提示）正确。
  - 预发布版：推送 tag `v0.2.0-beta.1`（clean snapshot commit `98aaa3e`，5 处版本文件同步为 `0.2.0-beta.1`）触发运行 `51999908901`（<https://github.com/yyn0210/tuneunseal/actions/runs/51999908901>）成功；创建 Release `id=498808473`（<https://github.com/yyn0210/tuneunseal/releases/tag/v0.2.0-beta.1>，`draft=false`、`prerelease=true`），正文含预发布横幅，`latest` 仍为 `v0.1.0`；重新下载 5 个资产并核对 `SHA256SUMS.txt` 与 API digest 一致。
  - 已发布 Release 同 tag 重跑：`workflow_dispatch`（ref `v0.1.0`，`publish=true`、`macos_mode=universal`）运行 `52004863285`（<https://github.com/yyn0210/tuneunseal/actions/runs/52004863285>）成功；复用同一 Release `id=498791600`（URL、创建/发布时间不变），5 个资产经 `staging-*`/`backup-*` 流程安全替换为新资产 ID 与摘要（构建产物字节非确定性，重新构建后摘要变化属预期），无残留临时资产，`latest` 不变；重跑后重新下载全部资产校验通过。
  - 已发布 Release 失败保护：`workflow_dispatch`（ref `v0.1.0`，`publish=true`、`macos_mode=dual`）运行 `52006644944`（<https://github.com/yyn0210/tuneunseal/actions/runs/52006644944>）在 `Publish GitHub Release` 按预期失败：检测到既有资产 `TuneUnseal-0.1.0-macos-universal.dmg` 非本次 dual 预期资产并拒绝继续；失败前后 Release ID、5 个资产 ID/大小/SHA-256/更新时间、正文与 `latest` 均未改变。
  - 资产摘要（当前 Release 实测，`verify-release.ps1` 重新下载校验通过）：`v0.1.0` Setup `612cb82d…`、deb `ab80a6ad…`、tar `38e7fa51…`、dmg `f0b08d62…`；`v0.2.0-beta.1` Setup `d72c763b…`、deb `b68f0cbf…`、tar `261727da…`、dmg `a2b2894f…`。未验证范围：真实桌面交互（Windows 本机 GUI 冒烟通过，Linux/macOS 仅命令行与包校验）、代码签名/公证、自动更新清单上传、自动发布在 tag 与版本不一致时的真实远端失败用例（mock 已覆盖）。

- M2 合规与发布工程（PRODUCT-113）本地验证：`python tools/generate_third_party_notices.py --check`、`python tools/check_compliance_artifacts.py --repo-only`、`python tools/generate_sbom.py --version 0.6.0 --output dist/tuneunseal-sbom-0.6.0.cdx.json` 与 `--check`、`node tools/scan-sensitive.mjs source`、`bash -n packaging/*.sh`、PowerShell 语法解析、`bash packaging/test-release-scripts.sh`（187 项断言全部通过，含 mock `gh` 发布回归与工作流静态一致性）以及 `cargo test --workspace` / `cargo build -p tuneunseal-app`。`actionlint`、`shellcheck` 与 `cargo-deny` 由 CI `Lint`/`Package` 工作流执行；本机未安装 `cargo-deny`，未执行真实签名/公证（凭证未配置），Windows Authenticode 与 macOS Developer ID/公证以可选钩子 + `SIGNING_STATUS: blocked` 显式阻塞输出，应用过渡策略关闭自动安装更新。未验证范围：真实签名证书/公证账号下的签名与公证端到端流程、真实 GitHub Actions 上的新包发布流程、自动更新清单在线部署。
