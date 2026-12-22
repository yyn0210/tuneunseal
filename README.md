# TuneUnseal

TuneUnseal 是一款使用 **Rust + GPUI 0.3 + Rodio 0.23** 构建的跨平台桌面音乐播放器。界面与信息架构对齐 QQ 音乐、网易云音乐：左侧导航与歌单/音源、顶部搜索与导航、底部播放控制栏、右侧队列/歌词/频谱抽屉；同时提供本地曲库管理、多平台加密音乐解密导出、自定义 JSON 音源、均衡器/DSP 音效、实时频谱、系统托盘与全局媒体键、自动更新。

> 本版本在当前 **Windows** 环境完成构建、测试与启动验证；macOS / Linux 保留同一套跨平台源码与构建说明，但未在本机实测。

## 界面截图

![发现音乐 · 深色主题（空曲库）](docs/design/app-screenshot.png)

![本地曲库播放中 · 右侧实时频谱抽屉](docs/design/app-screenshot-playing.png)

![歌词抽屉 · 当前行高亮](docs/design/app-screenshot-lyrics.png)

截图由本机实际运行 `target\debug\tuneunseal.exe` 捕获（150% DPI；演示曲库为临时夹具）。

## 功能一览

- **播放**：MP3、FLAC、WAV、OGG Vorbis、AAC（M4A/MP4）、AIFF、ALAC；播放/暂停、上一曲/下一曲、拖动进度、音量、静音；顺序播放 / 列表循环 / 单曲循环 / 随机播放；播放队列与曲目结束自动续播。
- **本地曲库**：添加文件夹递归扫描（后台执行、自动去重），lofty 读取标题/歌手/专辑/时长/封面/内嵌歌词，同名 `.lrc` 优先；发现音乐、本地音乐（歌曲/专辑/歌手）、最近播放、我喜欢、搜索、歌单（新建/添加/移除/删除）；JSON 持久化。
- **会员音乐文件解密**（仅处理用户本地已下载文件，只还原容器内原始音频字节，不转码）：网易云 NCM；QQ 音乐 QMC 系列；酷狗 KGM/KGMA/VPR；酷我 KWM；咪咕 MG3D。加密曲目导入曲库后可透明缓存播放，并可一键导出解密副本；CLI 提供 `tuneunseal decrypt`。
- **自定义音源**：添加 `tuneunseal.source.v1` 声明式 JSON 清单 URL，校验后持久化；按模板搜索、解析曲目列表、下载音频到缓存并播放（不执行任何第三方脚本）。
- **均衡器与 DSP**：10 段图形均衡器（31 Hz–16 kHz，±12 dB，0.5 dB 步进；7 个预设）与响度均衡（-12 dBFS 阈值、4:1 压缩、-1 dBFS 限幅）；播放中实时生效并持久化。
- **实时频谱**：DSP 之后取样、2048 点 Hann 窗 FFT、32 个对数频段（30 Hz–16 kHz），右侧抽屉“频谱”标签以竖条实时渲染。
- **系统托盘与媒体键**（Windows 原生实现）：托盘菜单（显示主窗口/播放暂停/上一曲/下一曲/退出）；关闭主窗口默认隐藏到托盘并继续播放；全局媒体键（播放暂停/上一曲/下一曲/停止）在窗口失焦时生效。
- **自动更新**：`tuneunseal.update.v1` 清单检查、semver 比较、流式下载与 SHA-256 校验、启动外部安装程序；启动时可后台自动检查（默认开启，可在设置页关闭）。
- **界面**：深色主题（默认，红色强调 `#FF3B5C`）与浅色主题（绿色强调 `#12B76A`），切换即时生效并持久化；播放栏含封面占位、进度与音量滑块、队列/歌词/频谱/音效入口；空状态、加载状态与可关闭的错误提示条。

## 界面与设计文档

- 设计规范与线框说明见 [`docs/design/ui-design.md`](docs/design/ui-design.md)。
- 音源清单示例见 [`docs/examples/source-manifest.example.json`](docs/examples/source-manifest.example.json)。
- 更新清单示例见 [`docs/examples/update-manifest.example.json`](docs/examples/update-manifest.example.json)。

