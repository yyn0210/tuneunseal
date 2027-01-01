# TuneUnseal

TuneUnseal 是一款使用 **Rust + GPUI 0.3 + Rodio 0.23** 构建的跨平台桌面音乐播放器。采用通用桌面音乐播放器的信息架构：左侧导航与歌单、顶部搜索与导航、底部播放控制栏、右侧队列/歌词/频谱抽屉，并提供窗口内迷你播放器与沉浸歌词页；同时提供本地曲库管理、均衡器/DSP 音效、实时频谱、系统托盘与全局媒体键、自动更新，以及面向本地扩展的 **通用插件宿主 v2**（声明式界面槽位、配置表单、权限管理、审计日志、插件 CLI 与 WASM 沙箱）。在线搜索、在线播放与下载均由可选插件提供：仓库不预置插件、不内置任何音源。

本应用**无账号体系、无遥测、不上传播放记录**，除用户主动触发的更新检查与已安装插件按其授权发起的请求外不进行任何网络通信。

> 本版本在当前 **Windows** 环境完成本机构建、测试与启动验证；macOS / Linux 保留同一套跨平台源码与构建说明，真实 release 打包与安装校验已在 GitHub Actions 的 Windows / Linux / macOS runner 上执行（详见 `docs/packaging.md`），但本机未做 Linux / macOS 桌面交互实测。

## 界面截图（合成占位）

![发现音乐 · 深色主题](docs/design/screenshots/01-home-dark.png)

![本地音乐 · 深色主题](docs/design/screenshots/02-library-dark.png)

![在线搜索结果 · 深色主题](docs/design/screenshots/03-online-search-dark.png)

![歌词抽屉 · 当前行高亮](docs/design/screenshots/04-lyrics-drawer-dark.png)

![沉浸歌词页 · 当前行居中放大](docs/design/screenshots/05-immersive-lyrics-dark.png)

![迷你播放器 · 480×220 紧凑布局](docs/design/screenshots/07-mini-player-dark.png)

![本地音乐 · 浅色主题](docs/design/screenshots/08-library-light.png)

以上图片为脚本合成的占位图（`python tools/generate_synthetic_assets.py --only screenshots` 生成，保持原截图尺寸 1280×820、迷你 480×220），图内标注 `SYNTHETIC PLACEHOLDER`，并非实机运行截图，仅用于文档排版占位，不含真实曲库、专辑封面、歌词或第三方内容。完整清单与界面重构说明见 [`docs/ui-redesign.md`](docs/ui-redesign.md)。

## 功能一览

- **播放**：MP3、FLAC、WAV、OGG Vorbis、AAC（M4A/MP4）、AIFF、ALAC；播放/暂停、上一曲/下一曲、拖动进度、音量、静音；顺序播放 / 列表循环 / 单曲循环 / 随机播放；播放队列与曲目结束自动续播；倍速播放（0.5x/0.75x/1.0x/1.25x/1.5x/1.75x/2.0x，随设置持久化）；睡眠定时器（15/30/60 分钟倒计时暂停、播完当前曲目停止）；队列“下一首播放”、移除单项与清空；启动时恢复上次播放队列、当前曲目与进度（保持暂停）。
- **本地曲库**：添加文件夹递归扫描（后台执行、自动去重），支持拖放本地音频文件/文件夹到主窗口导入（单文件入库、文件夹登记为曲库根目录），lofty 读取标题/歌手/专辑/时长/封面/内嵌歌词（兼容标记为 ISO-8859-1 但实际为 GBK 或 UTF-8 编码的中文标签，自动修正乱码），同名 `.lrc` 优先；发现音乐、本地音乐（歌曲/专辑/歌手）、最近播放、我喜欢、搜索、歌单（新建/重命名/添加/移除/删除、M3U/M3U8 导入导出）；普通音频可编辑标题/歌手/专辑/歌词并写回文件标签；JSON 持久化。加密/专有容器格式不在支持范围，扫描与导入时会被明确跳过或拒绝，绝不尝试解密。
- **在线搜索（插件驱动）**：独立“在线搜索”页面聚合已安装且启用的 `online-search` 插件（显示插件清单名称）并发搜索，结果逐步显示并支持按歌名/歌手/专辑及字段前缀筛选；并行调用插件 `resolve` 补全直链/格式/大小（带总时间预算），无直链或仅试听片段默认隐藏并可切换查看；双击或点击播放按钮获取音频并缓存到 `<cache>/remote/<source_id>/<hash>.<ext>` 后交给播放引擎；可播放行支持单曲下载与勾选批量下载到设置页配置的下载目录（含封面自动嵌入）。音源勾选与每源条数持久化到 `settings.json`（区分从未配置与主动全部取消勾选）；未安装有效在线搜索插件或插件全部停用/无效时显示对应状态面板并引导前往“插件管理”。
- **下载目录与音乐下载**：设置页“下载”卡片显示实际生效的下载目录（默认系统下载目录下 `TuneUnseal`，无法获取时回落 `<data_dir>/downloads`），支持“选择目录…”（立即保存 `settings.json`）与“恢复默认”；`download_dir` 为空表示默认，非空必须是绝对路径。在线搜索可播放行提供“下载”按钮，勾选后“下载勾选”批量下载（后台最多 3 并发），文件名按 `<歌名> - <歌手>.<扩展名>` 清洗并自动编号不覆盖，先写入 `.tuneunseal-<随机>.part` 校验完整后原子发布；下载目录与缓存目录互不干扰，清空缓存不删除已下载文件。
- **通用插件宿主 v2**：`.tupkg` 插件包（ZIP 根目录文件，含 `plugin.json` v2 清单与 WASM 入口）运行在 wasmtime 的 `wasm32-wasip1` 沙箱中（WASI 无预打开目录、无环境变量/参数、无网络套接字）；插件不能提供 HTML/JavaScript/WebView，界面由宿主按固定槽位 `sidebar` / `toolbar` / `settings.section` / `tools.page` 与 `ui.config` JSON Schema 子集（`string`/`number`/`boolean`/`enum`/`path`/`secret`）渲染；安装向导逐项确认网络主机与文件读写权限（允许 / 每次询问 / 拒绝；文件可授权具体目录），插件管理页可随时修改/撤销并立即生效；网络请求经宿主 `http_request` 逐跳校验主机白名单并阻断私有/回环地址；文件读写经宿主 `file_request` 按授权目录规范化校验并阻止 `..` 穿越与符号链接逃逸；secret 由宿主加密密钥库保存（AES-256-GCM），界面只写不读；所有权限与调用写入审计日志。插件可声明 `cli.commands`，宿主动态注册/分发 CLI 子命令（与内置命令冲突拒绝，公开 `--help` 隐藏内部命令，非交互场景未授权时提示前往「设置 → 插件管理」）。完整规范见 [`docs/plugin-spec.md`](docs/plugin-spec.md)。
- **均衡器与 DSP**：10 段图形均衡器（31 Hz–16 kHz，±12 dB，0.5 dB 步进；7 个预设）与响度均衡（-12 dBFS 阈值、4:1 压缩、-1 dBFS 限幅）；播放中实时生效并持久化。
- **实时频谱**：DSP 之后取样、2048 点 Hann 窗 FFT、32 个对数频段（30 Hz–16 kHz），右侧抽屉“频谱”标签以竖条实时渲染。
- **歌词**：右侧“歌词”抽屉支持点击歌词行跳转到对应时间、当前行变化时自动滚动保持可见，以及按曲目保存的时间偏移（±0.5 秒步进，范围 -10.0s 至 +10.0s）；抽屉顶部可进入整窗沉浸歌词页。
- **迷你播放器与沉浸歌词页**：播放栏“迷你播放器”按钮进入窗口内 480×220 紧凑模式，保留自建标题栏与窗口控制、封面、标题/歌手、可拖动进度与时间、播放模式、上一曲/播放暂停/下一曲、收藏、音量/静音与退出迷你按钮，播放控制快捷键继续生效；歌词抽屉“沉浸歌词”按钮进入整窗大字号歌词页，当前行高亮放大、相邻行弱化并自动居中，支持点击歌词行跳转、偏移调节与精简播放控制；两种模式互斥，Esc 可退出，退出时恢复进入前的窗口位置与尺寸（位置 x/y 恢复仅 Windows 实现，macOS/Linux 只恢复尺寸）/ 最大化状态 / 视图与抽屉状态，且不持久化到 `settings.json`。
- **系统托盘与媒体键**（Windows 原生实现）：托盘菜单（显示主窗口/播放暂停/上一曲/下一曲/退出）；关闭主窗口默认隐藏到托盘并继续播放；全局媒体键（播放暂停/上一曲/下一曲/停止）在窗口失焦时生效。
- **自动更新（安全加固）**：`tuneunseal.update.v2` 清单要求 HTTPS 地址、Ed25519 离线签名（客户端内置公钥验签）与 `size`/`key_id` 字段；无内置更新地址、默认关闭自动检查，拒绝降级，下载与安装前双重校验大小与 SHA-256，并校验安装包签名（Windows Authenticode、macOS Developer ID/公证），安装前必须经用户显式确认并展示来源与签名状态。证书未就绪的过渡版本关闭自动安装（安装入口提示过渡策略并引导打开下载目录手动校验）。
- **插件管理界面**：左侧栏“插件管理”页面支持安装 `.tupkg` 插件包、启用/停用、卸载（二次确认）、权限管理、按清单渲染的配置表单、插件页面操作按钮与最近审计记录；安装前先打开安装向导展示能力、声明网络主机与文件读写权限并由用户逐项授权。启用/停用状态持久化到 `settings.json` 的 `disabled_plugins`；同 ID 插件默认拒绝覆盖，需显式确认后才原子替换；跨插件 CLI 命令重名在安装时拒绝。每次插件调用使用独立实例，并带超时、内存、请求/响应与日志上限。规范与 ABI 见 [`docs/plugin-spec.md`](docs/plugin-spec.md)。
- **界面**：深色主题（默认，红色强调 `#FF3B5C`）与浅色主题（绿色强调 `#087A4E`），统一设计令牌（表面层级、边框、文本层级、圆角/间距/字号刻度，对比度由单元测试约束），切换即时生效并持久化；可折叠侧边栏（236px 展开 / 64px 图标轨，顶部按钮切换，仅运行时保存）；内容区使用强调色氛围渐变背景；底部播放栏为横跨窗口底部的全宽常驻条（80px，与侧边栏/内容区一体化，右侧抽屉 320px 与内容区并排不遮挡），包含 52px 封面/标题/歌手层级、远程音源小标签与收藏按钮、居中对称的播放模式/上一曲/强调色圆形播放暂停/下一曲、3px 细轨道进度条与 10px 滑块、倍速胶囊、时钟图标睡眠定时入口、音效/静音/音量滑块/歌词/频谱/队列与迷你播放器入口；曲目行支持下一首播放与编辑信息；空状态、加载状态与可关闭的错误提示条。
- **自建标题栏**：去掉系统默认标题栏，顶部栏兼作自建标题栏；品牌区与空白区可拖动、双击最大化/还原；Windows/Linux 右上角提供自绘最小化、最大化/还原、关闭按钮（随主题切换悬停配色），macOS 保留原生红黄绿交通灯并在左侧预留空间；关闭行为继续兼容 Windows `close_to_tray` 隐藏到托盘；应用统一使用 `QuitMode::LastWindowClosed`，macOS/Linux 关闭主窗口即退出应用。

## 界面与设计文档

