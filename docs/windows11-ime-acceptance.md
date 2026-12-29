# Windows 11 中文输入法候选框定位验收记录（PRODUCT-95）

## 环境

| 项目 | 值 |
| --- | --- |
| 操作系统 | Windows 11 Pro，Build 26300 |
| 输入法 | 微软拼音（Microsoft Pinyin），活动输入语言 `zh-Hans-CN`，键盘布局 `0804:{81D4E9C9-1D3B-41BC-9E6C-4B40BF79E35E}{FA550B04-5AD7-411F-A5AC-CA038EC515D7}` |
| 输入法进程/版本 | `ChsIME.exe` 10.0.26100.9818（WinBuild.160101.0800） |
| 主显示器 | 1920×1080，位于 (0,0)，96 DPI（100%） |
| 第二显示器 | 1920×1080，位于 (1920,0)，96 DPI（100%） |
| 第三显示器 | 2560×1600，位于 (3840,0)，144 DPI（150%） |
| 被测应用 | `target\debug\tuneunseal.exe`（0.3.0，窗口类 `Zed::Window`，客户区 1280×820） |
| 构建工具链 | 仓库现有 stable（`cargo test --workspace` 与 `cargo build -p tuneunseal-app` 均在 Windows 本机通过） |

## 问题与根因

- 基线现象：焦点位于顶栏“在线搜索”输入框时，微软拼音候选框出现在窗口/屏幕右下角，而不是输入光标下方，遮挡输入区域附近内容（基线截图见任务附件 `image.png`）。
- 应用侧根因：
  - `TextInput::bounds_for_range` 在 `last_layout` 为 `None`（编辑后清空）或 `last_layout.text` 为占位文本（内容为空）时返回 `None`，GPUI 无法向 Windows 提供光标矩形。
  - `TextArea::bounds_for_range` 在 `last_layouts` 为空时返回 `None`，且忽略 GPUI 传入的当前元素 `bounds`。
- 平台侧根因（GPUI 0.3.0 `gpui_platform_windows`）：
  - `WindowsWindow` 未实现 `text_input_state_changed`，焦点/选区/内容变化后不会重算 IME 位置。
  - 窗口移动、尺寸/DPI 变化后没有重新应用 IME 候选框/组合窗口坐标。
  - 仅处理 `WM_IME_STARTCOMPOSITION`，未响应 `WM_IME_REQUEST` / `IMR_QUERYCHARPOSITION`（现代输入法常用该查询获取光标位置）。
  - `update_ime_position` 仅把 `CFS_CANDIDATEPOS` 锚在元素原点加半行高，未使用光标矩形排除候选框覆盖区域。

## 修复摘要

- 应用侧：
  - `crates/tuneunseal-app/src/widgets/text_input.rs`：抽出 `single_line_bounds_for_range`，布局缺失或与当前内容不一致时回退到元素左边界；空内容时 `character_index_for_point` 返回 `Some(0)`。
  - `crates/tuneunseal-app/src/widgets/text_area.rs`：抽出 `multiline_bounds_for_range`，仅依赖内容、行高与传入的元素 `bounds`，在 `last_layouts` 为空或过期时仍可给出行首/行范围；编辑路径清空 `last_layouts`，空内容仅使用占位行。
- 平台侧兼容层：
  - `vendor/gpui_platform_windows` 为 `gpui_platform_windows` 0.3.0 的 Apache-2.0 衍生副本，根 `Cargo.toml` 通过 `exclude` 与 `[patch.crates-io]` 接入。
  - `src/events.rs`：
    - 新增 `WM_IME_REQUEST` 分发与 `IMR_QUERYCHARPOSITION` 处理，返回屏幕坐标光标点、行高与客户区文档矩形（带 `dwSize` 校验与未对齐读写）。
    - `retrieve_caret_position` 优先取组合串末尾，其次标记范围、选区活动端与选区范围，并以 `RECT` 传给 `ImmSetCompositionWindow`（`CFS_POINT`）与 `ImmSetCandidateWindow`（`CFS_EXCLUDE`，候选框不遮挡光标行）。
    - 窗口移动立即重定位；尺寸/DPI/显示变化与 `WM_SHOWWINDOW` 标记脏位并在下一帧绘制后重定位；组合/提交文本变化与 `text_input_state_changed` 标记脏位；释放 IMM 上下文后再进行下一帧定位。
  - `src/window.rs`：`WindowsWindowState` 新增 `ime_position_dirty`；实现 `PlatformWindow::text_input_state_changed`；`update_ime_position` 忽略零尺寸并复用矩形换算。
- 新增/更新文档：README 补充测试覆盖与 vendored 依赖说明；本文件记录验收。

## 自动化验证

| 命令 | 结果 |
| --- | --- |
| `cargo test --workspace` | 退出码 0；18 组测试 293 passed / 0 failed / 2 ignored（ignored 为既有 `real_device` 真实音频设备测试）；新增 `text_input` 3 项、`text_area` 4 项 IME 光标范围测试 |
| `cargo test --manifest-path vendor\gpui_platform_windows\Cargo.toml --lib ime_position_tests` | 退出码 0；5 passed（矩形换算/非零钳制、组合与候选窗口表单、组合尾端→标记范围→选区端点回退、屏幕坐标换算与溢出/倒置防护） |
| `cargo build -p tuneunseal-app` | 退出码 0；仅有仓库既有的 `tuneunseal-core` rustls ring provider 弃用警告 |
| `cargo clippy -p tuneunseal-app --tests` | 退出码 0；仅既有警告，无新增错误或本次改动文件告警 |

说明：vendored crate 全量测试中仅既有 `platform::tests::test_clipboard` 因外部剪贴板预期失败，与本次 IME 修改无关。