主窗口初始 1280×820，最小 1100×700。布局：

```text
┌──────────────────────────────────────────────────────────────────────┐
│ 顶部栏：TuneUnseal · 后退/前进 · 全局搜索 · 主题 · 设置              │
├──────────────┬───────────────────────────────────┬───────────────────┤
│ 左侧栏       │ 主内容区                          │ 右侧抽屉（可选）  │
│ 发现音乐     │ 发现 / 本地音乐 / 最近播放 / 我喜欢│ 队列 / 歌词 / 频谱│
│ 本地音乐     │ 搜索 / 歌单 / 专辑 / 歌手         │                   │
│ 最近播放     │ 自定义音源 / 均衡与音效 / 设置    │                   │
│ 我喜欢       │                                   │                   │
│ 我的歌单     │                                   │                   │
│ 自定义音源   │                                   │                   │
│ 均衡与音效   │                                   │                   │
│ 设置         │                                   │                   │
├──────────────┴───────────────────────────────────┴───────────────────┤
│ 播放栏：封面/标题/歌手/收藏 | 播放模式·上一曲·播放·下一曲·进度 | 音效·音量·歌词·频谱·队列 │
└──────────────────────────────────────────────────────────────────────┘
```

## 技术架构

Cargo workspace 三个 crate：

| Crate | 职责 |
| --- | --- |
| `crates/tuneunseal-core` | 领域模型（`model.rs`）、播放队列纯逻辑（`queue.rs`）、加密格式识别与解密（`crypto/`：`ncm.rs`、`qmc.rs`、`kgm.rs`、`kwm.rs`、`mg3d.rs`、`sniff.rs`）、曲库扫描（`library.rs`）、歌单/收藏/历史/搜索（`playlist.rs`）、LRC 歌词（`lyrics.rs`）、自定义音源（`sources.rs`）、自动更新（`update.rs`）、JSON 持久化与损坏恢复（`store.rs`）。不依赖 GPUI/Rodio，可在无界面环境测试。 |
| `crates/tuneunseal-player` | Rodio 0.23 播放引擎（`engine.rs`：生产 `RodioOutput` 与可测试 `EngineCore`/`AudioOutput` 抽象）、解码器构造（`decode.rs`）、DSP（`dsp.rs`：10 段峰值 EQ、响度均衡、限幅、`DspSource`）、频谱（`spectrum.rs`：环形缓冲、Hann 窗、rustfft、32 频段映射）。 |
| `crates/tuneunseal-app` | GPUI 0.3 界面（`app.rs` 根视图与控制器、`views/` 各页面、`widgets/text_input.rs` 支持输入法/选择的输入框、`theme.rs` 设计令牌、`assets.rs` 内嵌图标）、CLI（`cli.rs`）、Windows 托盘/媒体键/窗口显隐（`platform/`）。 |

数据流：界面操作 → `TuneUnsealApp` 更新状态/发命令 → `tuneunseal_player::Engine` 工作线程播放 → 每 33 ms 轮询引擎快照与频谱并刷新界面；扫描/导出/音源/更新等阻塞任务在后台线程执行，通过 channel 把结果送回界面线程。

### 数据与缓存

路径由 `directories` crate 按平台解析（设置页显示实际路径）：

- 数据目录：`settings.json`、`library.json`、`playlists.json`、`favorites.json`、`history.json`、`sources.json`。所有 JSON 采用临时文件 + 重命名原子写入；读取失败或内容损坏时把原文件重命名为 `<name>.corrupt`（必要时追加序号）并回退默认值。
- 缓存目录：`decrypted/`（加密文件解密缓存）、`remote/`（自定义音源下载）、`covers/`（封面缓存）、`updates/`（更新包与 `.part` 临时文件）。设置页“清空缓存”清理 `decrypted/`、`remote/`、`updates/`，保留封面与全部用户数据。

## 构建与运行

### 前置条件