- 设计规范与线框说明见 [`docs/design/ui-design.md`](docs/design/ui-design.md)；法律、隐私与合规说明见下文[法律、隐私与合规](#法律隐私与合规)。
- 本次界面重构（令牌、外壳布局、组件与各页面改动、合成占位截图与验证）见 [`docs/ui-redesign.md`](docs/ui-redesign.md)。
- 更新清单示例见 [`docs/examples/update-manifest.example.json`](docs/examples/update-manifest.example.json)。
- 插件包格式、`plugin.json` v2 清单、WASM 宿主 ABI、配置/权限/文件/网络/CLI 宿主契约与 `online-search` JSON 契约见 [`docs/plugin-spec.md`](docs/plugin-spec.md)。
- 无害示例插件源码见 [`docs/examples/plugins/hello-plugin/`](docs/examples/plugins/hello-plugin/)（仅演示声明式界面、配置表单与 `hello` CLI，不访问网络、不读写文件，不含任何敏感能力）。

主窗口初始 1280×820，完整布局最小 1100×700（最小尺寸按当前形态生效：迷你播放器为 420×200，完整布局与沉浸歌词页仍为 1100×700）。布局：

```text
┌──────────────────────────────────────────────────────────────────────┐
│ 顶部栏 56px（自建标题栏）：☰ 折叠 · TuneUnseal · 后退/前进 · 全局搜索 · 主题 · 设置 · 窗口控制（Windows/Linux） │
├──────────────┬───────────────────────────────────┬───────────────────┤
│ 左侧栏 236px │ 主内容区（氛围背景）              │ 右侧抽屉 320px    │
│ 发现音乐     │ 发现 / 本地音乐 / 最近播放 / 我喜欢│ 队列 / 歌词 / 频谱│
│ 在线搜索     │ 搜索 / 歌单 / 专辑 / 歌手         │                   │
│ ──────────── │ 在线搜索 / 均衡与音效 / 插件管理   │                   │
│ 本地音乐     │ / 设置                            │                   │
│ 最近播放     │                                   │                   │
│ 我喜欢       │                                   │                   │
│ ──────────── │                                   │                   │
│ 我的歌单 ⤓ + │                                   │                   │
│ 工具（插件） │                                   │                   │
│ 均衡与音效   │                                   │                   │
│ 设置         │                                   │                   │
├──────────────┴───────────────────────────────────┴───────────────────┤
│ 底部播放栏 80px（全宽）：封面/标题/歌手/收藏 | ⟳⏮▶⏭ + 进度 | 倍速🕒🎚🔊 音量 词谱队 迷你 │
└──────────────────────────────────────────────────────────────────────┘
```

- 顶部栏兼作自建标题栏：品牌区（应用图标与 `TuneUnseal`）以及搜索框与主题按钮之间的空白为拖动区；双击拖动区最大化/还原（macOS 遵循系统“双击标题栏”偏好）。Windows/Linux 在设置按钮右侧显示自绘最小化、最大化/还原、关闭按钮；Windows 保留原生贴靠与原生拖动命中测试，Linux 请求客户端装饰并支持标题栏右键窗口菜单与窗口边缘缩放。macOS 保留原生红黄绿交通灯（顶部栏左侧预留空间），不显示右上角自绘按钮。Linux 回退系统装饰时由系统提供窗口边框与控制按钮。顶栏最左侧为侧边栏折叠按钮（`sidebar` 图标），在 236px 展开与 64px 图标轨间切换。
- **底部播放栏**：横跨窗口底部、与侧边栏/内容区一体化的全宽常驻条（高 80px、`player_card` 底 + 顶部 1px `border_subtle`、水平内边距 24px），右侧抽屉 320px 与内容区并排显示、不遮挡播放栏。列宽由 `state::player_bar_metrics` 计算：`bar_inner = 窗口宽度 − 48`，1280 宽时左右列 390px、中列 420px；`bar_inner < 940px`（窗口约小于 988px，如 1100×700）切换紧凑尺寸（左右列 255px、中列 ≥ 200px、播放按钮 42px、图标点击区 26px、音量 48px、倍速 38px、时间列 32px），保证不溢出、不重叠、不截断。左侧为 52px 封面、14px 标题、12px 歌手与收藏按钮（本地曲目），远程音源以 `accent_soft` 小标签显示；中间为水平居中对称的播放模式、上一曲、圆形强调色播放/暂停（44px / 紧凑 42px，无曲目时 `elevated` 灰态）、下一曲，下方为当前时间/总时长与 3px 细轨道进度条（强调色填充 + 10px 滑块 `knob`，点击/拖动跳转，无曲目隐藏滑块）；右侧为倍速胶囊（`1.0x`，非 1.0x 高亮，点击打开倍速弹层）、时钟图标睡眠定时按钮（激活时高亮，点击打开睡眠定时弹层）、音效、静音、音量滑块（60px / 紧凑 48px）、歌词/频谱/队列抽屉切换与迷你播放器入口。无曲目时左侧以同边界占位封面显示“未在播放 / 选择一首歌曲开始播放”。
- **迷你播放器**：点击播放栏右侧“迷你播放器”图标进入 480×220 紧凑模式，窗口内容替换为精简标题栏（拖动区、双击最大化/还原、最小化、最大化/还原、关闭与“退出迷你”）+ 封面/标题/歌手/收藏 + 可拖动进度与时间 + 播放模式/上一曲/播放暂停/下一曲 + 静音与音量滑块；隐藏左侧栏、主内容区、右侧抽屉与原播放栏，无曲目时显示“未在播放 / 选择一首歌曲开始播放”。Windows 关闭按钮沿用 `close_to_tray`（隐藏到托盘并继续播放）；macOS 紧凑标题栏保留交通灯左侧空间且不渲染自绘按钮；Linux 按现有窗口能力策略。进入前记录窗口位置/尺寸与最大化状态，退出时恢复原位置/尺寸、最大化状态与完整布局（位置 x/y 恢复仅 Windows 实现，macOS/Linux 只恢复尺寸与最大化）；模式不写入 `settings.json`，重启后回到完整布局。
- **沉浸歌词页**：在歌词抽屉顶部点击“沉浸歌词”进入整窗歌词视图。当前行以强调色、SEMIBOLD 与 34px 高亮放大并显示 `accent_soft` 底，相邻行 22px 正文色、其余行 20px 次要色；当前行变化时自动滚动居中（暂停态进入、点击歌词行或调整偏移后立即居中），点击任意歌词行跳转（按 `时间戳 + 当前曲目偏移` 换算并钳制不低于 0）。顶部保留曲目摘要、偏移值展示与“提前 0.5s / 延后 0.5s / 重置”（继续写入 `lyric_offsets.json`）；底部为“退出”、上一曲/播放暂停/下一曲与可拖动进度/时间；无歌词或无时间标签显示“暂无歌词”；切歌即时刷新。Esc 或“退出”返回进入前的视图与抽屉状态。
- 两种形态互斥：进入其一自动退出另一并恢复窗口尺寸；迷你模式下 Space / ←→ / ↑↓ 等既有播放快捷键继续生效，Esc 在无弹层且无文本输入聚焦时退出迷你或沉浸歌词；Ctrl+F / Ctrl+L 仅完整布局生效。弹层与状态条在迷你/沉浸形态下仍可正常显示（迷你形态状态条为底部紧凑单行样式，420×200 最小尺寸下自动压缩内容间距，不遮挡底部控制行）。

## 技术架构

Cargo workspace 三个 crate：

| Crate | 职责 |
| --- | --- |
| `crates/tuneunseal-core` | 领域模型（`model.rs`）、播放队列纯逻辑（`queue.rs`）、曲库扫描与单文件导入（`library.rs`：显式跳过/拒绝不支持的加密容器，绝不写盘缓存）、歌单/收藏/历史/搜索（`playlist.rs`）、M3U/M3U8 导入导出（`m3u.rs`）、普通音频标签写回（`tags.rs`）、LRC 歌词与偏移（`lyrics.rs`）、插件驱动的在线搜索与下载（`online.rs` 与 `online/tests.rs`：发现已启用插件音源、并行调用插件 `search`/`resolve`、筛选与直链探测、将可播音频缓存到 `remote/<source_id>/<hash>.<ext>` 并交给播放引擎）、下载落盘（`download.rs`：下载目录解析、文件名清洗与 Windows 保留名处理、唯一路径分配、`.part` 临时文件与原子发布、封面嵌入）、自动更新（`update.rs`）、插件宿主 v2（`plugins/`：`manifest.rs` v2 清单/槽位/配置 schema/CLI 声明校验、`package.rs` `.tupkg` 校验/原子安装/扫描/卸载与安装前清单预览、`runtime.rs` wasmtime 沙箱与 ABI、`http.rs` 受控 `http_request`（主机白名单、逐跳重定向、私有/回环地址阻断、授权与审计）、`files.rs` 受控 `file_request`（目录范围、规范化、符号链接与穿越防护、审计）、`config.rs` 非 secret 配置与 AES-256-GCM secret 密钥库、`permissions.rs` 授权存储与默认/最严格匹配、`audit.rs` 审计日志与轮转、`cli.rs` 插件 CLI 冲突检查/解析/调用参数与输出、`online_search.rs` `online-search` 契约校验）、JSON 持久化与损坏恢复（`store.rs`，含清理旧版本遗留缓存目录）。不依赖 GPUI/Rodio，可在无界面环境测试。 |
| `crates/tuneunseal-player` | Rodio 0.23 播放引擎（`engine.rs`：生产 `RodioOutput` 与可测试 `EngineCore`/`AudioOutput` 抽象、倍速、睡眠定时、队列编辑、会话恢复）、解码器构造（`decode.rs`）、DSP（`dsp.rs`：10 段峰值 EQ、响度均衡、限幅、`DspSource`）、频谱（`spectrum.rs`：环形缓冲、Hann 窗、rustfft、32 频段映射）。 |
| `crates/tuneunseal-app` | GPUI 0.3 界面（`app.rs` 根视图与控制器、`views/` 各页面、`widgets/text_input.rs` 支持输入法/选择的输入框、`widgets/text_area.rs` 多行歌词输入、`theme.rs` 设计令牌、`assets.rs` 内嵌图标）、CLI（`cli.rs`）、Windows 托盘/媒体键/窗口显隐（`platform/`）。 |

数据流：界面操作 → `TuneUnsealApp` 更新状态/发命令 → `tuneunseal_player::Engine` 工作线程播放 → 每 33 ms 轮询引擎快照与频谱并刷新界面；扫描/插件调用/更新等阻塞任务在后台线程执行，通过 channel 把结果送回界面线程。

### 数据与缓存

路径由 `directories` crate 按平台解析（设置页显示实际路径）：

- 数据目录：`settings.json`、`library.json`、`playlists.json`、`favorites.json`、`history.json`、`session.json`（上次播放队列、当前下标与进度）、`lyric_offsets.json`（按曲目 ID 的歌词时间偏移）、`plugins/<plugin_id>/`（已安装插件包，含规范化 `plugin.json` 与入口 WASM）、`plugin-config/<plugin_id>.json`（非 secret 配置）与 `plugin-config/<plugin_id>.secrets`（secret 加密密钥库，AES-256-GCM）、`plugin-permissions.json`（网络主机与目录授权）、`plugin-audit.log`（权限与调用审计，JSON Lines，按大小轮转）。所有 JSON 采用临时文件 + 重命名原子写入；读取失败或内容损坏时把原文件重命名为 `<name>.corrupt`（必要时追加序号）并回退默认值。`settings.json` 的 `disabled_plugins` 记录被停用的插件 ID（缺省为空数组，兼容旧配置）。
- 缓存目录：`remote/`（在线搜索插件播放音频缓存：`remote/<source_id>/<hash>.<ext>`，命中不重复下载）、`covers/`（本地曲库封面缓存）与 `updates/`（更新包与 `.part` 临时文件）；设置页“清空缓存”清理 `remote/`、`updates/` 与旧版本遗留的 `decrypted/`，保留封面、下载目录文件与全部用户数据。下载目录：默认系统下载目录下 `TuneUnseal`（无法获取时回落 `<data_dir>/downloads`），`settings.json` 的 `download_dir` 为空表示默认，非空必须是绝对路径；设置页“下载”卡片显示实际生效路径并提供“选择目录…”与“恢复默认”；“清空本地数据”保留 `<data_dir>/downloads` 中的已下载歌曲。
- 设置页“本地数据”区域显示实际数据目录与缓存目录，并提供“打开数据目录”与“清空本地数据并重置”（二次确认后清除设置、曲库索引、歌单、收藏、历史、会话、插件配置/授权、缓存等全部应用数据并回到首次启动状态；不会删除磁盘上的音乐文件，并保留数据目录下 `downloads` 文件夹中的已下载歌曲）。详见 [`PRIVACY.md`](PRIVACY.md)。
- 环境变量 `TUNEUNSEAL_DATA_DIR`（非空）可覆盖数据目录，缓存目录随之改为 `<TUNEUNSEAL_DATA_DIR>/cache`；便于测试隔离或便携使用，设置页显示实际使用的路径。

## 构建与运行

### 前置条件

- **Rust stable**：请使用较新的 stable 工具链并执行 `rustup update stable`（本工程在本机 Rust 1.100.1 与 GitHub Actions runner Rust 1.101.0 上验证；`gpui-macros 0.3.0` 需要较新的标准库特性，1.97.1 会编译失败）。
- **Windows**：Visual Studio 2022（MSVC 链接器与 Windows SDK，用于链接及编译 `ring` 等依赖）；本机不需要额外安装 OpenSSL（HTTP 使用 rustls + ring）。
- **Linux / macOS**：除 Rust 外需要平台 C 工具链与 GPUI 的系统依赖（Linux：X11/Wayland、Vulkan/Mesa 或 EGL、xkbcommon、fontconfig 等开发包；macOS：Xcode Command Line Tools）。CI 已在 `ubuntu-22.04` 与 `macos-15-intel` runner 上用真实 release 二进制完成构建与包校验，但本机未做桌面交互实测；如遇 Linux 平台依赖问题，请参考 GPUI 官方构建说明。

### 命令

```powershell
# 首次编译（依赖较多，Windows 首次编译可能耗时较长）
cargo build -p tuneunseal-app

# 启动桌面应用（不带参数）
cargo run -p tuneunseal-app --bin tuneunseal

# 直接运行构建产物
./target/debug/tuneunseal.exe

# 运行全部测试（core / player / app，含 DSP、频谱、引擎、插件宿主/更新、CLI 集成）
cargo test --workspace

# 命令行
./target/debug/tuneunseal.exe --help
./target/debug/tuneunseal.exe --version
# 已安装插件声明的 CLI 子命令会动态注册到 `tuneunseal <command>`
```

CLI 退出码：`0` 成功；`1` 运行错误；`2` 参数错误（含未知命令/参数）。

Windows **release** 产物 `target\release\tuneunseal.exe` 使用 Windows GUI 子系统（PE `Subsystem=2`）：从开始菜单/桌面快捷方式、资源管理器双击或 `Start-Process tuneunseal.exe`（无参数）启动时只显示应用主窗口，不创建也不闪现控制台/终端窗口；关闭隐藏到托盘及从托盘恢复同样不弹终端。带 CLI 参数（`--help`、`--version`、插件 CLI 子命令、错误参数）时进程会附加到调用方终端或沿用已重定向的标准句柄，cmd 中可直接使用、管道、`2>&1` 与文件重定向捕获输出和退出码（`0`/`1`/`2`）；Windows PowerShell / Windows Terminal 中可稳定通过管道捕获（如 `& .\tuneunseal.exe --version 2>&1 | Out-String`）或 `Start-Process -Wait -NoNewWindow` 读取输出与退出码。注意 Windows PowerShell 5.1 直接调用 GUI 子系统程序时不会等待其退出，因此脚本中需要同步等待或读取 `$LASTEXITCODE` 时请使用上述管道或 `Start-Process -Wait`。debug 构建、`cargo run` 与 `cargo test` 保持控制台子系统，行为不变；macOS/Linux 启动方式不变。

## 安装包构建与分发

仓库提供 Windows / Linux / macOS 三平台安装包生成脚本与 GitHub Actions 工作流，完整说明见 [`docs/packaging.md`](docs/packaging.md)，发布前检查清单见 [`docs/release-checklist.md`](docs/release-checklist.md)。三平台安装包均随包附带根目录 `LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md`、`PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md` 以及 CycloneDX SBOM（`tuneunseal-sbom-<version>.cdx.json`），并在 CI 通过必需合规文件检查、`verify-*` 随包内容断言、`python tools/generate_third_party_notices.py --check`、`cargo-deny` 许可证策略与合规扫描。

- **版本来源**：所有打包版本号取自根 `Cargo.toml` 的 `[workspace.package].version`（当前 `0.7.0`，支持 `x.y.z` 与 semver 预发布 `x.y.z-<prerelease>`）；脚本启动时校验 `crates/tuneunseal-core/src/model.rs`（`APP_VERSION`/`APP_USER_AGENT`）、`crates/tuneunseal-app/src/cli.rs`（`HELP_TEXT`）、`crates/tuneunseal-app/tests/cli_tests.rs`、`Cargo.lock` 中 workspace 包版本（打包用 `--locked`，修改版本后需运行 `cargo update --workspace --offline` 同步）与 release 二进制 `tuneunseal --version`，不一致时输出中文错误并以非 0 退出。发布新版本时需同时修改这些位置。
- **共享资源**：`packaging/assets/` 中图标由现有 `crates/tuneunseal-app/assets/tray.ico` 的最大 32×32 帧转换生成（多尺寸 `.ico`、`.icns`、hicolor PNG 16–256），可用 `packaging/assets/generate-icons.py` 复现（说明见 `packaging/assets/README.md`），保持 `TuneUnseal` 名称与现有品牌视觉；另有 `packaging/linux/tuneunseal.desktop`、`packaging/macos/Info.plist` 模板与 `packaging/windows/tuneunseal.iss`。
- **产物目录与命名**（`dist/` 已忽略，不提交二进制）：
  - Windows：`TuneUnseal-<version>-Setup.exe`
  - Linux：`TuneUnseal-<version>-linux-x86_64.deb`、`TuneUnseal-<version>-linux-x86_64.tar.gz`
  - macOS：`TuneUnseal-<version>-macos-universal.dmg`（默认 universal；不可行时用 `--mode dual` 产出 `TuneUnseal-<version>-macos-arm64.dmg` 与 `TuneUnseal-<version>-macos-x64.dmg`）
  - 每个平台同时生成 `dist/SHA256SUMS-windows.txt`、`dist/SHA256SUMS-linux.txt` 或 `dist/SHA256SUMS-macos.txt`。

### Windows 安装包（Inno Setup）

需要 Rust stable（MSVC 工具链）与 Inno Setup 5 或 6；脚本按 `-IsccPath` → `ISCC` 环境变量 → `PATH` → 常用安装目录（优先 Inno Setup 6，再回退 Inno Setup 5）自动探测 `ISCC.exe`，也支持显式指定。Inno Setup 6.7.4 已在本机完成稳定版与预发布版实机构建与安装校验（详见 `docs/packaging.md`）。安装包最低支持 **Windows 10**（`MinVersion=10.0`），仅支持 64 位 x64 Windows；为兼容 Inno Setup 5 保留 `ArchitecturesAllowed=x64`，Inno Setup 6.3+ 编译时可能提示该标识已弃用（映射为 `x64os`，不等同于 `x64compatible`，不支持 Arm64 Windows 上的 x64 模拟），详见 `docs/packaging.md`。`-BinaryPath` 可指定要校验并实际打入安装包的 release 二进制。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\build-windows.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\verify-windows.ps1 -Install -SmokeGui
```

安装包按用户安装到 `%LOCALAPPDATA%\Programs\TuneUnseal`（无需管理员/UAC），创建开始菜单快捷方式、可选桌面快捷方式、卸载程序与“应用和功能”条目；`build-windows.ps1` 在打包前校验 release 二进制的 PE 子系统为 `2`（Windows GUI），`verify-windows.ps1` 也会校验 `target\release\tuneunseal.exe`（存在时）与安装后的 `tuneunseal.exe` 均为 `Subsystem=2`，防回归为控制台子系统；版本校验通过管道捕获 `--version 2>&1` 输出，兼容 GUI 子系统进程。`verify-windows.ps1` 会校验安装包 `ProductVersion`/`FileVersion`：稳定版等于 workspace 版本，预发布版为数值核心版本（如 `0.2.0`）。卸载清理安装目录、快捷方式与卸载注册项，不删除 `%LOCALAPPDATA%\TuneUnseal\TuneUnseal\data`（设置/曲库）、`%LOCALAPPDATA%\TuneUnseal\TuneUnseal\cache`（封面/更新缓存）。手工静默验证：

```powershell
Start-Process .\dist\TuneUnseal-0.7.0-Setup.exe -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/TASKS=desktopicon' -Wait
& "$env:LOCALAPPDATA\Programs\TuneUnseal\tuneunseal.exe" --version   # tuneunseal 0.7.0
& "$env:LOCALAPPDATA\Programs\TuneUnseal\unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
```

构建脚本支持可选的 Windows Authenticode 签名：设置 `TUNEUNSEAL_SIGN_CERT_PFX` 与 `TUNEUNSEAL_SIGN_CERT_PASSWORD`（可选 `TUNEUNSEAL_SIGN_TIMESTAMP_URL`）后调用 `signtool` 签名并校验安装包；未提供证书时脚本输出明确阻塞信息 `SIGNING_STATUS: blocked`，安装包未签名，可能触发 SmartScreen“未知发布者”提示，此时过渡版本关闭自动安装更新。`verify-windows.ps1 -RequireSigned`（或 `TUNEUNSEAL_REQUIRE_SIGNING=1`）会在要求签名时拒绝未签名安装包。

### Linux 安装包（`.deb` / `.tar.gz`，x86_64）

在 Ubuntu 22.04+ 安装 Rust stable 与 GPUI/打包依赖（完整 apt 列表见 `docs/packaging.md`），然后：

```bash
./packaging/build-linux.sh
./packaging/verify-linux.sh                   # 结构、dpkg-deb、ldd、desktop-file-validate 与解包运行
sudo ./packaging/verify-linux.sh --install    # 额外实际安装 .deb、执行 tuneunseal --version 后移除
sudo apt-get install -y ./dist/TuneUnseal-0.7.0-linux-x86_64.deb
```

`.deb` 安装 `/usr/bin/tuneunseal`、`/usr/share/applications/tuneunseal.desktop`、hicolor 主题图标（16–256）与文档（`README.md`、`LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md`、`PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md`、`tuneunseal-sbom-<version>.cdx.json`、`copyright`）；`.tar.gz` 顶层为 `TuneUnseal-<version>/`，包含可执行 `tuneunseal`、README、上述全部合规文件与 SBOM、`.desktop` 与图标。`.desktop` 设置 `Exec=tuneunseal %U`、`Icon=tuneunseal`、`Categories=AudioVideo;Audio;Player;`、`StartupWMClass=tuneunseal`；应用在 `WindowOptions` 中设置 `app_id = "tuneunseal"`，对应 X11 `WM_CLASS` 与 Wayland app_id。`.deb` 的 `Version` 字段使用 Debian 形式版本：稳定版与 workspace 版本一致；预发布版将 `-<prerelease>` 映射为 `~<prerelease>`（如 `0.2.0-beta.1` → `0.2.0~beta.1`），保证 `dpkg` 排序正确，文件名与 `tuneunseal --version` 仍为完整版本。`.deb` 的 `Depends` 仅来自直接链接库，GPUI 运行时通过 dlopen 使用的 Wayland/Vulkan/fontconfig/freetype 等运行库未列入 `Depends`（桌面发行版通常已预装，精简环境可手动安装 `libwayland-client0`、`libvulkan1`、`libfontconfig1`、`libfreetype6` 等，详见 `docs/packaging.md`）。CI 在 `ubuntu-22.04` 上执行安装与 CLI 校验，不做完整桌面 GUI 交互测试。

### macOS 安装包（`.app` / `.dmg`）

需要 macOS、Xcode Command Line Tools 与 Rust 目标 `aarch64-apple-darwin`、`x86_64-apple-darwin`：

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
./packaging/build-macos.sh          # 默认 lipo 合并为 universal；必要时加 --mode dual
./packaging/verify-macos.sh
```

`.app` 包含 `Contents/MacOS/tuneunseal`、`Info.plist`（`com.janeluo.tuneunseal`、版本/图标/分类等字段；`CFBundleShortVersionString` 与 `CFBundleVersion` 均写入去掉预发布后缀的数值核心版本如 `0.2.0`，满足 Apple 要求的三段点分整数格式；完整预发布版本保留在 dmg 文件名与 `tuneunseal --version` 中）、`Resources/AppIcon.icns`、`Resources/README.md` 以及随包合规文件（`LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md`、`PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md`）与 SBOM，最低系统版本 **macOS 11.0**（`MACOSX_DEPLOYMENT_TARGET=11.0`）。dmg 内含 `TuneUnseal.app` 与 `/Applications` 符号链接。构建脚本支持可选 Developer ID 签名与 Apple 公证：提供 `TUNEUNSEAL_MACOS_SIGN_IDENTITY` 与 `TUNEUNSEAL_MACOS_NOTARY_PROFILE` 后使用 hardened runtime 签名并经 `notarytool` 提交/stapler 装订；未提供凭证时回退 ad-hoc 签名并输出明确阻塞信息 `SIGNING_STATUS: blocked`（**未做 Apple Developer ID 签名与公证**，过渡版本关闭自动安装更新）；首次打开被 Gatekeeper 拦截时，在 Finder 中右键应用选择“打开”，或打开“系统设置 → 隐私与安全性”点击“仍要打开”。`verify-macos.sh` 在 `TUNEUNSEAL_REQUIRE_SIGNING=1` 时要求 Developer ID 签名与公证。

### CI 工作流与 artifact

`.github/workflows/package.yml` 在 `workflow_dispatch` 与推送 `v*` tag 时运行，使用三平台原生 runner：`windows-latest`（Inno Setup 6）、`ubuntu-22.04`（`.deb`/`.tar.gz`）、`macos-15-intel`（Intel runner，交叉编译 arm64 + x86_64 并默认生成 universal dmg，手动触发时可选 `dual`；`macos-14` 已由 GitHub 于 2026-11-02 退役，arm64 runner 因容量不足排队超时取消）。顶层权限仅 `contents: read`；只有 `publish` job 单独声明 `contents: write` 并使用内置 `GITHUB_TOKEN`（不新增 PAT/secret）。流程固定为 **构建 → 签名（可选钩子）→ 校验 → SBOM → 合规扫描 → 人工审批 → 发布**：

- `preflight` 校验 tag 与 `Cargo.toml` / `APP_VERSION` / `Cargo.lock` workspace 包版本一致、必需合规文件存在且非空、`THIRD_PARTY_NOTICES.md` 与 `Cargo.lock` 同步、源码敏感扫描通过；`sbom` job 生成 CycloneDX SBOM 并作为 `TuneUnseal-sbom` artifact 上传。
- 三平台构建 job 各自构建、校验并上传安装包、合规文件、SBOM 副本与 `SHA256SUMS-*.txt`：`TuneUnseal-windows-x64`、`TuneUnseal-linux-x86_64`、`TuneUnseal-macos`。签名钩子未配置凭证时输出 `SIGNING_STATUS: blocked`，不伪造已签名状态。
- `compliance` job 汇总全部平台 artifact，执行 `node tools/scan-sensitive.mjs artifacts` 与 `python tools/check_compliance_artifacts.py`（校验必需合规文件、SBOM 结构、产物命名与 SHA-256）。
- **禁止 tag 推送自动发布**：推送 `v*` tag 只执行构建与校验（`release-preflight.sh` 对 `push` 事件始终输出 `publish=false`）。只有 `workflow_dispatch` 在匹配的 `v*` tag 上显式设置 `publish=true`，且 `publish` job 绑定受保护的 `release` environment（仓库 Settings → Environments 中为该 environment 配置必需人工审批人）并通过审批后，才会汇总资产、附加 SBOM 与合规文件并发布 GitHub Release。发布条件同时限定仓库为 `yyn0210/tuneunseal`，fork 不会发布。

`.github/workflows/lint.yml` 在 `push`、`pull_request` 与 `workflow_dispatch` 上运行静态检查：`actionlint -color -verbose` 检查全部工作流，`shellcheck -S warning packaging/*.sh` 检查打包脚本，`cargo-deny check licenses bans sources` 执行许可证/依赖策略，`python tools/generate_sbom.py` 校验 SBOM 生成，`python tools/check_compliance_artifacts.py --repo-only` 校验必需法律文件与合规文档，以及 `bash packaging/test-release-scripts.sh` 执行发布脚本回归套件（使用 `ubuntu-latest` 预装的 bash/coreutils 等工具，不访问 GitHub），权限仅 `contents: read`。

### 发布版本

正式发布仅面向 GitHub 仓库 `yyn0210/tuneunseal`，采用**显式手动触发 + 人工审批**，禁止推送 tag 自动发布；完整发布前检查见 [`docs/release-checklist.md`](docs/release-checklist.md)。

1. **升级版本并保证一致**：同步修改根 `Cargo.toml` 的 `[workspace.package].version`、`crates/tuneunseal-core/src/model.rs` 的 `APP_VERSION` 与 `APP_USER_AGENT`、`crates/tuneunseal-app/src/cli.rs` 的 `HELP_TEXT`、`crates/tuneunseal-app/tests/cli_tests.rs` 的版本断言，然后运行 `cargo update --workspace --offline` 同步 `Cargo.lock` 中三个 workspace 包的版本（打包使用 `--locked`，不同步会导致构建失败）；`packaging/check-version.sh` / `.ps1` 与构建出的 `tuneunseal --version` 会校验一致性。版本号支持 `x.y.z` 与 semver 预发布 `x.y.z-<prerelease>`（如 `0.2.0-beta.1`）。
2. **打 tag 并推送（仅构建校验）**：tag 必须严格等于 `v<workspace Cargo.toml 版本>`：

   ```bash
   git tag v0.7.0
   git push origin v0.7.0
   ```

   推送 tag 只触发三平台构建、校验、SBOM 与合规扫描，不会发布 Release。若 tag 与版本不一致（例如 tag 为 `v0.2.1` 而版本仍为 `0.2.0`），`preflight` 会失败并输出中文错误，不会产出名称与内容不符的资产。
3. **手动触发并人工审批发布**：在 GitHub Actions 选择 `Package` → `Run workflow`，选择匹配的 `v*` tag 分支并把 `publish` 设为 `true`；`preflight`、三平台构建、`sbom`、`compliance` 全部通过后，`publish` job 等待受保护 `release` environment 的人工审批（需在仓库 Settings → Environments 配置 required reviewers）。审批通过后 job 下载全部 artifact 到同一目录，生成统一 `SHA256SUMS.txt`，先通过 GraphQL `repository.release(tagName:)` 查找同 tag Release（REST `/releases/tags/{tag}` 对 draft 返回 404，因此不用于查找），不存在则创建 draft；draft 路径上传全部资产并逐个下载复核（安装包按本地 `SHA256SUMS.txt` 校验，远端 `SHA256SUMS.txt` 与本地逐字节比对），全部通过后才把 draft 转为已发布。任一构建失败、缺产物、合规扫描失败或校验和不匹配都不会创建或更新已发布 Release。
4. **Release 内容**：标题为 `TuneUnseal v<version>`（刷新 Release 时经 GitHub REST API 的 `name` 字段写入，API 无 `title` 字段），正文为中文 Markdown，包含自动生成的上一 tag 以来的提交/合并记录、三平台安装包清单与最低系统要求、安装/首次打开说明、`SHA256SUMS.txt` 校验命令、实际签名/公证状态（含阻塞项说明）以及 README / 本文档链接。资产包括 `TuneUnseal-<version>-Setup.exe`、`TuneUnseal-<version>-linux-x86_64.deb`、`TuneUnseal-<version>-linux-x86_64.tar.gz`、`TuneUnseal-<version>-macos-universal.dmg`（或 `dual` 模式的 arm64/x64 两个 dmg）、统一 `SHA256SUMS.txt`、`tuneunseal-sbom-<version>.cdx.json`、8 份合规文件（`LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md`、`PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md`，随安装包同时附带）。
5. **校验下载**：把全部资产下载到同一目录后执行：

   ```bash
   sha256sum -c SHA256SUMS.txt        # Linux
   shasum -a 256 -c SHA256SUMS.txt    # macOS
   ```

   Windows 可用 `Get-FileHash .\TuneUnseal-0.7.0-Setup.exe -Algorithm SHA256` 与 `SHA256SUMS.txt` 中对应摘要比对。
6. **预发布**：tag 为 semver 预发布（如 `v0.2.0-beta.1`）时 Release 自动标记为 `prerelease=true` 且 `make_latest=false`，不会占用正式最新版本；Windows 安装包 `ProductVersion`/`FileVersion` 版本资源（数值核心版本如 `0.2.0`）、macOS `CFBundleShortVersionString`/`CFBundleVersion` 与 Debian `Version` 字段按上文规则映射为数值/兼容形式，安装包文件名、显示版本与 `tuneunseal --version` 仍保留完整版本。
7. **幂等与失败重跑**：同一 tag 重跑/补传会经 GraphQL 找回已有 Release（含 draft，空标题也不会错位）并复用，不产生重复 Release，标题会被刷新为 `TuneUnseal v<version>`。**draft 重跑**会重新上传全部资产（草稿未公开，`--clobber` 失败最多导致草稿缺资产，重跑可恢复）并复核后发布。**已发布 Release 重跑绝不使用 `--clobber`**：先分页列出并拒绝非预期残留资产（如遗留旧 dmg、`staging-*`/`backup-*`），再下载比较现有资产，未变化的不重传；变化/缺失资产先以含 run id、attempt 和随机后缀的唯一 `staging-*` 名称上传并下载校验，再通过资产改名把旧资产标为 `backup-*`、把新资产切为正式名称，全部复核通过后才删除旧备份；上传、改名或最终复核失败会自动删除本次新资产并把旧资产改回原名（改名/删除响应丢失会查询远端确认，回滚按 `backup-<token>-*` 对账，清理失败会如实提示残留 `staging-*`），原有资产字节与名称保持不变。已发布 Release 重跑不传 `make_latest`，避免重跑旧 tag 把仓库 latest 指针移回旧版本。Actions 运行失败后可在该运行页面选择“Re-run all jobs”，或在匹配 tag 上手动触发 `workflow_dispatch` 并设置 `publish=true`。
8. **权限与安全**：顶层 `permissions: contents: read`，仅 `publish` job 为 `contents: write` 并绑定 `release` environment 人工审批，使用内置 `GITHUB_TOKEN`，不新增 secret，日志不打印 token；`publish` job 仅在 `workflow_dispatch`、`publish=true`、ref 为匹配 tag 且仓库为 `yyn0210/tuneunseal` 时运行，推送 tag 永远不会进入发布 job。
9. **签名状态与过渡策略**：Windows Authenticode 与 macOS Developer ID/公证凭证当前未配置，`build-*` 输出 `SIGNING_STATUS: blocked` 阻塞信息并保留未签名/ad-hoc 回退；此时过渡版本关闭自动安装更新（`AUTO_INSTALL_ENABLED = false`，安装前展示来源与校验状态并引导手动校验），Release 正文如实提示并引导用户核对 `SHA256SUMS.txt`，不宣称已签名或已公证。自动更新清单（`tuneunseal.update.v2`，Ed25519 签名）示例与签名工具见 `docs/examples/update-manifest.example.json` / `tools/sign-update-manifest.py`，清单部署与上传仍不在发布流水线范围内，应用无默认更新地址。

> 打包与发布流水线历史验证记录（PRODUCT-80；当时发布流程为推送 tag 自动发布，M2 已改为手动触发 + 人工审批、禁止 tag 自动发布）：本机（Windows，Rust 1.100.1）使用 Inno Setup 6.7.4 完成稳定版与预发布版完整 release 构建及 `verify-windows.ps1 -Install -SmokeGui`（静默安装、快捷方式、卸载注册项、GUI 冒烟、静默卸载与用户数据保留）；Linux 在 WSL Ubuntu 20.04 与 GitHub Actions `ubuntu-22.04` 上均用真实 release 二进制跑通 `--locked` 构建、`.deb`/`.tar.gz` 与 `--install` 实际安装/移除，`verify-linux.sh` 断言 `.desktop` 的 `StartupWMClass=tuneunseal`（WSLg 未完成窗口显示，`set_app_id`/`WM_CLASS` 运行时实测需真实 Linux 桌面复核）；macOS 在 `macos-15-intel` runner 上完成真实交叉编译、universal 合并、`lipo -archs`（`x86_64 arm64`）、ad-hoc 签名与 `hdiutil verify` 校验（未交互启动应用，未原生执行 arm64 slice，未签名/未公证）。GitHub Actions 已在 `yyn0210/tuneunseal` 完成真实发布 E2E：tag `v0.1.0`（运行 `51997455473`，<https://github.com/yyn0210/tuneunseal/releases/tag/v0.1.0>）与预发布版 `v0.2.0-beta.1`（运行 `51999908901`，<https://github.com/yyn0210/tuneunseal/releases/tag/v0.2.0-beta.1>，`prerelease=true`、`latest` 仍为 `v0.1.0`）自动发布，`SHA256SUMS.txt` 与中文 Release 说明经重新下载校验；同 tag 已发布 Release 重跑（运行 `52004863285`）复用同一 Release 并安全替换资产；已发布 Release 预期资产不符时按设计拒绝（运行 `52006644944`）且既有资产保持不变。`actionlint` v1.7.12、`shellcheck -S warning packaging/*.sh` 与 `bash packaging/test-release-scripts.sh`（181 项断言）均通过，GitHub `Lint` 工作流运行 `51997389058`/`51997455407`/`51999908911` 成功；更多细节见 `docs/packaging.md`。

## 支持的音频格式

### 普通音频（直接播放）

MP3、FLAC、WAV、OGG Vorbis、M4A/MP4（AAC）、AAC、AIFF、ALAC（m4a 容器）。解码由 Rodio 0.23 的 Symphonia 特性提供；实际能否播放取决于容器内编码是否被启用特性支持。

### 加密/专有容器格式（不在支持范围）

公开应用**不提供**任何加密音乐文件解密、导出或转码能力：不解析平台加密容器、不还原加密音频、不写解密副本，也不提供相关 CLI 命令或缓存。曲库扫描与导入遇到已知加密/专有容器扩展名（如 `.ncm`、`.qmc*`、`.mflac*`、`.mgg*`、`.kgm*`、`.vpr`、`.kwm`、`.mg3d` 等）时只做扩展名识别并明确跳过或拒绝，不读取、不写入、不修改源文件。用户应仅导入自己合法持有且未受访问控制的普通音频文件。

## 插件宿主 v2

插件是可选的本地扩展，仓库不预置任何插件。`.tupkg` 为 ZIP 容器（根目录含 `plugin.json` v2 清单与 WASM 入口），在 wasmtime 的 `wasm32-wasip1` 沙箱中运行：WASI 无预打开目录、无环境变量/参数、无网络套接字；插件只能通过宿主提供的 `http_request`、`file_request`、配置与日志接口访问外部资源。

- **声明式界面**：插件不提供 HTML/JavaScript/WebView，只能声明固定界面槽位 `sidebar` / `toolbar` / `settings.section` / `tools.page`，以及 `ui.page.actions` 操作按钮；`ui.config` 使用 JSON Schema 子集（`string` / `number` / `boolean` / `enum` / `path` / `secret`）由宿主渲染配置表单。
- **配置与 secret**：非 secret 配置保存在 `<data_dir>/plugin-config/<plugin_id>.json`；`secret` 字段由宿主 AES-256-GCM 加密密钥库保存，界面只写不读，插件运行时通过宿主接口读取。
- **安装向导与权限管理**：安装前展示能力、声明网络主机与文件读写权限并逐项选择“允许 / 每次询问 / 拒绝”（文件权限可授权具体目录）；插件管理页可随时修改/撤销授权并立即生效。默认网络为允许、清单声明的文件读写为每次询问、未声明的文件访问为拒绝。
- **网络与文件边界**：`http_request` 仅允许授权主机，逐跳校验重定向，并阻断私有/回环地址；`file_request` 按授权目录规范化路径，拒绝 `..`、NUL 与符号链接逃逸，原始内容上限 16 MiB。每次权限检查与调用写入 `plugin-audit.log`（JSON Lines，2 MiB 轮转）。
- **插件 CLI**：清单可声明 `cli.commands`，宿主动态注册并分发到 `tuneunseal <command>`；与内置命令或其他插件冲突在安装时拒绝；敏感/内部命令在公开 `--help` 中隐藏；非交互场景未授权时返回可读错误并提示前往「设置 → 插件管理」。
- **在线搜索能力**：插件可声明 `online-search` 能力，宿主在“在线搜索”页聚合并发调用其 `search`/`resolve` 获取元数据与直链，并负责将可播音频缓存到 `remote/`、交给播放引擎或按用户操作下载到下载目录（自动嵌入封面）；未安装有效在线搜索插件或插件全部停用/无效时显示对应状态面板并引导前往“插件管理”。

插件包格式、`plugin.json` v2 清单、WASM 宿主 ABI、配置/权限/文件/网络/CLI 宿主契约与 `online-search` 契约见 [`docs/plugin-spec.md`](docs/plugin-spec.md)；无害示例插件见 [`docs/examples/plugins/hello-plugin/`](docs/examples/plugins/hello-plugin/)。

## 在线搜索（插件驱动）

左侧栏提供独立“在线搜索”入口（图标 `online-search`）。顶部全局搜索仍只过滤本地曲库，不污染本地搜索状态；在线搜索使用独立关键词输入框、筛选框与结果状态。

- **音源发现**：不内置任何音源；音源来自 `<data_dir>/plugins/` 下清单有效、未被 `settings.json` 的 `disabled_plugins` 停用且声明 `online-search` 能力的插件。显示名为清单 `name`，`source_id` 为清单 `id`；顺序确定（同名规则下按 `id`/`name` 排序）。每源条数默认 20、范围 5–50（步进 5）。
- **页面布局与插件状态**：页面由标题区、搜索卡片（关键词输入框、主按钮“搜索”、折叠触发器“搜索设置”）、展开后的设置面板（音源勾选块、每源条数步进与摘要，展开状态仅保存在运行时并在离开页面时重置）、单张结果工具栏卡片（筛选框、“清除筛选”、“显示不可播放”开关；存在可见结果或已选歌曲时显示“已选 N 首”、“下载勾选”与下载目录末级名提示）、单行分段摘要/逐源错误详情，以及结果表或统一状态面板组成。页面区分“尚未安装在线搜索插件”（无任何有效 `online-search` 插件）与“在线搜索插件未启用”（已安装但全部停用/无效），均显示对应状态面板与“前往插件管理”主按钮，不渲染搜索与结果控件、不发起请求、不崩溃。主内容区可用宽度小于 720px 时切换紧凑布局（“搜索设置”收为图标按钮、结果表隐藏“音质”列并合并到歌曲副行），小于 560px 时允许摘要与工具栏换行。
- **持久化与兼容**：`settings.json` 的 `online_sources`（已选音源 id 数组）、`online_sources_set`（是否用户主动配置过）、`online_limit`（每源条数）均带 `#[serde(default)]`，旧配置可正常加载并采用默认值；`online_sources_set=false` 时默认全选当前可用音源，用户主动取消全部音源后保存为 `online_sources_set=true` + 空数组，重启后仍保持全不选。保存/加载时条数钳位到 5–50、ID 去空白并去重；未知 ID 保留但不显示，待匹配插件安装后可用；停用/卸载插件后其音源不参与选择与搜索，并刷新/失效在线搜索页面状态。写入仍使用原子临时文件，损坏配置继续按 `.corrupt` 备份恢复。示例见 [`docs/examples/online-search-settings.example.json`](docs/examples/online-search-settings.example.json)。
- **搜索校验与交互**：空关键词点击“搜索”或按 Enter 提示“请输入关键词”，并在关键词框未聚焦时聚焦它；未勾选任何音源提示“至少勾选一个音源”并自动展开“搜索设置”；均不发起请求。搜索进行中按钮显示“搜索中…”并忽略重复点击/Enter；每次搜索带递增 `search_id`，旧请求结果不会覆盖新搜索，同时清空勾选与行内下载状态。关键词框按 Enter 触发搜索（IME 组词期间只确认候选、不触发）；筛选框按 Enter 不发请求、不移动焦点。文本输入框聚焦时屏蔽全局播放/音量/抽屉/全局搜索快捷键，仅保留文本编辑、Esc 失焦与关键词框 Enter；焦点不在输入框且位于在线搜索页时 `Ctrl+F` 聚焦页面关键词框。
- **两阶段并发**：阶段 A 每个选中插件音源一个后台线程并发调用插件 `search`（经 `build_search_params` / `parse_search_response`），某音源返回即通过 `OnlineSearchEvent::SourceFinished` 追加到界面预览；插件显式返回 `playable=false` 或 `hidden_reason` 的行保持隐藏且不再探测。全部返回后进入阶段 B，对未被显式隐藏且缺少格式/大小的行以最多 12 路并行、轮转分片调用插件 `resolve`（经 `build_resolve_params` / `parse_resolve_response`），带共享总时间预算（默认 15 s）：所有 worker 共用一个绝对截止时刻，每次调用按剩余预算计算超时，预算耗尽立即停止后续探测；返回的有效 `stream_url` 与通过 128 KiB–100 MiB、非试听片段校验的 `size_bytes` 用于回填格式、大小与封面。
- **错误隔离、摘要与超时**：单源超时、插件错误信封、网络错误、响应格式不符、校验失败或执行 trap 只影响该音源，其他音源照常展示。搜索中摘要显示“正在搜索「关键词」… 已完成 done / total 个音源”，全部源返回后显示“已收到 N 条结果，正在逐首获取可用直链…”。完成后摘要分段显示可播放数、隐藏数、可点击展开/收起的“{E} 个音源失败”与筛选后数量；逐源错误以 `{来源名}：{可读错误}` 展示（不追加“错误：”等重复前缀），有可播结果时默认收起，无可播结果或全部失败时默认展开；全部失败不显示摘要行，错误列表固定展开在“全部源搜索失败”状态面板上方。全部隐藏且未开启显示、纯无结果同样不显示摘要行，由状态面板承载。默认超时：搜索 20 s、单行探测 6 s、探测总预算 15 s、直链解析 15 s。插件 `http_request` 受主机白名单、私有地址阻断与响应大小限制。
- **结果表、筛选与隐藏**：结果表为 7 列（紧凑布局隐藏“音质”列并合并为 6 列）：勾选（28px）、播放（36px，表头“播放”）、歌曲（弹性，36px 占位封面 + 标题/最多两个状态徽标 + “歌手 · 专辑”副行，紧凑副行追加格式与大小）、时长（52px）、音质（104px，格式与大小）、来源（76px，插件名称徽标）、下载（40px，表头“下载”）。缺失的时长/格式/大小显示 `—`，缺失歌手/专辑显示“未知歌手/未知专辑”，跨源同一首歌不去重、以来源徽标区分。下载失败时副行替换为两行可读错误详情，行高由 56px 增至 72px。默认仅显示完整可播曲目；无格式/大小（无可用直链）或 `trial_clip`（时长 ≥60 s 且体积低于阈值：mp3 等 5.5 KB/s、flac/wav/ape 20 KB/s）的条目默认隐藏，隐藏行不可勾选/下载/播放并显示原因徽标；摘要或“全部隐藏”状态面板显示“已隐藏 N 首（未找到直链 X / 仅试听 Y）”，打开“显示不可播放”可查看条目与原因。筛选框输入即过滤（不发请求）：按歌名/歌手/专辑大小写不敏感匹配，空格（含全角空格）分隔多关键词为 AND，支持 `歌名:` / `歌手:` / `专辑:`（及 `title:` / `artist:` / `album:`，中英文冒号均可）；“清除筛选”仅在筛选非空时可用，清空后恢复全量；筛选只影响显示，不改变结果与勾选状态（勾选按 `source_id:id` 唯一键保留，包括被筛选暂时隐藏的行）。
- **播放与缓存**：点击行内播放按钮或双击可播行（控件区域除外）发起播放（单曲队列）；同一时刻仅允许一首获取音频，获取期间该行按钮显示 `refresh` 与“获取音频中…”徽标，其他可播行播放入口禁用。对插件音源调用 `resolve` 获取直链并校验，失败或无有效地址时回退已有合法 `stream_url`，解析得到的格式/大小/封面传播到下载。音频由宿主写入 `<cache>/remote/<source_id>/<hash>.<ext>`（`hash` 只由音源 id 与曲目 id 计算，再次播放同一曲命中缓存不再发网络请求），下载前先按响应 `Content-Length` 预检 100 MiB 上限；音频过短（<32 KiB，可能是提示音）或下载失败时删除临时/目标文件并显示可读错误，应用不崩溃。`OnlineTrack.plugin_data` 为插件不透明 JSON（`#[serde(default)]` 兼容旧数据），沿搜索 → 队列 → 播放 → 下载 → 封面嵌入链路透传并回传 `resolve`。播放栏与队列保留标题、歌手、专辑与来源标签（插件名称）。不提供“播放全部”/自动连播结果列表；播放缓存与用户下载目录互不干扰，下载成功不删除 `remote/` 缓存。
- **下载目录设置**：设置页“下载”卡片位于“缓存”之前，显示实际生效的完整路径与状态提示（默认时为“使用默认下载目录”，自定义时为“自定义”）。“选择目录…”打开系统目录选择框（初始目录为当前生效目录），选择成功后立即保存 `settings.json` 并提示“下载目录已更新”，取消不修改；“恢复默认”清空 `download_dir` 并保存（已是默认时禁用）。保存失败提示可读错误并保持原设置。在线搜索页工具栏仅显示下载目录末级名（如“下载到：…\TuneUnseal”），完整路径写入无障碍标签并可在设置页查看。
- **单曲与批量下载**：结果表勾选列（28px）与“下载”操作列（40px）仅对可播放行开放；表头全选/取消全选只作用于当前筛选后可见的可播放行（选中/半选/未选三态），工具行在存在可见结果或已选歌曲时显示“已选 N 首”与“下载勾选”（未选可播歌曲时禁用）。单曲下载与批量下载均在后台线程执行，每次批量建立独立队列、最多 3 个并发；同一首歌已有进行中任务时再次触发被忽略。成功状态条显示“已下载：<文件名>”，失败在行内与状态条显示可读中文错误且不中断批量队列；旧搜索的完成事件只更新全局状态，不写入新搜索结果的行内状态。
- **临时文件与失败清理**：下载目录不存在时递归创建；先在同一目录写入 `.tuneunseal-<随机>.part`（不使用最终音频扩展名），完整校验（HTTP 2xx、`Content-Length` 一致、≤100 MiB、≥32 KiB、拒绝非音频 `Content-Type`）后再发布；非 2xx、网络错误、超限、短音频、无法确定扩展名、写入或发布失败都会删除临时文件及未完成目标文件，不残留 `.part` 或伪装完整的文件。硬链接或独占复制发布不覆盖已有文件，同名自动追加 ` (1)`、` (2)`；下载歌曲时尽力解析并内嵌专辑封面，失败仅给出 `cover_warning` 提示，不阻塞下载。
- **范围**：本期下载入口仅位于在线搜索页的可播放结果；不提供独立下载管理窗口、下载历史持久化、断点续传/取消队列、歌词下载、独立封面下载入口、音频转码与账号登录/云同步。插件行为与其访问的第三方接口由插件自身及用户配置决定，插件错误或上游接口变更会使对应音源失败、无直链或仅返回试听片段（这些条目会被隐藏而非冒充完整歌曲）。

## 播放控制增强（倍速、睡眠定时、会话恢复与队列操作）

- **倍速播放**：预设 `0.5x`、`0.75x`、`1.0x`、`1.25x`、`1.5x`、`1.75x`、`2.0x`，默认 `1.0x`；播放栏倍速按钮显示当前值并打开选择弹层。切换立即作用于当前输出、不重载曲目、不重置位置，并保持到后续曲目；保存到 `settings.json` 的 `playback_speed`，重启后恢复，非法或非预设值回退 `1.0`。实现使用 Rodio `Player::set_speed`，**变速同时会改变音高**（不做保持音高的时间拉伸）；界面位置与总时长仍按媒体时间显示。
- **睡眠定时器**：播放栏“定时”按钮打开弹层，可选 15 / 30 / 60 分钟后暂停播放、“播完当前曲目停止”或关闭定时；激活时按钮分别显示剩余时间（如 `定时 14:32`）或“播完停止”。倒计时按真实时间流逝（暂停或未播放时仍继续），到期若在播放则暂停并保留当前曲目与位置，然后清除定时；“播完当前曲目停止”在当前曲目自然结束后停止播放、不切到下一曲；手动切歌取消“播完当前曲目停止”但保留倒计时；清空队列取消全部定时。定时状态仅在本次运行有效，不写入设置。
- **会话恢复**：队列替换/编辑、切歌、暂停/恢复、跳转、停止以及退出前会写入数据目录的 `session.json`（队列项、当前下标、进度毫秒）；播放中约每 2 秒节流保存一次进度。启动时删除源文件已不存在的队列项并修正下标（原当前项仍在时保留进度并钳制到当前曲目时长，否则下标钳制到剩余范围且进度归 0），恢复后的播放状态保持暂停，按下播放后从保存进度继续加载播放；文件缺失时以空队列启动，损坏时改名 `session.json.corrupt` 并回退。
- **队列操作**：曲目行的“下一首播放”按钮把该曲目作为新队列项插入当前项之后（允许重复；空队列时成为唯一当前项但不自动播放）；队列抽屉每项提供移除按钮、头部提供“清空”按钮。移除当前曲目会停止播放并让其后继（无后继则前一项；队列为空则无当前项）成为暂停的当前项，清空后回到“未在播放”。队列结构修改会清空随机播放历史。

## 歌词交互与时间偏移

- 歌词抽屉点击任意歌词行会跳转到该行对应时间（按 `时间戳 + 当前曲目偏移` 换算并钳制不低于 0，暂停或播放中均生效）；播放推进使当前高亮行变化时，列表自动滚动使当前行处于可视区域内。
- 抽屉顶部显示当前曲目偏移（如 `偏移 +0.5s`、`偏移 -0.5s`、`偏移 0.0s`），提供“提前 0.5s”“延后 0.5s”“重置”按钮；正值表示歌词延后显示，负值表示提前，步进 0.5 秒、范围 -10.0s 至 +10.0s。
- 偏移按曲目 ID 保存到 `lyric_offsets.json`（0 值不保存），切换曲目时使用各自偏移；文件缺失视为空映射，非法条目忽略，顶层损坏时改名 `.corrupt` 并回退空映射。

## 迷你播放器与沉浸歌词页（窗口形态）

- **形态状态机**：应用在 `正常 / 迷你播放器 / 沉浸歌词页` 三种形态间切换（`state::ModeState`），当前形态仅保存在内存，不写入 `settings.json`；启动始终为正常完整布局。
- **最小窗口尺寸按形态生效**：完整布局与沉浸歌词页维持 1100×700（或按主显示器可见区域钳制后的更小值），迷你播放器最小 420×200；`main.rs` 不再把 `window_min_size` 固定为 1100×700，而是在窗口 bounds 观察器中按当前形态钳制，确保完整布局不会被缩小到 1100×700 以下，同时迷你窗口可以收缩到 480×220。
- **进入/退出迷你播放器**：播放栏右侧“迷你播放器”按钮进入；进入前记录当前窗口位置/尺寸与最大化状态，窗口切换为 480×220 并替换为精简布局（内容见“界面与设计文档”）。退出（“退出迷你”按钮或 Esc）恢复进入前的窗口尺寸、位置与最大化状态（窗口位置 x/y 恢复仅 Windows 实现并实测，macOS/Linux 只恢复尺寸与最大化）；若进入前处于最大化，退出后恢复最大化，取消最大化后仍回到进入前的正常尺寸。Windows 下迷你窗口拖动/最大化/还原/最小化/关闭沿用自建标题栏与 `close_to_tray`（关闭隐藏到托盘并继续播放），关闭后从托盘恢复仍停留在迷你形态；macOS 保留原生交通灯预留空间，Linux 按现有窗口能力策略。
- **迷你播放器可用操作**：播放/暂停、上一曲/下一曲、播放模式切换、进度点击/拖动跳转、收藏（本地曲目）、静音与音量滑块、主题令牌与状态条/弹层渲染（状态条在迷你/沉浸形态下渲染于底部，弹层覆盖在形态内容之上）；Space、←/→、↑/↓、Ctrl+O 等全局快捷键继续生效；Esc 在没有弹层且无文本输入聚焦时退出迷你。无曲目时显示占位封面、“未在播放”与引导文案。
- **进入/退出沉浸歌词页**：歌词抽屉顶部“沉浸歌词”按钮进入；进入前记录当前视图与右侧抽屉状态，Escape 或底部“退出”按钮返回该视图与抽屉状态。页面当前行高亮放大、相邻行弱化、其余行次要色；当前行变化时自动滚动使其垂直居中（受可滚动范围钳制），点击任意歌词行跳转到对应时间并应用该曲偏移。偏移控件“提前 0.5s / 延后 0.5s / 重置”与歌词抽屉共用 `lyric_offsets.json` 持久化；底部保留上一曲/播放暂停/下一曲与可拖动进度条；无歌词或无有效时间戳显示“暂无歌词”；切歌即时刷新曲目摘要与歌词。
- **互斥与恢复**：进入迷你播放器会自动退出沉浸歌词页并恢复对应窗口尺寸（反之进入沉浸歌词页会自动退出迷你播放器并恢复进入迷你前的完整窗口）；迷你模式下隐藏的抽屉/视图状态在退出迷你后保留，沉浸歌词页退出后恢复此前抽屉（包括从歌词抽屉进入并恢复歌词抽屉）。

## 曲库导入与标签编辑

- **拖放导入**：向主窗口拖放本地文件或文件夹即可导入（任务在后台执行，同一时间只运行一个曲库扫描/导入任务）：文件夹登记为曲库根目录并递归扫描；受支持的普通音频文件按规范化路径/稳定 ID 去重入库，不新增根目录；非音频、不存在或不支持的加密/专有容器条目计入跳过（仅按扩展名识别，不读取内容）。状态条在处理中显示“正在导入…”，完成后显示“已导入 N 首歌曲，跳过 M 项”，没有任何可导入项时显示“未找到可导入的音频文件（跳过 M 项）”。
- **刷新曲库**：重新扫描全部根目录，并保留不在任何根目录下、文件仍存在且扩展名仍受支持的单文件导入曲目；根目录下或文件已消失的曲目按扫描结果刷新/移除。
- **编辑歌曲信息**：曲目行“编辑信息”对普通音频打开编辑弹层，可编辑标题（必填，去首尾空白后不能为空）、歌手、专辑（空值会移除对应标签项）与歌词（多行文本，可为空）。保存时先在目标文件同目录写入临时副本、经 lofty 写入标签并重新读取校验，校验通过后原子替换原文件；任何失败都清理临时文件且原文件内容不变，并在弹层内显示可读错误。若同目录存在同名 `.lrc` 文件，歌词会以原子方式同步写入该 `.lrc`（空歌词清空内容），否则写入内嵌歌词标签。不支持的加密/专有容器格式不支持编辑标签（点击时提示），也不支持编辑封面。
- 标签写回成功后同步更新曲库中的标题/歌手/专辑/歌词并持久化 `library.json`，同时刷新队列抽屉与播放栏显示；写入具体格式依赖 lofty 的标签写支持，不支持的格式返回可读错误且不修改文件。

## 歌单与 M3U 导入导出

- **歌单重命名**：歌单详情“重命名”按钮打开预填当前名称的弹层；校验与新建一致（去首尾空白后非空、最长 60 字符、与其他歌单大小写不敏感重名拒绝、歌单不存在返回未找到），成功后保留 ID、顺序、曲目列表与创建时间并持久化，失败在弹层内显示可读错误。
- **导入 M3U/M3U8**：侧边栏“我的歌单”的“导入 M3U”入口选择 UTF-8 的 `.m3u`/`.m3u8` 文件，后台解析并导入：识别 `#EXTM3U`、`#PLAYLIST:<名称>`、`#EXTINF:<秒>,<标题>` 与路径行；支持 Windows 盘符/UNC 绝对路径与相对歌单目录的路径，`http://`、`https://` 等 URL、缺失路径与不支持的文件计入跳过。条目按顺序匹配曲库曲目，本地存在且受支持但尚未入库的文件自动按单文件导入补入曲库；歌单名取 `#PLAYLIST`（首个非空）或文件名（去扩展名），均为空时使用“导入的歌单”，超过 60 字符截断，重名时依次追加 ` (2)`、` (3)`… 并保持不超过 60 字符；曲目 ID 去重并保持首次出现顺序；成功后进入新歌单并提示导入与跳过数量。
- **导出 M3U**：歌单详情“导出 M3U”打开系统保存对话框（默认 `<歌单名>.m3u8`，可选 M3U8/M3U），后台生成 UTF-8 文本：`#EXTM3U`、`#PLAYLIST:<歌单名>`，每首曲目输出 `#EXTINF:<时长秒数>,<歌手> - <标题>`（歌手为空时为标题，换行替换为空格）与曲目原文件绝对路径，换行使用 `\n`；通过同目录临时文件 + 原子重命名替换目标文件，失败清理临时文件且不破坏已有目标。

## 均衡器、DSP 与频谱

- **均衡器**：中心频率 `[31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000]` Hz；每段 -12.0 至 +12.0 dB，界面 0.5 dB 步进；RBJ 峰值双二阶滤波器（Q=1.41，按采样率计算，每声道独立 Direct Form II Transposed 状态）。`eq_enabled=false` 或全部增益为 0 且响度均衡关闭时逐样本直通。预设：默认(flat)、流行(pop)、摇滚(rock)、爵士(jazz)、古典(classical)、低音增强(bass_boost)、人声(vocal)；手动调整后预设显示为“自定义(custom)”。
- **响度均衡**：attack 5 ms / release 100 ms 包络，阈值 -12 dBFS，4:1 压缩，各声道联动；输出限幅至 -1 dBFS（线性约 0.8913）。开启时动态范围压缩生效，关闭且 EQ 旁路时逐样本直通。
- **频谱**：DSP 之后、音频输出前取样，按声道平均混合；环形缓冲保留最近样本，取最近 2048 点（不足前补零）加 Hann 窗做 FFT；归一化幅值 `4*|X[k]|/N`；32 个频段按 30 Hz–16 kHz 对数等宽划分（超出 Nyquist 的频段为 0），每频段取最大幅值，`level = clamp((20*log10(max(mag,1e-6)) + 60)/60, 0, 1)`。暂停或停止时快照为全 0；界面约 30 FPS 刷新频谱抽屉。
- 界面：播放栏“音效”按钮进入“均衡与音效”页，含 10 个竖向滑块、预设按钮、总开关、重置与“响度均衡”开关；参数实时发送给引擎并写入 `settings.json`。

## 系统托盘与媒体键（Windows）

- 应用启动后在独立消息线程创建托盘图标（`assets/tray.ico` 内嵌加载，提示文本 `TuneUnseal`）。左键点击/双击托盘发送“显示主窗口”；右键菜单依次为：显示主窗口、播放/暂停、上一曲、下一曲、退出。
- 默认 `close_to_tray=true`：点击主窗口关闭按钮（自建标题栏关闭按钮或系统关闭请求）时隐藏主窗口到托盘，播放继续；通过托盘“显示主窗口”恢复；选择托盘“退出”才真正退出并注销热键、移除图标。设置页“关闭窗口时最小化到系统托盘”可关闭该行为。
- 全局媒体键通过 `RegisterHotKey` 注册 `VK_MEDIA_PLAY_PAUSE`、`VK_MEDIA_NEXT_TRACK`、`VK_MEDIA_PREV_TRACK`、`VK_MEDIA_STOP`（`MOD_NOREPEAT`），窗口失焦或隐藏到托盘时仍然生效；若某个热键被其他程序占用，会记录到设置页状态并继续注册其余按键，不影响应用运行。
- 设置页“系统集成”显示托盘与媒体键状态。macOS/Linux 使用编译通过的空实现：不创建托盘、不注册热键，关闭窗口（macOS 原生关闭按钮或关闭请求）直接退出应用。

## 自动更新

更新清单 schema `tuneunseal.update.v2`，示例见 [`docs/examples/update-manifest.example.json`](docs/examples/update-manifest.example.json)（可使用 `python tools/sign-update-manifest.py` 以发布私钥重新签名）：

```json
{
  "schema": "tuneunseal.update.v2",
  "version": "0.7.0",
  "notes": "更新说明",
  "url": "https://downloads.example.com/TuneUnseal-0.7.0-Setup.exe",
  "sha256": "<64 位十六进制 SHA-256>",
  "size": 12345678,
  "key_id": "tuneunseal-release-2026",
  "signature": "<Ed25519 签名（hex）>"
}
```

- 必填：`schema`（`tuneunseal.update.v2`）、`version`（semver，不带前导 `v`）、`url`（仅 HTTPS）、`sha256`（64 位十六进制）、`size`（1 字节–200 MiB）、`key_id`、`signature`；可选 `notes`（仅展示、不参与签名）。签名载荷覆盖 `schema`、`version`、`url`、`sha256`、`size`、`key_id`，客户端使用内置 Ed25519 公钥验签；未知 `key_id`、签名错误、字段缺失或篡改都会拒绝。
- **无默认更新地址**：`DEFAULT_UPDATE_URL` 为空，不再内置 `updates.tuneunseal.app`；旧配置中的该历史地址会在设置加载或保存时被清除。未配置地址时不会发起任何更新请求。
- **默认关闭自动检查**：`auto_check_updates` 默认 `false`；开启自动检查也必须先配置合法 HTTPS 地址。端点解析顺序：环境变量 `TUNEUNSEAL_UPDATE_URL`（非空）→ 设置页“更新清单地址”`update_url`（非空）；脱离测试环境仅允许 `https://`，明文 HTTP 与 FTP 等一律拒绝。设置加载时同样会清除非 HTTPS 地址并关闭自动检查。
- **拒绝降级**：清单版本必须高于当前版本；低于当前版本以“已拒绝降级”失败，等于当前版本显示“已是最新”。
- 清单上限 256 KiB、超时 15 s；下载上限 200 MiB（`size` 更小时以 `size` 为准）、连接/响应超时 15 s、整体 300 s；流式写入 `<cache>/updates/<文件名>.part` 并同时计算 SHA-256，同时校验实际字节数与清单 `size` 一致；摘要/大小不匹配、超限、超时或 HTTP 错误都会删除临时文件；成功后重命名为 `<cache>/updates/<文件名>`。
- **安装前校验与显式确认**：设置页“自动更新”区域显示当前版本、更新地址输入与保存、自动检查开关、检查更新按钮及状态（检查中/已是最新/发现新版本+说明/下载更新包/下载中/已下载/安装/错误）。下载完成后不会自动安装，而是打开安装确认弹层，展示版本、文件路径、来源 URL、SHA-256、大小、签名 key_id、哈希校验结果与安装包签名校验状态；用户点击“确认并安装”后应用重新校验大小与哈希，并通过系统级签名校验（Windows：`Get-AuthenticodeSignature` 必须为 `Valid` 且存在签名证书；macOS：`codesign --verify --deep --strict` 与 `spctl --assess`；其他平台 fail-closed），全部通过且调用方传入用户确认标记后才启动安装程序。
- **过渡策略**：证书尚未配置时 `AUTO_INSTALL_ENABLED = false`，安装确认弹层展示过渡策略说明，不执行自动安装，只允许“打开下载目录”由用户按 SHA-256 与发布说明手动安装。此策略与 `SECURITY.md` 的密钥管理、漏洞披露说明一致；仓库发布流水线提供签名钩子与显式阻塞信息，但不包含自动更新清单上传、差分更新或后台常驻更新服务。
- 清空缓存会清理 `updates/` 中已下载的更新包；清空本地数据会同时重置更新地址与自动更新开关。

## 快捷键

| 按键 | 动作 |
| --- | --- |
| `Space` | 播放 / 暂停（文本输入框聚焦时不触发） |
| `←` / `→` | 后退 / 前进 5 秒（文本输入框聚焦时不触发） |
| `↑` / `↓` | 音量 +/− 5%（文本输入框聚焦时不触发） |
| `PageUp` / `PageDown` | 主内容区（弹层打开时为弹层列表）向上 / 向下一页滚动（文本输入框聚焦或 IME 组词时不触发） |
| `Home` / `End` | 主内容区（弹层打开时为弹层列表）滚动到顶部 / 底部（文本输入框聚焦或 IME 组词时不触发） |
| `Ctrl+O` | 打开文件夹选择并添加音乐文件夹 |
| `Ctrl+F` | 聚焦搜索框：在线搜索页且输入框未聚焦时聚焦页面关键词框，其他页面聚焦顶部搜索框（仅完整布局生效；输入框聚焦时不触发） |
| `Ctrl+L` | 切换“歌词”抽屉（仅完整布局生效） |
| `Enter` | 在线搜索关键词框聚焦时触发搜索（IME 组词期间只确认候选、不触发；筛选框 Enter 不发请求） |
| `Tab` / `Shift+Tab` | 在线搜索页内按视觉顺序在关键词框、搜索、搜索设置、音源勾选块、条数步进、筛选、清除筛选、显示不可播放、全选、结果行勾选/播放/下载等可交互控件间移动焦点 |
| `Esc` | 关闭弹层；否则输入框失焦；否则迷你播放器/沉浸歌词页退出；否则完整布局关闭抽屉 |

Space / ←→ / ↑↓ 在迷你播放器与沉浸歌词页中同样生效（文本输入框聚焦或弹层打开时不触发播放动作）。在线搜索页的按钮、勾选块、复选框、开关等可聚焦控件均支持 Enter/Space 等价点击，聚焦时显示 `accent_border` 外框；Tab/Shift+Tab 将焦点移到视口外的控件或结果行时，页面会自动滚动使其进入吸顶表头下方的可见区域。快捷键解析为纯函数（`state::resolve_shortcut`），有单元测试覆盖。

页面滚动：完整布局下顶部栏与页头固定，主内容区独立滚动；列表页表头固定在行滚动区顶部。在线搜索页的搜索卡与工具栏随页面滚动、不吸顶，结果表头滚到视口顶部后吸顶；结果超过 100 行时启用可变行高虚拟滚动，搜索卡/工具栏与结果表头位于虚拟行区之外、不随行回收。覆盖式滚动条在指针进入滚动区域或滚动时淡入，拖动滑块、进度条或音量条期间暂停滚轮滚动；滚轮按所在区域路由（侧栏、抽屉、插件输出与弹层独立滚动，不穿透到主内容）。

## 测试

```powershell
cargo test --workspace
```

覆盖内容（各 crate 内测试与集成测试）：

- `tuneunseal-core`：曲库扫描与元数据回退（已知加密容器显式跳过且不触碰源文件）、单文件导入去重与刷新保留、LRC 解析/高亮/时间偏移、歌单（含重命名）/收藏/历史/搜索、M3U/M3U8 解析与导入准备/导出格式/原子写入、普通音频标签写回与同名 `.lrc` 同步（失败不修改原文件、加密拒绝）、会话与歌词偏移持久化/损坏恢复、设置（含倍速回退与在线搜索音源勾选/条数/全部取消勾选）与损坏恢复、清空缓存、更新清单校验/检查/下载校验、HTTPS 强制与旧默认端点拒绝、Ed25519 清单验签（篡改/缺失签名/未知密钥拒绝）、降级拒绝、默认不发起更新请求、下载后大小与 SHA-256 校验、安装前大小/哈希/安装包签名校验与用户确认及过渡策略（未签名安装包拒绝）、清空全部本地数据、示例清单校验；插件驱动在线搜索（本地 WAT 测试插件与 `MockServer` 覆盖：插件音源发现/停用过滤/排序、双插件并聚合与 `SourceFinished` 增量事件、`plugin_data` 透传与旧 JSON 兼容、单源失败/超时/格式错误隔离、显式隐藏行不探测、阶段 B 并行探测与总预算、`resolve` 回退与大小校验、缓存取链路径与超短音频清理、下载落盘与封面嵌入/失败清理）、筛选纯函数、试听片段识别、条数钳位；下载（`download.rs`：默认/自定义下载目录解析与回落、旧 `settings.json` 兼容与相对/非法路径回落、文件名清洗/Windows 保留名/长度限制、扩展名推断、原子发布与不覆盖编号、并发下载去重、短音频/超限/HTTP 错误/未知扩展名清理临时文件、清空缓存保留已下载文件）；插件宿主 v2（清单/槽位/配置 schema/CLI 冲突校验、安装预览与原子安装、WASM 沙箱与超时/内存/输出限制、`http_request` 主机白名单/重定向/私有地址阻断、`file_request` 目录范围/路径规范化/穿越与符号链接防护、授权存储与默认/最严格匹配、AES-256-GCM secret 密钥库与损坏恢复、审计日志与轮转、插件 CLI 参数解析/隐藏命令/非交互错误提示）。
- `tuneunseal-player`：合成测试音频（脚本生成正弦波 MP3/FLAC/WAV/OGG/M4A，非真实录音）解码出非空样本、引擎核心的播放/暂停/切歌/跳转/音量/静音/模式/自动续播/错误处理、倍速与非法值回退、睡眠倒计时到期暂停/播完当前曲目停止/手动切歌与清空队列交互、队列下一首播放/移除/清空、会话恢复与从保存进度续播（使用可注入 `FakeOutput` 与可注入时刻，无需音频设备）、DSP 旁路位级一致、频段增益响应、预设、响度均衡与限幅、频谱正弦频段映射与静音/样本不足。
- `tuneunseal-app`：CLI 参数解析与真实子进程集成（`--help`/`--version`/未知命令与参数退出码、插件 CLI 动态分发与隐藏命令）、快捷键解析、托盘菜单与媒体键映射、倍速/歌词偏移/睡眠定时文案格式化辅助函数、标题栏按钮布局/最大化还原/平台策略与关闭到托盘决策纯函数、迷你播放器/沉浸歌词模式状态机（进入/退出/互斥与窗口尺寸与位置/最大化/视图/抽屉恢复）、按形态生效的最小窗口尺寸钳制、歌词跳转目标偏移换算、沉浸歌词行强调/字号与居中滚动偏移辅助函数、在线队列项元数据/来源标签构造、在线搜索界面纯逻辑（布局宽度与紧凑断点、摘要可见性与状态判定优先级、结果表勾选三态、插件可用性区分、状态徽标优先级与上限、格式与下载目录提示、焦点顺序、勾选/全选（筛选保留、新搜索清空））与下载任务去重/过期事件隔离纯逻辑、在线播放/下载集成链路（WAT 测试插件 `resolve` → 宿主缓存到 `remote/` → 真实解码器 → `EngineCore`/`FakeOutput` 播放；下载到临时下载目录后解码校验，并覆盖未安装插件的可读中文错误）、输入框/多行文本框 IME 光标范围回退与空内容/多字节/换行边界。

测试使用临时目录、本地模拟 HTTP 服务、仓库音频夹具的临时副本与合成样本，不依赖外网或真实用户目录；播放引擎测试不依赖真实音频输出设备。

## 已知限制

- 系统托盘与媒体键仅在 Windows 实现并验证；macOS/Linux 为占位实现。
- 自建标题栏在 Windows 完成运行验证；macOS 保留原生红黄绿交通灯、Linux 客户端装饰（窗口菜单、边缘缩放）仅按 GPUI 平台能力实现并保持源码可编译，未在 macOS/Linux 实测；Linux 无合成器或服务端不支持客户端装饰时回退系统装饰，由系统提供窗口边框与控制按钮。
- 加密/专有容器格式（如 `.ncm`、`.qmc*`、`.mflac*`、`.mgg*`、`.kgm*`、`.vpr`、`.kwm`、`.mg3d` 等）不在支持范围，导入时仅按扩展名识别并跳过/拒绝，绝不尝试解密或写盘缓存。
- 公开应用不内置任何音源插件或第三方协议适配；在线搜索、在线播放与下载仅使用已安装且启用的 `online-search` 插件，未安装可用插件时为空状态。插件返回的 `stream_url`/`cover_url` 与插件 `http_request` 同样执行私网安全策略：拒绝 `localhost`、回环、私网、链路本地、未指定、多播等地址，域名在连接前解析并校验全部结果且固定公网地址防 DNS 重绑定，每次重定向逐跳复检（本地 MockServer 测试显式开启 `OnlineConfig.allow_private_network`）。插件返回的直链若受平台限制、失效或仅返回试听片段，对应操作会失败并显示可读中文错误或被隐藏，宿主不内置任何绕过手段。
- 插件界面仅支持清单声明的固定槽位与 JSON Schema 子集配置表单，不支持插件提供的 HTML/JavaScript/WebView；插件 CLI 命令与内置命令或其他插件冲突时拒绝安装。
- 自动更新无默认地址，需要自行部署 HTTPS 更新清单并用发布私钥签名；仓库提供三平台打包脚本与 CI（见[安装包构建与分发](#安装包构建与分发)），发布需手动触发并人工审批（禁止 tag 自动发布），但当前未配置 Windows Authenticode 与 macOS Developer ID/公证凭证（脚本输出明确阻塞信息，过渡版本关闭自动安装更新），也不包含自动更新清单发布、差分更新、回滚或后台常驻更新服务。
- 迷你播放器与沉浸歌词页不持久化到设置，重启后回到完整布局；窗口位置 (x/y) 恢复仅 Windows 实现并实测，macOS/Linux 只恢复尺寸与最大化（使用同一套源码的尺寸/最大化逻辑，未实测）；Linux/macOS 上按形态最小尺寸钳制与窗口还原行为以 GPUI 平台能力为准。
- 倍速播放使用 Rodio `Player::set_speed`，变速时会同时改变音高，不提供保持音高的时间拉伸；睡眠定时器状态仅当次运行有效，不随重启恢复。
- 标签编辑仅支持普通音频的标题、歌手、专辑与歌词（不支持封面编辑，也不支持不支持的加密/专有容器格式）；可写格式取决于 lofty 的标签写回支持，不支持的格式会返回可读错误且不修改文件；同名 `.lrc` 存在时歌词同步写入该文件。
- M3U/M3U8 导入只接受 UTF-8 文本与本地路径（URL 条目计入跳过）；导出使用当前曲目原文件绝对路径。
- 播放模式为“顺序 / 列表循环 / 单曲循环 / 随机”；无 EQ 动态曲线编辑。

## 算法与开源致谢

- [GPUI](https://github.com/zed-industries/gpui)（Apache-2.0）、[gpui_platform](https://crates.io/crates/gpui_platform)（Apache-2.0）：界面框架；`widgets/text_input.rs` 与 `widgets/text_area.rs` 分别改编自 GPUI 官方 `input` 示例的多行扩展版本（Apache-2.0），保留输入法与选择/剪贴板支持。`vendor/gpui_platform_windows` 为 `gpui_platform_windows` 0.3.0 的 Apache-2.0 衍生副本，仅修补 Windows IME 候选框定位与字符位置查询（见 `docs/windows11-ime-acceptance.md`），通过根 `Cargo.toml` 的 `[patch.crates-io]` 使用。
- [Rodio](https://github.com/RustAudio/rodio)（Apache-2.0/MIT）与 Symphonia：音频解码与输出；测试音频夹具（`beep.wav`、`beep3.ogg`、`music.mp3`、`music.flac`、`music.m4a`）由 `tools/generate_synthetic_assets.py` 合成生成，不含 Rodio 仓库或其他第三方音频文件。
- [wasmtime](https://github.com/bytecodealliance/wasmtime)（Apache-2.0 WITH LLVM-exception）：插件 WASM 沙箱运行时。
- aes-gcm / ring（Apache-2.0/MIT）：插件 secret 密钥库加密与 TLS。
- lofty（MIT/Apache-2.0）：音频标签读取与写回；rustfft（MIT/Apache-2.0）：FFT；reqwest/rustls、serde、sha2、semver、directories、rfd、windows crate 等依赖见各 crate `Cargo.toml`。

## 许可与第三方声明

- 项目自身以 **NO CLAUDE License 1.0（NCL-1.0，SPDX：`LicenseRef-NCL-1.0`）** 发布，全文见根目录 [`LICENSE`](LICENSE)、声明见 [`NOTICE`](NOTICE)（版权人 `janeluo`）。NCL-1.0 由 Apache License 2.0 全文（Part B）与 NO CLAUDE Rider（Part A，排除 Anthropic 及其关联方/系统）组成，不是 Apache-2.0 单独许可；Part A 仅收窄 Part B 的授权，Part A 与 Part B 冲突时以 Part A 为准。该许可证尚未获 OSI/SPDX 认证，SPDX 标识使用自定义引用 `LicenseRef-NCL-1.0`；Cargo 清单同时声明 `license = "LicenseRef-NCL-1.0"` 与 `license-file = "LICENSE"`。此前已按 MIT 发布的版本继续适用其原 MIT 许可。
- 第三方 Rust 依赖、许可证全文、素材说明与未核实来源列表见 [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)，由 `python tools/generate_third_party_notices.py` 生成；CI 运行 `--check` 防止清单与 `Cargo.lock` 脱节，并运行 `cargo-deny check licenses bans sources` 执行许可证策略（允许 MIT/Apache-2.0/BSD/ISC/MPL-2.0 等，拒绝 GPL/AGPL/SSPL/未知许可；`MPL-2.0` 组件按文件级 copyleft 处理：未修改上游源码、随包附许可证全文并提供源码获取方式，详见 `THIRD_PARTY_NOTICES.md`）。已移除的历史解密参考依赖（`unlock-music/cli`、`@jixun/kugou-crypto`）不再出现在依赖、源码、安装包或 SBOM 中。第三方组件仍分别适用其各自许可证，不因本项目采用 NCL-1.0 而改变。
- 发布流水线生成 CycloneDX SBOM（`tuneunseal-sbom-<version>.cdx.json`），并执行合规文件检查与产物敏感扫描；三平台安装包均随包附带 `LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md` 以及 `PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md` 五份合规文件与 SBOM。
- 内部合规审查意见不替代执业律师出具的正式法律意见；涉及发布阻断项或具体授权判断时请咨询执业律师。

## 法律、隐私与合规

TuneUnseal 是本地播放器与工具，**与各音乐平台无任何关联、未获授权或认可**，不提供任何音乐内容，不内置账号登录、内容接口或曲库。使用本应用前请阅读以下文件（首次启动时会展示法律提示，需确认后才能进入应用；设置页“网络与数据说明”“本地数据”“举报与投诉”提供常驻入口）：

| 文件 | 说明 |
| --- | --- |
| [`PRIVACY.md`](PRIVACY.md) | 隐私政策：数据仅在本地处理、网络请求场景、数据目录与清空方式、联系渠道 |
| [`TERMS.md`](TERMS.md) | 用户协议（EULA）：许可、使用规范、与音乐平台关系、免责声明与责任限制 |
| [`COPYRIGHT.md`](COPYRIGHT.md) | 版权声明：应用与文档权属、商标状态、第三方开源组件（含 MPL-2.0）与用户内容 |
| [`TAKEDOWN.md`](TAKEDOWN.md) | 侵权投诉与举报指引：投诉渠道、通知内容与处理流程 |
| [`SECURITY.md`](SECURITY.md) | 安全说明：支持版本、更新安全模型、签名密钥管理与漏洞披露渠道 |

- **运营主体 / 联系方式 / 适用法域**：运营主体为 `janeluo`，项目指定域名为 `tuneunseal.janeluo.com`（当前未部署网站或域名邮箱，不作为即时联系渠道）；公开联系与投诉渠道为 GitHub Issues（`https://github.com/yyn0210/tuneunseal/issues`），安全漏洞请使用 GitHub 私有漏洞报告（`https://github.com/yyn0210/tuneunseal/security/advisories/new`）。适用法律为中华人民共和国法律（不含冲突法规则）。五份法律文件已替换发布前占位内容；本版本未配置代码签名与公证，`AUTO_INSTALL_ENABLED=false`。
- 应用内“设置 → 网络与数据说明”展示免责声明、数据/网络说明与五份法律文件入口；“设置 → 本地数据”展示实际数据目录、缓存目录与“打开数据目录”“清空本地数据并重置”入口；“设置 → 举报与投诉”提供投诉模板复制与 `TAKEDOWN.md` 查看入口。
- 合规文件随三平台安装包分发并由 `verify-*` 校验，CI 校验必需合规文件存在且非空；发布前核对项与发布门禁见 [`docs/release-checklist.md`](docs/release-checklist.md)。