## 实机联调记录（锁定桌面下的 Win32 消息级验证）

验证方式：本机会话桌面处于锁定状态，无法把应用切到前台或人工操作微软拼音候选框（详见“限制与待人工确认”）。因此通过向运行中的 `tuneunseal.exe` 窗口直接发送 Win32 消息进行坐标级验证：

1. 焦点进入顶栏搜索输入框前，向窗口发送 `WM_IME_REQUEST`（`wParam=IMR_QUERYCHARPOSITION=0x0006`）返回 `0`（无输入焦点，不提供位置）。
2. 通过 `WM_LBUTTONDOWN`/`WM_LBUTTONUP` 点击搜索框后，同一查询返回 `1`，`pt=(595,119)`（客户区原点 `(320,102)` + 搜索框内光标水平偏移），`cLineHeight=24`，`rcDocument=(320,102,1600,922)`；不再落到窗口/屏幕右下角默认位置。
3. 再发送 `WM_CHAR` 输入 `a`、`b` 后，`pt` 随光标右移到 `(612,119)`，返回内容与布局位置同步。

### 窗口位置、最大化/还原、多显示器与 DPI 场景

以下均为修复后运行中窗口的 `IMR_QUERYCHARPOSITION` 实测返回值（`query=1` 表示提供有效位置）：

| 场景 | 窗口/DPI | 客户区原点 | 返回 `pt` | `cLineHeight` | `rcDocument` |
| --- | --- | --- | --- | --- | --- |
| 主屏初始位置 | win=(312,102 1296×828)，96 DPI | (320,102) | (612,119) | 24 | (320,102,1600,922) |
| 移动到主屏 (120,60) | win=(120,60 1296×828) | (128,60) | (420,77) | 24 | (128,60,1408,880) |
| 移动到第二屏 (2050,80) | win=(2050,80 1296×828) | (2058,80) | (2350,97) | 24 | (2058,80,3338,900) |
| 第二屏最大化 | client=(1920,0 1920×1032) | (1920,0) | (2212,17) | 24 | (1920,0,3840,1032) |
| 第二屏还原 | win=(2050,80 1296×828) | (2058,80) | (2350,97) | 24 | (2058,80,3338,900) |
| 移动到第三屏 150% 缩放 | dpi=144，win=(4000,100 1944×1242) | (4011,100) | (4448,126) | 36 | (4011,100,5933,1331) |
| 第三屏最大化 | dpi=144，win=(3829,-11 2582×1550) | (3840,0) | (4277,26) | 36 | (3840,0,6400,1528) |
| 第三屏还原 | dpi=144，win=(4000,100 1944×1242) | (4011,100) | (4448,126) | 36 | (4011,100,5933,1331) |
| 移回主屏 | dpi=96，win=(312,102 1296×828) | (320,102) | (612,119) | 24 | (320,102,1600,922) |

结论：窗口移动、最大化/还原、跨不同 DPI 显示器后，IME 查询返回的光标坐标随窗口原点与缩放比例正确变化，行高由 24 变为 36（150% 缩放），且 `rcDocument` 始终等于当前客户区屏幕矩形。

## 修复前后截图

- 修复前：任务附件 `image.png`（基线截图），候选列表位于窗口/屏幕右下角，与顶栏输入框分离。
- 修复后：由于会话桌面锁定，截屏只能得到锁屏或非前台画面，无法获取可信的候选框截图；本记录不提供伪造的修复后截图，待解锁桌面人工验收时补充。

## 限制与待人工确认

本次运行环境为锁定的 Windows 桌面：前台窗口是锁屏 `Windows.UI.Core.CoreWindow`，`SetForegroundWindow` 无法激活应用，跨进程 `ImmGetContext` 返回 `0`，因此无法在当前会话中：

1. 用真实键盘/微软拼音观察候选框实际渲染位置与是否遮挡输入内容；
2. 用真实输入法完成组合、选词、提交、取消以及复制/粘贴/剪切（PRODUCT-92）回归；
3. 获取修复后候选框的实机截图。

上述项目已整理为下面的手工验收清单，需在未锁定的 Windows 11 桌面上由验收人确认。

## 手工验收步骤（Microsoft Pinyin）

1. 在解锁的 Windows 11 桌面以 100% 缩放启动 `target\debug\tuneunseal.exe`；切换输入法为“微软拼音”。
2. 点击顶栏搜索框（空内容、显示占位文本），输入拼音（如 `nihao`），确认候选词框紧邻搜索框内光标下方/附近，不落在窗口或屏幕右下角，不遮挡搜索框文本；按空格/数字选词后文本正确上屏，按 `Esc` 取消组合后文本与光标状态正常。
3. 在搜索框内再输入 `ni`，使用左右方向键/点击移动组合串内光标，确认候选框位置随光标变化；移动窗口到主屏不同位置、最大化、还原，重复输入确认候选框跟随窗口与输入框。
4. 将窗口拖到 150% 缩放的第三屏，确认候选框位置与字号缩放正常；跨屏后点击搜索框继续输入、最大化/还原、移回主屏，再次确认位置。
5. 对多行输入场景（如歌词编辑文本域）：输入多行文本并点击第二行末尾输入拼音，确认候选框定位在对应行末尾；清空内容后重新输入，确认同样正常。
6. 回归 PRODUCT-92：在搜索框/文本域中验证组合输入、选词、提交、取消以及 `Ctrl+C`/`Ctrl+V`/`Ctrl+X` 选择与剪贴板操作正常。
7. 如可保留截图，补充修复后不同窗口位置、缩放/多显示器场景下的候选框截图到本记录。