- **Rust stable**：请使用较新的 stable 工具链并执行 `rustup update stable`（本工程在 Rust 1.100.1 上验证；`gpui-macros 0.3.0` 需要较新的标准库特性，1.97.1 会编译失败）。
- **Windows**：Visual Studio 2022（MSVC 链接器与 Windows SDK，用于链接及编译 `ring` 等依赖）；本机不需要额外安装 OpenSSL（HTTP 使用 rustls + ring）。
- Linux/macOS（仅提供说明，未实测）：除 Rust 外需要平台 C 工具链与 GPUI 的系统依赖（Linux：X11/Wayland、Vulkan/Mesa 或 EGL、xkbcommon、fontconfig 等开发包；macOS：Xcode Command Line Tools）。如遇 Linux 平台依赖问题，请参考 GPUI 官方构建说明。

### 命令

```powershell
# 首次编译（依赖较多，Windows 首次编译可能耗时较长）
cargo build -p tuneunseal-app

# 启动桌面应用（不带参数）
cargo run -p tuneunseal-app --bin tuneunseal

# 直接运行构建产物
./target/debug/tuneunseal.exe

# 运行全部测试（core / player / app，含解密切片、DSP、频谱、引擎、音源/更新、CLI 集成）
cargo test --workspace

# 命令行
./target/debug/tuneunseal.exe --help
./target/debug/tuneunseal.exe --version
./target/debug/tuneunseal.exe decrypt "D:\Music\song.ncm" --out "D:\Music\decrypted"
```

`decrypt` 的退出码：`0` 成功（标准输出打印导出路径）；`1` 解密/IO 错误；`2` 参数错误。未指定 `--out` 时导出到输入文件所在目录，命名为 `<原名>.decrypted.<原始格式>`；指定 `--out` 时为 `<目录>/<原名>.<原始格式>`；目标存在时自动追加 `-1`、`-2`… 不覆盖。

## 支持的音频格式

### 普通音频（直接播放）

MP3、FLAC、WAV、OGG Vorbis、M4A/MP4（AAC）、AAC、AIFF、ALAC（m4a 容器）。解码由 Rodio 0.23 的 Symphonia 特性提供；实际能否播放取决于容器内编码是否被启用特性支持。

### 加密音乐文件（本地解密）

| 平台 | 扩展名 | 说明 |
| --- | --- | --- |
| 网易云音乐 | `.ncm` | AES-128-ECB 密钥/元数据 + NCM 专用流密码；解析标题/歌手/封面；依赖 `ncm2mp3-core`（Apache-2.0）。 |
| QQ 音乐（QMC v1 静态） | `.qmc0` `.qmc2` `.qmc3` `.qmc4` `.qmc6` `.qmc8` `.qmcflac` `.qmcogg` | 内置映射表流密码。 |
| QQ 音乐（QMC v2） | `.mflac` `.mflac0`~`.mflac8`、`.mgg` `.mgg0` `.mgg1` `.mgg2`、`.mmp4` 等 | 解析尾部 eKey（AES-ECB 解密），支持 RC4 与 Map 密钥变体；明文头嗅探决定输出扩展名。 |
| 酷狗 | `.kgm` `.kgma` `.vpr` | 16 字节魔数 + 头部 `header_len`/密钥；KGM 表算法流密码（`table1`/`table2`/`tableV2`），VPR 额外异或 `vprKey`。算法参考 `@jixun/kugou-crypto`（MIT）与 unlock-music。 |
| 酷我 | `.kwm` | `yeelion-kuwo-tme` / `yeelion-kuwo` 魔数；u64 密钥十进制字符串与内置密钥生成 32 字节掩码，从 0x400 起 XOR。 |
| 咪咕 | `.mg3d` | 加密 WAV；在 0x20–0x280 的 32 字节对齐切片中寻找 32 字节大写十六进制 ASCII 密钥，校验 RIFF/WAVE 头后逐字节 `wrapping_sub`。 |

**不支持**：酷狗 `.kgg`（KGM v5，需要设备密钥库）、需要外部 ekey 的酷我 KWM v2、QQ 音乐 `musicex`/mmkv 外部密钥、网易缓存 `.uc`、喜马拉雅、虾米、Joox 等其他加密格式。相关算法参考 unlock-music 系列开源实现（MIT/Apache-2.0），仅用于本地文件的格式还原。

解密接口位于 `tuneunseal_core::crypto`：`decrypt_to_file`（目标已存在时报错）、`decrypt_to_file_overwrite`、`export_decrypted`（按上节规则生成不冲突路径）、`decrypt_cached`（`decrypted/` 缓存，键由规范化路径、文件长度与修改时间生成）。所有导出先写临时文件再原子重命名，失败会清理残留，不修改源文件。

## 自定义音源协议（`tuneunseal.source.v1`）

在“自定义音源”页输入一个 http/https 的清单 URL，应用拉取、校验并保存清单（重复 id 拒绝）。示例见 [`docs/examples/source-manifest.example.json`](docs/examples/source-manifest.example.json)：

```json
{
  "schema": "tuneunseal.source.v1",
  "id": "demo-source",
  "name": "示例音源",
  "homepage": "https://example.com",
  "headers": { "X-Example": "tuneunseal" },
  "search": {
    "url": "https://example.com/api/search?q={query}&page={page}&limit={limit}",
    "headers": {}
  },
  "stream": {
    "url": "https://example.com/api/stream/{id}",
    "headers": {}
  },
  "response": {
    "tracks_path": "data.songs",
    "field_map": {
      "id": "id", "title": "title", "artist": "artist", "album": "album",
      "duration_ms": "duration_ms", "cover_url": "cover_url", "stream_url": "stream_url"
    }
  }
}
```

- 必填：`schema`（必须为 `tuneunseal.source.v1`）、`id`（2–64 位小写字母/数字/连字符，字母或数字开头）、`name`（1–80 字符）、`search.url`（包含 `{query}`）、`stream.url`（包含 `{id}`）。
- 可选：`homepage`（http/https）、`headers`、`search.headers`、`stream.headers`；`response.tracks_path` 默认 `tracks`（以 `.` 分隔的字段路径，可含数组下标）；`response.field_map` 省略时使用与字段同名路径。
- 占位符（UTF-8 百分号编码）：`{query}`、`{page}`（默认 1）、`{limit}`（默认 20）、`{id}`、`{title}`、`{artist}`；未知占位符原样保留。
- 搜索响应（仅接受 2xx，超时 15 s，响应上限 4 MiB）示例：

```json
{
  "tracks": [
    { "id": "1", "title": "歌曲", "artist": "歌手", "album": "专辑", "duration_ms": 210000,
      "cover_url": "https://example.com/cover.jpg", "stream_url": "https://example.com/a.mp3" }
  ]
}
```

- `stream_url` 可逐曲给出（优先）或用 `stream.url` 模板展开；仅接受 http/https。字段缺失/类型错误的曲目条目会被跳过；`tracks_path` 不存在或不是数组时报错。
- 点播下载：连接/响应超时 15 s、整体 120 s、大小上限 100 MiB；流式写入 `remote/<音源 id>/<hash>.<ext>`，失败会清理 `.part` 临时文件；命中缓存不重复下载；扩展名由 URL 或 Content-Type 推断（mp3/flac/ogg/wav/m4a/aac/aiff）。下载完成后以单曲队列交给播放引擎播放。
- 仅支持 http/https；请求头名称/值不得含换行等非法字符（校验失败会被拒绝）。清单请求超时 10 s、上限 512 KiB。

## 均衡器、DSP 与频谱

- **均衡器**：中心频率 `[31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000]` Hz；每段 -12.0 至 +12.0 dB，界面 0.5 dB 步进；RBJ 峰值双二阶滤波器（Q=1.41，按采样率计算，每声道独立 Direct Form II Transposed 状态）。`eq_enabled=false` 或全部增益为 0 且响度均衡关闭时逐样本直通。预设：默认(flat)、流行(pop)、摇滚(rock)、爵士(jazz)、古典(classical)、低音增强(bass_boost)、人声(vocal)；手动调整后预设显示为“自定义(custom)”。
- **响度均衡**：attack 5 ms / release 100 ms 包络，阈值 -12 dBFS，4:1 压缩，各声道联动；输出限幅至 -1 dBFS（线性约 0.8913）。开启时动态范围压缩生效，关闭且 EQ 旁路时逐样本直通。
- **频谱**：DSP 之后、音频输出前取样，按声道平均混合；环形缓冲保留最近样本，取最近 2048 点（不足前补零）加 Hann 窗做 FFT；归一化幅值 `4*|X[k]|/N`；32 个频段按 30 Hz–16 kHz 对数等宽划分（超出 Nyquist 的频段为 0），每频段取最大幅值，`level = clamp((20*log10(max(mag,1e-6)) + 60)/60, 0, 1)`。暂停或停止时快照为全 0；界面约 30 FPS 刷新频谱抽屉。
- 界面：播放栏“音效”按钮进入“均衡与音效”页，含 10 个竖向滑块、预设按钮、总开关、重置与“响度均衡”开关；参数实时发送给引擎并写入 `settings.json`。

## 系统托盘与媒体键（Windows）

- 应用启动后在独立消息线程创建托盘图标（`assets/tray.ico` 内嵌加载，提示文本 `TuneUnseal`）。左键点击/双击托盘发送“显示主窗口”；右键菜单依次为：显示主窗口、播放/暂停、上一曲、下一曲、退出。
- 默认 `close_to_tray=true`：点击主窗口关闭按钮时隐藏主窗口到托盘，播放继续；通过托盘“显示主窗口”恢复；选择托盘“退出”才真正退出并注销热键、移除图标。设置页“关闭窗口时最小化到系统托盘”可关闭该行为。
- 全局媒体键通过 `RegisterHotKey` 注册 `VK_MEDIA_PLAY_PAUSE`、`VK_MEDIA_NEXT_TRACK`、`VK_MEDIA_PREV_TRACK`、`VK_MEDIA_STOP`（`MOD_NOREPEAT`），窗口失焦或隐藏到托盘时仍然生效；若某个热键被其他程序占用，会记录到设置页状态并继续注册其余按键，不影响应用运行。
- 设置页“系统集成”显示托盘与媒体键状态。macOS/Linux 使用编译通过的空实现：不创建托盘、不注册热键，关闭窗口保持系统默认行为。

## 自动更新

更新清单 schema `tuneunseal.update.v1`，示例见 [`docs/examples/update-manifest.example.json`](docs/examples/update-manifest.example.json)：

```json
{
  "schema": "tuneunseal.update.v1",
  "version": "0.2.0",
  "notes": "更新说明",
  "url": "https://updates.tuneunseal.app/downloads/TuneUnseal-0.2.0-Setup.exe",
  "sha256": "<64 位十六进制 SHA-256>",
  "size": 12345678
}
```

- 必填：`schema`、`version`（semver，不带前导 `v`）、`url`（http/https）、`sha256`（64 位十六进制）；可选 `notes`、`size`（1 字节–200 MiB）。
- 端点解析顺序：环境变量 `TUNEUNSEAL_UPDATE_URL`（非空）→ 设置页“更新清单地址”`update_url`（非空）→ 默认 `https://updates.tuneunseal.app/latest.json`（占位端点，实际发布时请部署自己的清单/安装包或用环境变量覆盖）。
- 清单上限 256 KiB、超时 15 s；下载上限 200 MiB（`size` 更小时以 `size` 为准）、连接/响应超时 15 s、整体 300 s；流式写入 `<cache>/updates/<文件名>.part` 并同时计算 SHA-256，摘要不匹配、超限、超时或 HTTP 错误都会删除临时文件；成功后重命名为 `<cache>/updates/<文件名>`。
- 设置页“自动更新”区域显示当前版本、更新地址输入与保存、启动时自动检查开关、检查更新按钮及状态（检查中/已是最新/发现新版本+说明/下载并安装/下载中/启动安装程序/错误）。点击“下载并安装”会下载校验后启动该安装程序并退出应用；本工程不生成安装包，也不包含签名、差分或后台常驻更新服务。
- 启动时若 `auto_check_updates=true`（默认），在后台检查一次；失败不弹窗、不阻塞播放，状态显示在设置页。清空缓存会同时清理 `updates/` 中已下载的更新包。

## 快捷键

| 按键 | 动作 |
| --- | --- |
| `Space` | 播放 / 暂停（文本输入框聚焦时不触发） |
| `←` / `→` | 后退 / 前进 5 秒（文本输入框聚焦时不触发） |
| `↑` / `↓` | 音量 +/− 5%（文本输入框聚焦时不触发） |
| `Ctrl+O` | 打开文件夹选择并添加音乐文件夹 |
| `Ctrl+F` | 聚焦顶部搜索框 |
| `Ctrl+L` | 切换“歌词”抽屉 |
| `Esc` | 关闭弹层；否则输入框失焦；否则关闭抽屉 |

快捷键解析为纯函数（`state::resolve_shortcut`），有单元测试覆盖。

## 测试

```powershell
cargo test --workspace
```

覆盖内容（各 crate 内测试与集成测试）：

- `tuneunseal-core`：NCM / QMC / KGM / VPR / KWM / MG3D 合成样本解密回环与异常（坏魔数、截断、密钥缺失、校验失败）、导出命名与不覆盖规则、缓存复用、曲库扫描与元数据回退、LRC 解析与高亮、歌单/收藏/历史/搜索、设置与损坏恢复、清空缓存、音源清单校验/模板展开/搜索/下载缓存/下载超限、更新清单校验/检查/下载校验/启动器伪实现、示例清单校验。
- `tuneunseal-player`：真实测试音频（MP3/FLAC/WAV/OGG/M4A）解码出非空样本、引擎核心的播放/暂停/切歌/跳转/音量/静音/模式/自动续播/错误处理（使用可注入 `FakeOutput`，无需音频设备）、DSP 旁路位级一致、频段增益响应、预设、响度均衡与限幅、频谱正弦频段映射与静音/样本不足。
- `tuneunseal-app`：CLI 参数解析与真实子进程集成（`--help`/`--version`/`decrypt` 成功与失败退出码）、快捷键解析、托盘菜单与媒体键映射、格式化辅助函数。

测试使用临时目录、本地模拟 HTTP 服务与合成样本，不依赖外网或真实用户目录；播放引擎测试不依赖真实音频输出设备。

## 已知限制

- 系统托盘与媒体键仅在 Windows 实现并验证；macOS/Linux 为占位实现。
- 酷狗 `.kgg`（v5）、酷我 KWM v2 外部 ekey、QQ 音乐 musicex/mmkv 密钥、网易缓存 `.uc` 以及其他平台格式不在支持范围。
- 自定义音源仅支持声明式 JSON 清单与 http/https；点播音频需完整下载到缓存后才播放（非流式边下边播）；远程搜索结果以单曲队列播放，不参与自动连播队列。
- 自动更新默认端点为占位地址，需要自行部署更新清单与安装程序；不包含安装包制作、签名、差分更新、回滚或后台常驻更新服务。
- 不提供内置在线曲库/账号/云同步；不提供音频转码、标签编辑、多窗口、迷你播放器、桌面歌词悬浮窗、卷积混响/空间音频。
- 播放模式为“顺序 / 列表循环 / 单曲循环 / 随机”；无 EQ 动态曲线编辑。

## 算法与开源致谢

- [GPUI](https://github.com/zed-industries/gpui)（Apache-2.0）、[gpui_platform](https://crates.io/crates/gpui_platform)（Apache-2.0）：界面框架；`widgets/text_input.rs` 改编自 GPUI 官方 `input` 示例（Apache-2.0），保留输入法与选择/剪贴板支持。
- [Rodio](https://github.com/RustAudio/rodio)（Apache-2.0/MIT）与 Symphonia：音频解码与输出；测试音频来自 Rodio 仓库 `assets/`（`beep.wav`、`beep3.ogg`、`music.mp3`、`music.flac`、`music.m4a`）。
- [ncm2mp3-core](https://github.com/Johnserf-Seed/ncm2mp3)（Apache-2.0）：NCM 解密。
- unlock-music / um 系列（MIT，包括 `@jixun/kugou-crypto`、`unlock-music/um`、`inkwise/music-unlock` 等）：QMC、KGM/VPR、KWM、MG3D 等格式算法参考。
- lofty（MIT/Apache-2.0）：音频标签读取；rustfft（MIT/Apache-2.0）：FFT；reqwest/rustls、serde、sha2、semver、directories、rfd、windows crate 等依赖见各 crate `Cargo.toml`。
