# TuneUnseal 第三方组件与许可声明（THIRD_PARTY_NOTICES）

> 本文件随 TuneUnseal 源码与分发包提供，列出第三方软件、参考/移植代码、图标与测试素材的来源、许可证与版权声明。TuneUnseal 自身以 **NO CLAUDE License 1.0（NCL-1.0，SPDX：`LicenseRef-NCL-1.0`）** 发布：Apache License 2.0 全文加 Part A（NO CLAUDE Rider，排除 Anthropic 及其关联方/系统），见仓库根 `LICENSE` 与 `NOTICE`。NCL-1.0 不是 Apache-2.0 单独许可；本文件所列第三方组件仍分别适用其各自许可证。
>

## 0. 生成基准

- 工作区版本：`0.7.1`（根 `Cargo.toml`）
- 锁定文件：`Cargo.lock`（SHA-256：`cfe8e09f777718832551e773ee3d5427f2212947af9900a4ac426bececa93d8b`）
- 第三方包总数：**784**（crates.io registry 包 783 个 + 本仓库 `vendor/gpui_platform_windows` 1 个）
- 生成方式：`python tools/generate_third_party_notices.py`（读取 `cargo metadata --format-version 1 --offline --locked`、本地 cargo registry 中的随包 LICENSE/NOTICE 文件，以及 SPDX 标准许可证文本）。请勿手工编辑本文件；依赖变化后重新生成并在 code review 中审阅 diff。

## 1. 许可证家族统计

下表按 `Cargo.toml` 的 SPDX 许可证表达式统计（一个包可能同时计入多个许可家族；“OR”表示可选择，“AND”表示同时适用）。表达式按 `Cargo.toml` 原文逐项列在附录 A。

| 许可证标识 | 涉及包数量 | 主要义务 / 说明 |
| --- | ---: | --- |
| MIT | 654 | 保留版权与许可声明；允许使用、复制、修改、合并、发布、分发、再许可及销售。 |
| Apache-2.0 | 561 | 保留版权、许可与 NOTICE 文本；修改文件需注明修改；附许可证副本。 |
| BSD-2-Clause | 7 | 保留版权声明与免责声明（源代码与二进制形式）。 |
| BSD-3-Clause | 13 | 保留版权声明与免责声明，且不得用权利人名义为衍生品背书。 |
| ISC | 7 | 保留版权与许可声明。 |
| MPL-2.0 | 17 | 文件级 copyleft：未修改文件可随作品分发；需附许可证并提供 MPL 源码获取方式；修改 MPL 文件须公开该文件源码。 |
| Unicode-3.0 | 23 | 保留 Unicode, Inc. 版权与许可声明。 |
| CDLA-Permissive-2.0 | 1 | 数据许可：保留声明，按许可条款使用、修改与共享。 |
| Zlib | 33 | 保留版权与许可声明；不得歪曲源码来源；修改版需注明。 |
| BSL-1.0 | 1 | 保留版权与许可声明；附带许可副本。 |
| CC0-1.0 | 3 | 公共领域贡献，无署名等强制义务；仍保留来源记录。 |
| Unlicense | 13 | 放弃著作权，无强制署名义务；仍保留来源记录。 |
| NCSA | 1 | 保留版权声明、许可条件与免责声明；不得使用机构名义背书。 |
| 0BSD | 1 | 零条款 BSD，无强制署名义务；仍保留来源记录。 |
| MIT-0 | 1 | MIT 零署名变体，无强制署名义务；仍保留来源记录。 |
| LGPL-2.1-or-later | 2 | 仅作为可选分支出现在 r-efi 的表达式中；本项目不选择该分支。 |
| GPL-2.0-only | 1 | 仅作为可选分支出现在 self_cell 的表达式中；本项目不选择该分支。 |
| LLVM-exception | 49 | Apache-2.0 的 LLVM 编译例外（49 个包声明）；适用 Apache-2.0 及例外条款，见第 5 节。 |

说明：`MIT OR Apache-2.0`、`MIT/Apache-2.0`、`Apache-2.0 OR MIT` 等写法等价，第三方包按其各自许可证表达式所列任选其一履行；对同时包含 Apache-2.0 的包，第 5 节附 Apache-2.0 全文。所有第三方包的许可证表达式均来自其 `Cargo.toml` 元数据，未发现缺失 `license` 字段的包。TuneUnseal 自身代码采用 NCL-1.0（见仓库根 `LICENSE`/`NOTICE`），不改变任何第三方组件的许可证。

## 2. 重点许可证与合规事项

### 2.1 MPL-2.0 组件（文件级 copyleft）

以下 **17** 个包声明 `MPL-2.0`。它们通过 crates.io registry 引入，由 `Cargo.lock` 固定版本与校验和；本仓库未修改其源文件（若未来 vendoring 或打补丁，必须在修改文件中注明修改并按 MPL-2.0 第 3.2 条公开修改文件源码）：

| # | crate | 版本 | 许可证表达式 | 仓库 / 来源 |
| ---: | --- | --- | --- | --- |
| 1 | `cbindgen` | 0.28.0 | `MPL-2.0` | https://github.com/mozilla/cbindgen |
| 2 | `dwrote` | 0.11.5 | `MPL-2.0` | https://github.com/servo/dwrote-rs |
| 3 | `option-ext` | 0.2.0 | `MPL-2.0` | https://github.com/soc/option-ext.git |
| 4 | `symphonia` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| 5 | `symphonia-bundle-flac` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| 6 | `symphonia-bundle-mp3` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| 7 | `symphonia-codec-aac` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| 8 | `symphonia-codec-alac` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| 9 | `symphonia-codec-pcm` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| 10 | `symphonia-codec-vorbis` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| 11 | `symphonia-core` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| 12 | `symphonia-format-isomp4` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| 13 | `symphonia-format-mkv` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| 14 | `symphonia-format-ogg` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| 15 | `symphonia-format-riff` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| 16 | `symphonia-metadata` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| 17 | `symphonia-utils-xiph` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |

**MPL-2.0 源码获取方式**：上述每个包对应版本的完整源码可从 crates.io 包页面（`https://crates.io/crates/<crate>/<version>`）下载 `.crate` 源码包，或在本仓库锁定版本上执行 `cargo vendor` 获取全部第三方源码。MPL-2.0 许可证全文见第 5 节。

### 2.2 含 GPL / LGPL 可选分支的组件（本项目选择宽松分支）

| crate | 版本 | 许可证表达式 | 本项目选择 |
| --- | --- | --- | --- |
| `r-efi` | 5.3.0 | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | 选择 **MIT** 分支（亦可选择 Apache-2.0）；不适用 LGPL-2.1-or-later |
| `r-efi` | 7.2.0 | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | 选择 **MIT** 分支（亦可选择 Apache-2.0）；不适用 LGPL-2.1-or-later |
| `self_cell` | 1.3.0 | `Apache-2.0 OR GPL-2.0-only` | 选择 **Apache-2.0** 分支；不适用 GPL-2.0-only |

说明：第 5 节仍附 LGPL-2.1-or-later 与 GPL-2.0-only 全文，仅因许可证表达式中出现相应标识而备查；本项目不选择、不主张适用该等分支。构建时不得启用将这些包切换到 GPL/LGPL 分支的特性或修改。

### 2.3 已移除的高风险依赖（历史阻断项已关闭）

- `unlock-music/cli` 与 `@jixun/kugou-crypto` 曾作为历史版本解密实现的参考来源（其许可证与再分发条件存在不确定性）。随 v0.6.0 公开版移除全部解密/专有容器处理能力，这两个项目及其衍生标识（含 `ncm2mp3` 等）已不再出现在 `Cargo.toml`、`Cargo.lock`、仓库源码、安装包或 SBOM 中；生成脚本会在 `Cargo.lock` 中检测到这些标识时直接失败（fail closed）。
- 本仓库只保留公开版本实际使用的第三方组件：`Cargo.lock` 锁定版本、`THIRD_PARTY_NOTICES.md` 随包分发、CycloneDX SBOM（`tuneunseal-sbom-<version>.cdx.json`）随发布资产提供，并由 CI 的 `cargo-deny` 许可证策略与 `--check` 门禁持续校验。

### 2.4 附带 NOTICE / 附加版权声明的组件

随包存在 NOTICE、THIRD-PARTY、COPYRIGHT、AUTHORS、PATENTS 或额外许可文件的包共 **37** 个；这些文件的完整文本汇总在附录 B（内容相同的文件合并列出）。涉及 Apache-2.0 §4(d) 的 NOTICE、BSD/ISC 的版权声明、第三方代码归属等，均随本文件一并保留：

| crate | 版本 | 随包附加文件 |
| --- | --- | --- |
| `atomic-waker` | 1.1.2 | `LICENSE-THIRD-PARTY` |
| `cfg_aliases` | 0.2.2 | `NOTICES.md` |
| `core-graphics` | 0.24.0 | `COPYRIGHT` |
| `core-text` | 21.0.0 | `COPYRIGHT` |
| `encoding_rs` | 0.8.44 | `COPYRIGHT`, `LICENSE-WHATWG` |
| `euclid` | 0.22.14 | `COPYRIGHT` |
| `futures-lite` | 2.7.0 | `LICENSE-THIRD-PARTY` |
| `linebender_resource_handle` | 0.1.1 | `AUTHORS` |
| `linux-raw-sys` | 0.12.1 | `COPYRIGHT` |
| `multiversion_no_op` | 1.0.0 | `COPYRIGHT` |
| `parking` | 2.2.1 | `LICENSE-THIRD-PARTY` |
| `r-efi` | 5.3.0 | `AUTHORS` |
| `r-efi` | 7.2.0 | `AUTHORS` |
| `rand` | 0.10.5 | `COPYRIGHT` |
| `rand` | 0.8.8 | `COPYRIGHT` |
| `rand` | 0.9.5 | `COPYRIGHT` |
| `rand_chacha` | 0.3.1 | `COPYRIGHT` |
| `rand_chacha` | 0.9.0 | `COPYRIGHT` |
| `rand_core` | 0.10.1 | `COPYRIGHT` |
| `rand_core` | 0.6.4 | `COPYRIGHT` |
| `rand_core` | 0.9.5 | `COPYRIGHT` |
| `rav1e` | 0.8.1 | `PATENTS` |
| `ring` | 0.17.14 | `LICENSE`, `LICENSE-BoringSSL`, `LICENSE-other-bits`, `third_party/fiat/LICENSE`, `src/polyfill/once_cell/LICENSE-APACHE`, `src/polyfill/once_cell/LICENSE-MIT` |
| `rustix` | 1.1.6 | `COPYRIGHT` |
| `rustix-linux-procfs` | 0.1.1 | `COPYRIGHT` |
| `security-framework` | 3.7.0 | `THIRD_PARTY` |
| `sha1_smol` | 1.0.1 | `AUTHORS` |
| `simd_helpers` | 0.1.1 | `THIRD_PARTY_NOTICES.md` |
| `simplecss` | 0.2.2 | `AUTHORS` |
| `svgtypes` | 0.16.2 | `AUTHORS` |
| `uds_windows` | 1.2.1 | `THIRDPARTYNOTICES` |
| `unicode-bidi` | 0.3.18 | `AUTHORS`, `COPYRIGHT` |
| `unicode-properties` | 0.1.3 | `COPYRIGHT` |
| `unicode-segmentation` | 1.14.0 | `COPYRIGHT` |
| `unicode-width` | 0.2.3 | `COPYRIGHT` |
| `utf8_iter` | 1.1.0 | `COPYRIGHT` |
| `utf_types` | 1.0.0 | `COPYRIGHT` |

特殊说明：

- `ring 0.17.14`（`Apache-2.0 AND ISC`）：同时包含 ISC 风格许可（`LICENSE-other-bits`）与 BoringSSL/Chromium 的 Apache-2.0/BSD-3-Clause 代码声明，以及 `third_party/fiat`、`src/polyfill/once_cell` 的附加许可；完整文本见附录 B。
- `encoding_rs 0.8.44`（`(Apache-2.0 OR MIT) AND BSD-3-Clause`）：编码表部分适用 WHATWG BSD-3-Clause 许可，版权声明为 `Copyright © WHATWG (Apple, Google, Mozilla, Microsoft).`，完整文本见附录 B 的 `LICENSE-WHATWG`；`encoding_rs` 自身代码适用 Apache-2.0 或 MIT。
- `webpki-root-certs 1.0.12`（`CDLA-Permissive-2.0`）：根证书数据适用 CDLA-Permissive-2.0，全文见第 5 节。
- `libfuzzer-sys 0.4.13`（`(MIT OR Apache-2.0) AND NCSA`）：随包仅附 Rust 包装层 LICENSE-APACHE/LICENSE-MIT；随包 `README.md` 声明 `libfuzzer/` 目录全部文件适用 NCSA（LLVM libFuzzer 运行时），NCSA 标准全文见第 5 节，版权人清单随包未附，以随包 README 与上游仓库为准。
- `Apache-2.0 WITH LLVM-exception`（5 个包：`cranelift-assembler-x64 0.139.1`、`cranelift-assembler-x64-meta 0.139.1`、`cranelift-bforest 0.139.1`、`cranelift-bitset 0.139.1`、`cranelift-codegen 0.139.1`、`cranelift-codegen-meta 0.139.1`、`cranelift-codegen-shared 0.139.1`、`cranelift-control 0.139.1`、`cranelift-entity 0.139.1`、`cranelift-frontend 0.139.1`、`cranelift-isle 0.139.1`、`cranelift-native 0.139.1`、`cranelift-srcgen 0.139.1`、`linux-raw-sys 0.12.1`、`pulley-interpreter 52.0.1`、`pulley-macros 52.0.1`、`regalloc2 0.15.4`、`rustix 1.1.6`、`rustix-linux-procfs 0.1.1`、`target-lexicon 0.13.6`、`wasi 0.11.1+wasi-snapshot-preview1`、`wasip2 1.0.4+wasi-0.2.12`、`wasm-encoder 0.264.0`、`wasm-metadata 0.264.0`、`wasmparser 0.264.0`、`wasmprinter 0.264.0`、`wasmtime 52.0.1`、`wasmtime-environ 52.0.1`、`wasmtime-internal-component-macro 52.0.1`、`wasmtime-internal-component-util 52.0.1`、`wasmtime-internal-core 52.0.1`、`wasmtime-internal-cranelift 52.0.1`、`wasmtime-internal-fiber 52.0.1`、`wasmtime-internal-jit-debug 52.0.1`、`wasmtime-internal-jit-icache-coherence 52.0.1`、`wasmtime-internal-unwinder 52.0.1`、`wasmtime-internal-versioned-export-macros 52.0.1`、`wasmtime-internal-wit-bindgen 52.0.1`、`wasmtime-wasi 52.0.1`、`wasmtime-wasi-io 52.0.1`、`wast 264.0.0`、`wast 35.0.2`、`wat 1.264.0`、`wiggle 52.0.1`、`wiggle-generate 52.0.1`、`wiggle-macro 52.0.1`、`wit-bindgen 0.57.1`、`wit-component 0.264.0`、`wit-parser 0.264.0`）：适用 Apache-2.0 并附加 LLVM 编译例外，例外条款见第 5 节末。
- `Unicode-3.0`（23 个包）：保留 Unicode, Inc. 的版权与许可声明，全文见第 5 节。

## 3. 移植、改写与参考的上游代码

以下上游项目并非全部以 crates.io 依赖形式引入，但本仓库源码对其示例或架构进行了参考、移植或改写。核实日期：**2026-12-29**。

| 上游项目 | 许可证及核实结论 | 涉及本仓库文件 | 使用方式与修改说明 |
| --- | --- | --- | --- |
| [GPUI](https://github.com/zed-industries/gpui) / gpui_platform_windows 0.3.0（Zed Industries） | **Apache-2.0**（已核实：`vendor/gpui_platform_windows/LICENSE-APACHE`，Copyright 2022 - 2025 Zed Industries, Inc.） | 本仓库 `vendor/gpui_platform_windows`（修改副本，源文件 `src/events.rs`、`src/window.rs` 等）；`crates/tuneunseal-app/src/widgets/text_input.rs`、`text_area.rs` | `vendor/gpui_platform_windows` 是上游 0.3.0 的修改副本：修补 Windows IME 候选框定位与字符位置查询（`ime_position_dirty`、`update_ime_position`、`character_index_for_point` 等），通过根 `Cargo.toml` 的 `[patch.crates-io]` 使用；修改记录见 `docs/windows11-ime-acceptance.md`。`text_input.rs` 改编自 GPUI 官方 `input` 示例（单行输入、选区、剪贴板、IME）；`text_area.rs` 在其基础上扩展为多行文本域并修复边界/布局问题。Apache-2.0 全文见第 5 节。 |

**待办（LCR-09）**：`vendor/gpui_platform_windows` 中被修改的源文件顶部尚无显著修改声明，建议按 Apache-2.0 §4(b) 在 `src/events.rs`、`src/window.rs` 等修改文件头补充“Modified by TuneUnseal on <date>: …”注释。

上述 Apache-2.0 项目的许可证全文见第 5 节；上游项目自己的版权声明（若有）应由上游 LICENSE 或源码头保留，本仓库未删除文件头署名注释。

## 4. 图标、应用图标、截图与测试夹具（AI 生成与脚本合成）

根据项目所有者确认，以下图标与素材均由 AI 生成，或由仓库内脚本合成/虚构生成，不含第三方受版权保护的素材、真实曲库数据或真实歌曲音频；因此不声明任何第三方许可证，也不纳入第三方许可清单。

| 类别 | 位置与数量 | 来源 / 现状 | 维护方式 |
| --- | --- | --- | --- |
| 界面 SVG 图标 | `crates/tuneunseal-app/assets/icons/*.svg`（46 个） | **AI 生成**（项目所有者确认）；不源自 Feather Icons、Lucide 或其他第三方图标库，无第三方归属 | 新增图标同样需为原创或 AI 生成，并在提交说明中记录；如未来引入第三方图标，须在此列明来源、作者、许可证并补充全文。 |
| 托盘与应用图标 | `crates/tuneunseal-app/assets/tray.ico`、`packaging/assets/tuneunseal.ico`、`tuneunseal.icns`、`packaging/assets/icons/<N>x<N>/tuneunseal.png` | **AI 生成**（项目所有者确认），由 `packaging/assets/generate-icons.py` 从项目自有图形派生，不产生新的第三方素材 | 派生脚本与源图随仓库维护。 |
| 界面截图 | `docs/design/*.png` 与 `docs/design/screenshots/*.png`（共 17 张） | **脚本合成的合成占位图**：由 `tools/generate_synthetic_assets.py` 生成，使用虚构界面元素与合成色块/波形，不含真实曲库、专辑封面、歌词或第三方内容 | 需要更新时重新运行生成脚本；合成图仅用于说明布局，不随三平台安装包分发。 |
| 测试音频 | `crates/tuneunseal-player/tests/fixtures/audio/*`（5 个：`beep.wav`、`beep3.ogg`、`music.flac`、`music.m4a`、`music.mp3`） | **脚本合成的合成音频**：由 `tools/generate_synthetic_assets.py` 生成正弦波/合成音色，标签为 `TuneUnseal`/虚构曲名，不含 Rodio 仓库音频或真实演奏录音 | 重新生成即可；不依赖外部网络或第三方音频授权。 |

**图标文件清单（AI 生成）**：

<details>
<summary>展开 46 个 SVG 文件</summary>

`check.svg`, `chevron-down.svg`, `chevron-left.svg`, `chevron-right.svg`, `chevron-up.svg`, `clock.svg`, `close.svg`, `cloud.svg`, `disc.svg`, `download.svg`, `edit.svg`, `folder.svg`, `heart-filled.svg`, `heart.svg`, `home.svg`, `lyrics.svg`, `mini-player.svg`, `moon.svg`, `music.svg`, `next.svg`, `online-search.svg`, `pause.svg`, `play-next.svg`, `play.svg`, `playlist.svg`, `plugin.svg`, `plus.svg`, `prev.svg`, `queue.svg`, `refresh.svg`, `repeat-one.svg`, `repeat.svg`, `search.svg`, `settings.svg`, `shield.svg`, `shuffle.svg`, `sidebar.svg`, `sliders.svg`, `spectrum.svg`, `sun.svg`, `trash.svg`, `volume-x.svg`, `volume.svg`, `window-maximize.svg`, `window-minimize.svg`, `window-restore.svg`

</details>

**截图文件清单（脚本合成占位图）**：

<details>
<summary>展开 17 个 PNG 文件</summary>

- `docs/design/app-screenshot-immersive.png`
- `docs/design/app-screenshot-lyrics.png`
- `docs/design/app-screenshot-mini.png`
- `docs/design/app-screenshot-playing.png`
- `docs/design/app-screenshot.png`
- `docs/design/screenshots/01-home-dark.png`
- `docs/design/screenshots/02-library-dark.png`
- `docs/design/screenshots/03-online-search-dark.png`
- `docs/design/screenshots/04-lyrics-drawer-dark.png`
- `docs/design/screenshots/05-immersive-lyrics-dark.png`
- `docs/design/screenshots/06-new-playlist-modal-dark.png`
- `docs/design/screenshots/07-mini-player-dark.png`
- `docs/design/screenshots/08-library-light.png`
- `docs/design/screenshots/09-settings-light.png`
- `docs/design/screenshots/10-settings-dark.png`
- `docs/design/screenshots/11-equalizer-dark.png`
- `docs/design/screenshots/12-home-collapsed-sidebar-dark.png`

</details>

说明：上述测试夹具与截图仅用于仓库内测试/文档记录，不被 `packaging/` 的 Windows、macOS、Linux 安装包脚本打入分发包；但仍随 Git 仓库公开，因此均使用合成/虚构内容。

## 5. 许可证全文

以下为第 1 节所列各许可证的标准全文（来源：SPDX License List，`https://spdx.org/licenses/`）。标准文本中的 `<year>`、`<copyright holders>`、`<owner>` 等占位符由各组件随包 LICENSE/COPYRIGHT 文件及附录 A/B 中保留的具体声明替代；具体组件适用哪一许可证以附录 A 的表达式为准。

### 5.1 MIT License（`MIT`；654 个包）

```text
MIT License

Copyright (c) <year> <copyright holders>

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the "Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the
following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial
portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT
LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO
EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE
USE OR OTHER DEALINGS IN THE SOFTWARE.
```

### 5.2 Apache License 2.0（`Apache-2.0`；561 个包）

```text
Apache License
Version 2.0, January 2004
http://www.apache.org/licenses/

TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

1. Definitions.

"License" shall mean the terms and conditions for use, reproduction, and distribution as defined by Sections 1 through 9 of this document.

"Licensor" shall mean the copyright owner or entity authorized by the copyright owner that is granting the License.

"Legal Entity" shall mean the union of the acting entity and all other entities that control, are controlled by, or are under common control with that entity. For the purposes of this definition, "control" means (i) the power, direct or indirect, to cause the direction or management of such entity, whether by contract or otherwise, or (ii) ownership of fifty percent (50%) or more of the outstanding shares, or (iii) beneficial ownership of such entity.

"You" (or "Your") shall mean an individual or Legal Entity exercising permissions granted by this License.

"Source" form shall mean the preferred form for making modifications, including but not limited to software source code, documentation source, and configuration files.

"Object" form shall mean any form resulting from mechanical transformation or translation of a Source form, including but not limited to compiled object code, generated documentation, and conversions to other media types.

"Work" shall mean the work of authorship, whether in Source or Object form, made available under the License, as indicated by a copyright notice that is included in or attached to the work (an example is provided in the Appendix below).

"Derivative Works" shall mean any work, whether in Source or Object form, that is based on (or derived from) the Work and for which the editorial revisions, annotations, elaborations, or other modifications represent, as a whole, an original work of authorship. For the purposes of this License, Derivative Works shall not include works that remain separable from, or merely link (or bind by name) to the interfaces of, the Work and Derivative Works thereof.

"Contribution" shall mean any work of authorship, including the original version of the Work and any modifications or additions to that Work or Derivative Works thereof, that is intentionally submitted to Licensor for inclusion in the Work by the copyright owner or by an individual or Legal Entity authorized to submit on behalf of the copyright owner. For the purposes of this definition, "submitted" means any form of electronic, verbal, or written communication sent to the Licensor or its representatives, including but not limited to communication on electronic mailing lists, source code control systems, and issue tracking systems that are managed by, or on behalf of, the Licensor for the purpose of discussing and improving the Work, but excluding communication that is conspicuously marked or otherwise designated in writing by the copyright owner as "Not a Contribution."

"Contributor" shall mean Licensor and any individual or Legal Entity on behalf of whom a Contribution has been received by Licensor and subsequently incorporated within the Work.

2. Grant of Copyright License. Subject to the terms and conditions of this License, each Contributor hereby grants to You a perpetual, worldwide, non-exclusive, no-charge, royalty-free, irrevocable copyright license to reproduce, prepare Derivative Works of, publicly display, publicly perform, sublicense, and distribute the Work and such Derivative Works in Source or Object form.

3. Grant of Patent License. Subject to the terms and conditions of this License, each Contributor hereby grants to You a perpetual, worldwide, non-exclusive, no-charge, royalty-free, irrevocable (except as stated in this section) patent license to make, have made, use, offer to sell, sell, import, and otherwise transfer the Work, where such license applies only to those patent claims licensable by such Contributor that are necessarily infringed by their Contribution(s) alone or by combination of their Contribution(s) with the Work to which such Contribution(s) was submitted. If You institute patent litigation against any entity (including a cross-claim or counterclaim in a lawsuit) alleging that the Work or a Contribution incorporated within the Work constitutes direct or contributory patent infringement, then any patent licenses granted to You under this License for that Work shall terminate as of the date such litigation is filed.

4. Redistribution. You may reproduce and distribute copies of the Work or Derivative Works thereof in any medium, with or without modifications, and in Source or Object form, provided that You meet the following conditions:

     (a) You must give any other recipients of the Work or Derivative Works a copy of this License; and

     (b) You must cause any modified files to carry prominent notices stating that You changed the files; and

     (c) You must retain, in the Source form of any Derivative Works that You distribute, all copyright, patent, trademark, and attribution notices from the Source form of the Work, excluding those notices that do not pertain to any part of the Derivative Works; and

     (d) If the Work includes a "NOTICE" text file as part of its distribution, then any Derivative Works that You distribute must include a readable copy of the attribution notices contained within such NOTICE file, excluding those notices that do not pertain to any part of the Derivative Works, in at least one of the following places: within a NOTICE text file distributed as part of the Derivative Works; within the Source form or documentation, if provided along with the Derivative Works; or, within a display generated by the Derivative Works, if and wherever such third-party notices normally appear. The contents of the NOTICE file are for informational purposes only and do not modify the License. You may add Your own attribution notices within Derivative Works that You distribute, alongside or as an addendum to the NOTICE text from the Work, provided that such additional attribution notices cannot be construed as modifying the License.

     You may add Your own copyright statement to Your modifications and may provide additional or different license terms and conditions for use, reproduction, or distribution of Your modifications, or for any such Derivative Works as a whole, provided Your use, reproduction, and distribution of the Work otherwise complies with the conditions stated in this License.

5. Submission of Contributions. Unless You explicitly state otherwise, any Contribution intentionally submitted for inclusion in the Work by You to the Licensor shall be under the terms and conditions of this License, without any additional terms or conditions. Notwithstanding the above, nothing herein shall supersede or modify the terms of any separate license agreement you may have executed with Licensor regarding such Contributions.

6. Trademarks. This License does not grant permission to use the trade names, trademarks, service marks, or product names of the Licensor, except as required for reasonable and customary use in describing the origin of the Work and reproducing the content of the NOTICE file.

7. Disclaimer of Warranty. Unless required by applicable law or agreed to in writing, Licensor provides the Work (and each Contributor provides its Contributions) on an "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied, including, without limitation, any warranties or conditions of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A PARTICULAR PURPOSE. You are solely responsible for determining the appropriateness of using or redistributing the Work and assume any risks associated with Your exercise of permissions under this License.

8. Limitation of Liability. In no event and under no legal theory, whether in tort (including negligence), contract, or otherwise, unless required by applicable law (such as deliberate and grossly negligent acts) or agreed to in writing, shall any Contributor be liable to You for damages, including any direct, indirect, special, incidental, or consequential damages of any character arising as a result of this License or out of the use or inability to use the Work (including but not limited to damages for loss of goodwill, work stoppage, computer failure or malfunction, or any and all other commercial damages or losses), even if such Contributor has been advised of the possibility of such damages.

9. Accepting Warranty or Additional Liability. While redistributing the Work or Derivative Works thereof, You may choose to offer, and charge a fee for, acceptance of support, warranty, indemnity, or other liability obligations and/or rights consistent with this License. However, in accepting such obligations, You may act only on Your own behalf and on Your sole responsibility, not on behalf of any other Contributor, and only if You agree to indemnify, defend, and hold each Contributor harmless for any liability incurred by, or claims asserted against, such Contributor by reason of your accepting any such warranty or additional liability.

END OF TERMS AND CONDITIONS

APPENDIX: How to apply the Apache License to your work.

To apply the Apache License to your work, attach the following boilerplate notice, with the fields enclosed by brackets "[]" replaced with your own identifying information. (Don't include the brackets!)  The text should be enclosed in the appropriate comment syntax for the file format. We also recommend that a file or class name and description of purpose be included on the same "printed page" as the copyright notice for easier identification within third-party archives.

Copyright [yyyy] [name of copyright owner]

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.
```

### 5.3 BSD 2-Clause License（`BSD-2-Clause`；7 个包）

```text
Copyright (c) <year> <owner> 

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### 5.4 BSD 3-Clause License（`BSD-3-Clause`；13 个包）

```text
Copyright (c) <year> <owner>. 

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### 5.5 ISC License（`ISC`；7 个包）

```text
ISC License

Copyright <year> <owner> 

Permission to use, copy, modify, and/or distribute this software for any purpose with or without fee is hereby granted, provided that the above copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
```

### 5.6 Mozilla Public License 2.0（`MPL-2.0`；17 个包）

```text
Mozilla Public License Version 2.0
==================================

1. Definitions
--------------

1.1. "Contributor"
    means each individual or legal entity that creates, contributes to
    the creation of, or owns Covered Software.

1.2. "Contributor Version"
    means the combination of the Contributions of others (if any) used
    by a Contributor and that particular Contributor's Contribution.

1.3. "Contribution"
    means Covered Software of a particular Contributor.

1.4. "Covered Software"
    means Source Code Form to which the initial Contributor has attached
    the notice in Exhibit A, the Executable Form of such Source Code
    Form, and Modifications of such Source Code Form, in each case
    including portions thereof.

1.5. "Incompatible With Secondary Licenses"
    means

    (a) that the initial Contributor has attached the notice described
        in Exhibit B to the Covered Software; or

    (b) that the Covered Software was made available under the terms of
        version 1.1 or earlier of the License, but not also under the
        terms of a Secondary License.

1.6. "Executable Form"
    means any form of the work other than Source Code Form.

1.7. "Larger Work"
    means a work that combines Covered Software with other material, in 
    a separate file or files, that is not Covered Software.

1.8. "License"
    means this document.

1.9. "Licensable"
    means having the right to grant, to the maximum extent possible,
    whether at the time of the initial grant or subsequently, any and
    all of the rights conveyed by this License.

1.10. "Modifications"
    means any of the following:

    (a) any file in Source Code Form that results from an addition to,
        deletion from, or modification of the contents of Covered
        Software; or

    (b) any new file in Source Code Form that contains any Covered
        Software.

1.11. "Patent Claims" of a Contributor
    means any patent claim(s), including without limitation, method,
    process, and apparatus claims, in any patent Licensable by such
    Contributor that would be infringed, but for the grant of the
    License, by the making, using, selling, offering for sale, having
    made, import, or transfer of either its Contributions or its
    Contributor Version.

1.12. "Secondary License"
    means either the GNU General Public License, Version 2.0, the GNU
    Lesser General Public License, Version 2.1, the GNU Affero General
    Public License, Version 3.0, or any later versions of those
    licenses.

1.13. "Source Code Form"
    means the form of the work preferred for making modifications.

1.14. "You" (or "Your")
    means an individual or a legal entity exercising rights under this
    License. For legal entities, "You" includes any entity that
    controls, is controlled by, or is under common control with You. For
    purposes of this definition, "control" means (a) the power, direct
    or indirect, to cause the direction or management of such entity,
    whether by contract or otherwise, or (b) ownership of more than
    fifty percent (50%) of the outstanding shares or beneficial
    ownership of such entity.

2. License Grants and Conditions
--------------------------------

2.1. Grants

Each Contributor hereby grants You a world-wide, royalty-free,
non-exclusive license:

(a) under intellectual property rights (other than patent or trademark)
    Licensable by such Contributor to use, reproduce, make available,
    modify, display, perform, distribute, and otherwise exploit its
    Contributions, either on an unmodified basis, with Modifications, or
    as part of a Larger Work; and

(b) under Patent Claims of such Contributor to make, use, sell, offer
    for sale, have made, import, and otherwise transfer either its
    Contributions or its Contributor Version.

2.2. Effective Date

The licenses granted in Section 2.1 with respect to any Contribution
become effective for each Contribution on the date the Contributor first
distributes such Contribution.

2.3. Limitations on Grant Scope

The licenses granted in this Section 2 are the only rights granted under
this License. No additional rights or licenses will be implied from the
distribution or licensing of Covered Software under this License.
Notwithstanding Section 2.1(b) above, no patent license is granted by a
Contributor:

(a) for any code that a Contributor has removed from Covered Software;
    or

(b) for infringements caused by: (i) Your and any other third party's
    modifications of Covered Software, or (ii) the combination of its
    Contributions with other software (except as part of its Contributor
    Version); or

(c) under Patent Claims infringed by Covered Software in the absence of
    its Contributions.

This License does not grant any rights in the trademarks, service marks,
or logos of any Contributor (except as may be necessary to comply with
the notice requirements in Section 3.4).

2.4. Subsequent Licenses

No Contributor makes additional grants as a result of Your choice to
distribute the Covered Software under a subsequent version of this
License (see Section 10.2) or under the terms of a Secondary License (if
permitted under the terms of Section 3.3).

2.5. Representation

Each Contributor represents that the Contributor believes its
Contributions are its original creation(s) or it has sufficient rights
to grant the rights to its Contributions conveyed by this License.

2.6. Fair Use

This License is not intended to limit any rights You have under
applicable copyright doctrines of fair use, fair dealing, or other
equivalents.

2.7. Conditions

Sections 3.1, 3.2, 3.3, and 3.4 are conditions of the licenses granted
in Section 2.1.

3. Responsibilities
-------------------

3.1. Distribution of Source Form

All distribution of Covered Software in Source Code Form, including any
Modifications that You create or to which You contribute, must be under
the terms of this License. You must inform recipients that the Source
Code Form of the Covered Software is governed by the terms of this
License, and how they can obtain a copy of this License. You may not
attempt to alter or restrict the recipients' rights in the Source Code
Form.

3.2. Distribution of Executable Form

If You distribute Covered Software in Executable Form then:

(a) such Covered Software must also be made available in Source Code
    Form, as described in Section 3.1, and You must inform recipients of
    the Executable Form how they can obtain a copy of such Source Code
    Form by reasonable means in a timely manner, at a charge no more
    than the cost of distribution to the recipient; and

(b) You may distribute such Executable Form under the terms of this
    License, or sublicense it under different terms, provided that the
    license for the Executable Form does not attempt to limit or alter
    the recipients' rights in the Source Code Form under this License.

3.3. Distribution of a Larger Work

You may create and distribute a Larger Work under terms of Your choice,
provided that You also comply with the requirements of this License for
the Covered Software. If the Larger Work is a combination of Covered
Software with a work governed by one or more Secondary Licenses, and the
Covered Software is not Incompatible With Secondary Licenses, this
License permits You to additionally distribute such Covered Software
under the terms of such Secondary License(s), so that the recipient of
the Larger Work may, at their option, further distribute the Covered
Software under the terms of either this License or such Secondary
License(s).

3.4. Notices

You may not remove or alter the substance of any license notices
(including copyright notices, patent notices, disclaimers of warranty,
or limitations of liability) contained within the Source Code Form of
the Covered Software, except that You may alter any license notices to
the extent required to remedy known factual inaccuracies.

3.5. Application of Additional Terms

You may choose to offer, and to charge a fee for, warranty, support,
indemnity or liability obligations to one or more recipients of Covered
Software. However, You may do so only on Your own behalf, and not on
behalf of any Contributor. You must make it absolutely clear that any
such warranty, support, indemnity, or liability obligation is offered by
You alone, and You hereby agree to indemnify every Contributor for any
liability incurred by such Contributor as a result of warranty, support,
indemnity or liability terms You offer. You may include additional
disclaimers of warranty and limitations of liability specific to any
jurisdiction.

4. Inability to Comply Due to Statute or Regulation
---------------------------------------------------

If it is impossible for You to comply with any of the terms of this
License with respect to some or all of the Covered Software due to
statute, judicial order, or regulation then You must: (a) comply with
the terms of this License to the maximum extent possible; and (b)
describe the limitations and the code they affect. Such description must
be placed in a text file included with all distributions of the Covered
Software under this License. Except to the extent prohibited by statute
or regulation, such description must be sufficiently detailed for a
recipient of ordinary skill to be able to understand it.

5. Termination
--------------

5.1. The rights granted under this License will terminate automatically
if You fail to comply with any of its terms. However, if You become
compliant, then the rights granted under this License from a particular
Contributor are reinstated (a) provisionally, unless and until such
Contributor explicitly and finally terminates Your grants, and (b) on an
ongoing basis, if such Contributor fails to notify You of the
non-compliance by some reasonable means prior to 60 days after You have
come back into compliance. Moreover, Your grants from a particular
Contributor are reinstated on an ongoing basis if such Contributor
notifies You of the non-compliance by some reasonable means, this is the
first time You have received notice of non-compliance with this License
from such Contributor, and You become compliant prior to 30 days after
Your receipt of the notice.

5.2. If You initiate litigation against any entity by asserting a patent
infringement claim (excluding declaratory judgment actions,
counter-claims, and cross-claims) alleging that a Contributor Version
directly or indirectly infringes any patent, then the rights granted to
You by any and all Contributors for the Covered Software under Section
2.1 of this License shall terminate.

5.3. In the event of termination under Sections 5.1 or 5.2 above, all
end user license agreements (excluding distributors and resellers) which
have been validly granted by You or Your distributors under this License
prior to termination shall survive termination.

************************************************************************
*                                                                      *
*  6. Disclaimer of Warranty                                           *
*  -------------------------                                           *
*                                                                      *
*  Covered Software is provided under this License on an "as is"       *
*  basis, without warranty of any kind, either expressed, implied, or  *
*  statutory, including, without limitation, warranties that the       *
*  Covered Software is free of defects, merchantable, fit for a        *
*  particular purpose or non-infringing. The entire risk as to the     *
*  quality and performance of the Covered Software is with You.        *
*  Should any Covered Software prove defective in any respect, You     *
*  (not any Contributor) assume the cost of any necessary servicing,   *
*  repair, or correction. This disclaimer of warranty constitutes an   *
*  essential part of this License. No use of any Covered Software is   *
*  authorized under this License except under this disclaimer.         *
*                                                                      *
************************************************************************

************************************************************************
*                                                                      *
*  7. Limitation of Liability                                          *
*  --------------------------                                          *
*                                                                      *
*  Under no circumstances and under no legal theory, whether tort      *
*  (including negligence), contract, or otherwise, shall any           *
*  Contributor, or anyone who distributes Covered Software as          *
*  permitted above, be liable to You for any direct, indirect,         *
*  special, incidental, or consequential damages of any character      *
*  including, without limitation, damages for lost profits, loss of    *
*  goodwill, work stoppage, computer failure or malfunction, or any    *
*  and all other commercial damages or losses, even if such party      *
*  shall have been informed of the possibility of such damages. This   *
*  limitation of liability shall not apply to liability for death or   *
*  personal injury resulting from such party's negligence to the       *
*  extent applicable law prohibits such limitation. Some               *
*  jurisdictions do not allow the exclusion or limitation of           *
*  incidental or consequential damages, so this exclusion and          *
*  limitation may not apply to You.                                    *
*                                                                      *
************************************************************************

8. Litigation
-------------

Any litigation relating to this License may be brought only in the
courts of a jurisdiction where the defendant maintains its principal
place of business and such litigation shall be governed by laws of that
jurisdiction, without reference to its conflict-of-law provisions.
Nothing in this Section shall prevent a party's ability to bring
cross-claims or counter-claims.

9. Miscellaneous
----------------

This License represents the complete agreement concerning the subject
matter hereof. If any provision of this License is held to be
unenforceable, such provision shall be reformed only to the extent
necessary to make it enforceable. Any law or regulation which provides
that the language of a contract shall be construed against the drafter
shall not be used to construe this License against a Contributor.

10. Versions of the License
---------------------------

10.1. New Versions

Mozilla Foundation is the license steward. Except as provided in Section
10.3, no one other than the license steward has the right to modify or
publish new versions of this License. Each version will be given a
distinguishing version number.

10.2. Effect of New Versions

You may distribute the Covered Software under the terms of the version
of the License under which You originally received the Covered Software,
or under the terms of any subsequent version published by the license
steward.

10.3. Modified Versions

If you create software not governed by this License, and you want to
create a new license for such software, you may create and use a
modified version of this License if you rename the license and remove
any references to the name of the license steward (except to note that
such modified license differs from this License).

10.4. Distributing Source Code Form that is Incompatible With Secondary
Licenses

If You choose to distribute Source Code Form that is Incompatible With
Secondary Licenses under the terms of this version of the License, the
notice described in Exhibit B of this License must be attached.

Exhibit A - Source Code Form License Notice
-------------------------------------------

  This Source Code Form is subject to the terms of the Mozilla Public
  License, v. 2.0. If a copy of the MPL was not distributed with this
  file, You can obtain one at https://mozilla.org/MPL/2.0/.

If it is not possible or desirable to put the notice in a particular
file, then You may include the notice in a location (such as a LICENSE
file in a relevant directory) where a recipient would be likely to look
for such a notice.

You may add additional accurate notices of copyright ownership.

Exhibit B - "Incompatible With Secondary Licenses" Notice
---------------------------------------------------------

  This Source Code Form is "Incompatible With Secondary Licenses", as
  defined by the Mozilla Public License, v. 2.0.
```

### 5.7 Unicode License V3（`Unicode-3.0`；23 个包）

```text
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 1991-2023 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.
```

### 5.8 Community Data License Agreement - Permissive - Version 2.0（`CDLA-Permissive-2.0`；1 个包）

```text
Community Data License Agreement - Permissive - Version 2.0

This is the Community Data License Agreement - Permissive, Version 2.0 (the "agreement"). Data Provider(s) and Data Recipient(s) agree as follows:

1. Provision of the Data

1.1. A Data Recipient may use, modify, and share the Data made available by Data Provider(s) under this agreement if that Data Recipient follows the terms of this agreement.

1.2. This agreement does not impose any restriction on a Data Recipient's use, modification, or sharing of any portions of the Data that are in the public domain or that may be used, modified, or shared under any other legal exception or limitation.

2. Conditions for Sharing Data

2.1. A Data Recipient may share Data, with or without modifications, so long as the Data Recipient makes available the text of this agreement with the shared Data.

3. No Restrictions on Results

3.1. This agreement does not impose any restriction or obligations with respect to the use, modification, or sharing of Results.

4. No Warranty; Limitation of Liability

4.1. All Data Recipients receive the Data subject to the following terms:

THE DATA IS PROVIDED ON AN "AS IS" BASIS, WITHOUT REPRESENTATIONS, WARRANTIES OR CONDITIONS OF ANY KIND, EITHER EXPRESS OR IMPLIED INCLUDING, WITHOUT LIMITATION, ANY WARRANTIES OR CONDITIONS OF TITLE, NON-INFRINGEMENT, MERCHANTABILITY OR FITNESS FOR A PARTICULAR PURPOSE.

NO DATA PROVIDER SHALL HAVE ANY LIABILITY FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING WITHOUT LIMITATION LOST PROFITS), HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE DATA OR RESULTS, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGES.

5. Definitions

5.1. "Data" means the material received by a Data Recipient under this agreement.

5.2. "Data Provider" means any person who is the source of Data provided under this agreement and in reliance on a Data Recipient's agreement to its terms.

5.3. "Data Recipient" means any person who receives Data directly or indirectly from a Data Provider and agrees to the terms of this agreement.

5.4. "Results" means any outcome obtained by computational analysis of Data, including for example machine learning models and models' insights.
```

### 5.9 zlib License（`Zlib`；33 个包）

```text
zlib License

This software is provided 'as-is', without any express or implied warranty.  In no event will the authors be held liable for any damages arising from the use of this software.

Permission is granted to anyone to use this software for any purpose, including commercial applications, and to alter it and redistribute it freely, subject to the following restrictions:

     1. The origin of this software must not be misrepresented; you must not claim that you wrote the original software. If you use this software in a product, an acknowledgment in the product documentation would be appreciated but is not required.

     2. Altered source versions must be plainly marked as such, and must not be misrepresented as being the original software.

     3. This notice may not be removed or altered from any source distribution.
```

### 5.10 Boost Software License 1.0（`BSL-1.0`；1 个包）

```text
Boost Software License - Version 1.0 - August 17th, 2003

Permission is hereby granted, free of charge, to any person or organization obtaining a copy of the software and accompanying documentation covered by this license (the "Software") to use, reproduce, display, distribute, execute, and transmit the Software, and to prepare derivative works of the Software, and to permit third-parties to whom the Software is furnished to do so, all subject to the following:

The copyright notices in the Software and this entire statement, including the above license grant, this restriction and the following disclaimer, must be included in all copies of the Software, in whole or in part, and all derivative works of the Software, unless such copies or derivative works are solely in the form of machine-executable object code generated by a source language processor.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE, TITLE AND NON-INFRINGEMENT. IN NO EVENT SHALL THE COPYRIGHT HOLDERS OR ANYONE DISTRIBUTING THE SOFTWARE BE LIABLE FOR ANY DAMAGES OR OTHER LIABILITY, WHETHER IN CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

### 5.11 Creative Commons Legal Code CC0 1.0 Universal（`CC0-1.0`；3 个包）

```text
Creative Commons Legal Code

CC0 1.0 Universal

    CREATIVE COMMONS CORPORATION IS NOT A LAW FIRM AND DOES NOT PROVIDE
    LEGAL SERVICES. DISTRIBUTION OF THIS DOCUMENT DOES NOT CREATE AN
    ATTORNEY-CLIENT RELATIONSHIP. CREATIVE COMMONS PROVIDES THIS
    INFORMATION ON AN "AS-IS" BASIS. CREATIVE COMMONS MAKES NO WARRANTIES
    REGARDING THE USE OF THIS DOCUMENT OR THE INFORMATION OR WORKS
    PROVIDED HEREUNDER, AND DISCLAIMS LIABILITY FOR DAMAGES RESULTING FROM
    THE USE OF THIS DOCUMENT OR THE INFORMATION OR WORKS PROVIDED
    HEREUNDER.

Statement of Purpose

The laws of most jurisdictions throughout the world automatically confer
exclusive Copyright and Related Rights (defined below) upon the creator
and subsequent owner(s) (each and all, an "owner") of an original work of
authorship and/or a database (each, a "Work").

Certain owners wish to permanently relinquish those rights to a Work for
the purpose of contributing to a commons of creative, cultural and
scientific works ("Commons") that the public can reliably and without fear
of later claims of infringement build upon, modify, incorporate in other
works, reuse and redistribute as freely as possible in any form whatsoever
and for any purposes, including without limitation commercial purposes.
These owners may contribute to the Commons to promote the ideal of a free
culture and the further production of creative, cultural and scientific
works, or to gain reputation or greater distribution for their Work in
part through the use and efforts of others.

For these and/or other purposes and motivations, and without any
expectation of additional consideration or compensation, the person
associating CC0 with a Work (the "Affirmer"), to the extent that he or she
is an owner of Copyright and Related Rights in the Work, voluntarily
elects to apply CC0 to the Work and publicly distribute the Work under its
terms, with knowledge of his or her Copyright and Related Rights in the
Work and the meaning and intended legal effect of CC0 on those rights.

1. Copyright and Related Rights. A Work made available under CC0 may be
protected by copyright and related or neighboring rights ("Copyright and
Related Rights"). Copyright and Related Rights include, but are not
limited to, the following:

  i. the right to reproduce, adapt, distribute, perform, display,
     communicate, and translate a Work;
 ii. moral rights retained by the original author(s) and/or performer(s);
iii. publicity and privacy rights pertaining to a person's image or
     likeness depicted in a Work;
 iv. rights protecting against unfair competition in regards to a Work,
     subject to the limitations in paragraph 4(a), below;
  v. rights protecting the extraction, dissemination, use and reuse of data
     in a Work;
 vi. database rights (such as those arising under Directive 96/9/EC of the
     European Parliament and of the Council of 11 March 1996 on the legal
     protection of databases, and under any national implementation
     thereof, including any amended or successor version of such
     directive); and
vii. other similar, equivalent or corresponding rights throughout the
     world based on applicable law or treaty, and any national
     implementations thereof.

2. Waiver. To the greatest extent permitted by, but not in contravention
of, applicable law, Affirmer hereby overtly, fully, permanently,
irrevocably and unconditionally waives, abandons, and surrenders all of
Affirmer's Copyright and Related Rights and associated claims and causes
of action, whether now known or unknown (including existing as well as
future claims and causes of action), in the Work (i) in all territories
worldwide, (ii) for the maximum duration provided by applicable law or
treaty (including future time extensions), (iii) in any current or future
medium and for any number of copies, and (iv) for any purpose whatsoever,
including without limitation commercial, advertising or promotional
purposes (the "Waiver"). Affirmer makes the Waiver for the benefit of each
member of the public at large and to the detriment of Affirmer's heirs and
successors, fully intending that such Waiver shall not be subject to
revocation, rescission, cancellation, termination, or any other legal or
equitable action to disrupt the quiet enjoyment of the Work by the public
as contemplated by Affirmer's express Statement of Purpose.

3. Public License Fallback. Should any part of the Waiver for any reason
be judged legally invalid or ineffective under applicable law, then the
Waiver shall be preserved to the maximum extent permitted taking into
account Affirmer's express Statement of Purpose. In addition, to the
extent the Waiver is so judged Affirmer hereby grants to each affected
person a royalty-free, non transferable, non sublicensable, non exclusive,
irrevocable and unconditional license to exercise Affirmer's Copyright and
Related Rights in the Work (i) in all territories worldwide, (ii) for the
maximum duration provided by applicable law or treaty (including future
time extensions), (iii) in any current or future medium and for any number
of copies, and (iv) for any purpose whatsoever, including without
limitation commercial, advertising or promotional purposes (the
"License"). The License shall be deemed effective as of the date CC0 was
applied by Affirmer to the Work. Should any part of the License for any
reason be judged legally invalid or ineffective under applicable law, such
partial invalidity or ineffectiveness shall not invalidate the remainder
of the License, and in such case Affirmer hereby affirms that he or she
will not (i) exercise any of his or her remaining Copyright and Related
Rights in the Work or (ii) assert any associated claims and causes of
action with respect to the Work, in either case contrary to Affirmer's
express Statement of Purpose.

4. Limitations and Disclaimers.

 a. No trademark or patent rights held by Affirmer are waived, abandoned,
    surrendered, licensed or otherwise affected by this document.
 b. Affirmer offers the Work as-is and makes no representations or
    warranties of any kind concerning the Work, express, implied,
    statutory or otherwise, including without limitation warranties of
    title, merchantability, fitness for a particular purpose, non
    infringement, or the absence of latent or other defects, accuracy, or
    the present or absence of errors, whether or not discoverable, all to
    the greatest extent permissible under applicable law.
 c. Affirmer disclaims responsibility for clearing rights of other persons
    that may apply to the Work or any use thereof, including without
    limitation any person's Copyright and Related Rights in the Work.
    Further, Affirmer disclaims responsibility for obtaining any necessary
    consents, permissions or other rights required for any use of the
    Work.
 d. Affirmer understands and acknowledges that Creative Commons is not a
    party to this document and has no duty or obligation with respect to
    this CC0 or use of the Work.
```

### 5.12 The Unlicense（`Unlicense`；13 个包）

```text
This is free and unencumbered software released into the public domain.

Anyone is free to copy, modify, publish, use, compile, sell, or distribute this software, either in source code form or as a compiled binary, for any purpose, commercial or non-commercial, and by any means.

In jurisdictions that recognize copyright laws, the author or authors of this software dedicate any and all copyright interest in the software to the public domain. We make this dedication for the benefit of the public at large and to the detriment of our heirs and
successors. We intend this dedication to be an overt act of relinquishment in perpetuity of all present and future rights to this software under copyright law.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

For more information, please refer to <http://unlicense.org/>
```

### 5.13 University of Illinois/NCSA Open Source License（`NCSA`；1 个包）

```text
University of Illinois/NCSA Open Source License

Copyright (c) <Year> <Owner Organization Name>. All rights reserved.

Developed by: <Name of Development Group> <Name of Institution> <URL for Development Group/Institution>

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal with the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

     * Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimers.

     * Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimers in the documentation and/or other materials provided with the distribution.

     * Neither the names of <Name of Development Group, Name of Institution>, nor the names of its contributors may be used to endorse or promote products derived from this Software without specific prior written permission.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE CONTRIBUTORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS WITH THE SOFTWARE.
```

### 5.14 BSD Zero Clause License（`0BSD`；1 个包）

```text
Copyright (C) YEAR by AUTHOR EMAIL

Permission to use, copy, modify, and/or distribute this software for any purpose with or without fee is hereby granted.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
```

### 5.15 MIT No Attribution（`MIT-0`；1 个包）

```text
MIT No Attribution

Copyright <YEAR> <COPYRIGHT HOLDER>

Permission is hereby granted, free of charge, to any person obtaining a copy of this
software and associated documentation files (the "Software"), to deal in the Software
without restriction, including without limitation the rights to use, copy, modify,
merge, publish, distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,
INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

### 5.16 GNU Lesser General Public License v2.1 or later（`LGPL-2.1-or-later`；2 个包）

> 备注：该许可仅因 `r-efi` / `self_cell` 的许可证表达式含可选分支而列示；本项目在第 2.2 节已选择宽松分支，不适用本许可。

```text
GNU LESSER GENERAL PUBLIC LICENSE

Version 2.1, February 1999

Copyright (C) 1991, 1999 Free Software Foundation, Inc.
51 Franklin Street, Fifth Floor, Boston, MA  02110-1301  USA

Everyone is permitted to copy and distribute verbatim copies of this license document, but changing it is not allowed.

[This is the first released version of the Lesser GPL.  It also counts as the successor of the GNU Library Public License, version 2, hence the version number 2.1.]

Preamble

The licenses for most software are designed to take away your freedom to share and change it. By contrast, the GNU General Public Licenses are intended to guarantee your freedom to share and change free software--to make sure the software is free for all its users.

This license, the Lesser General Public License, applies to some specially designated software packages--typically libraries--of the Free Software Foundation and other authors who decide to use it. You can use it too, but we suggest you first think carefully about whether this license or the ordinary General Public License is the better strategy to use in any particular case, based on the explanations below.

When we speak of free software, we are referring to freedom of use, not price. Our General Public Licenses are designed to make sure that you have the freedom to distribute copies of free software (and charge for this service if you wish); that you receive source code or can get it if you want it; that you can change the software and use pieces of it in new free programs; and that you are informed that you can do these things.

To protect your rights, we need to make restrictions that forbid distributors to deny you these rights or to ask you to surrender these rights. These restrictions translate to certain responsibilities for you if you distribute copies of the library or if you modify it.

For example, if you distribute copies of the library, whether gratis or for a fee, you must give the recipients all the rights that we gave you. You must make sure that they, too, receive or can get the source code. If you link other code with the library, you must provide complete object files to the recipients, so that they can relink them with the library after making changes to the library and recompiling it. And you must show them these terms so they know their rights.

We protect your rights with a two-step method: (1) we copyright the library, and (2) we offer you this license, which gives you legal permission to copy, distribute and/or modify the library.

To protect each distributor, we want to make it very clear that there is no warranty for the free library. Also, if the library is modified by someone else and passed on, the recipients should know that what they have is not the original version, so that the original author's reputation will not be affected by problems that might be introduced by others.

Finally, software patents pose a constant threat to the existence of any free program. We wish to make sure that a company cannot effectively restrict the users of a free program by obtaining a restrictive license from a patent holder. Therefore, we insist that any patent license obtained for a version of the library must be consistent with the full freedom of use specified in this license.

Most GNU software, including some libraries, is covered by the ordinary GNU General Public License. This license, the GNU Lesser General Public License, applies to certain designated libraries, and is quite different from the ordinary General Public License. We use this license for certain libraries in order to permit linking those libraries into non-free programs.

When a program is linked with a library, whether statically or using a shared library, the combination of the two is legally speaking a combined work, a derivative of the original library. The ordinary General Public License therefore permits such linking only if the entire combination fits its criteria of freedom. The Lesser General Public License permits more lax criteria for linking other code with the library.

We call this license the "Lesser" General Public License because it does Less to protect the user's freedom than the ordinary General Public License. It also provides other free software developers Less of an advantage over competing non-free programs. These disadvantages are the reason we use the ordinary General Public License for many libraries. However, the Lesser license provides advantages in certain special circumstances.

For example, on rare occasions, there may be a special need to encourage the widest possible use of a certain library, so that it becomes a de-facto standard. To achieve this, non-free programs must be allowed to use the library. A more frequent case is that a free library does the same job as widely used non-free libraries. In this case, there is little to gain by limiting the free library to free software only, so we use the Lesser General Public License.

In other cases, permission to use a particular library in non-free programs enables a greater number of people to use a large body of free software. For example, permission to use the GNU C Library in non-free programs enables many more people to use the whole GNU operating system, as well as its variant, the GNU/Linux operating system.

Although the Lesser General Public License is Less protective of the users' freedom, it does ensure that the user of a program that is linked with the Library has the freedom and the wherewithal to run that program using a modified version of the Library.

The precise terms and conditions for copying, distribution and modification follow. Pay close attention to the difference between a "work based on the library" and a "work that uses the library". The former contains code derived from the library, whereas the latter must be combined with the library in order to run.

GNU LESSER GENERAL PUBLIC LICENSE
TERMS AND CONDITIONS FOR COPYING, DISTRIBUTION AND MODIFICATION

0. This License Agreement applies to any software library or other program which contains a notice placed by the copyright holder or other authorized party saying it may be distributed under the terms of this Lesser General Public License (also called "this License"). Each licensee is addressed as "you".

A "library" means a collection of software functions and/or data prepared so as to be conveniently linked with application programs (which use some of those functions and data) to form executables.

The "Library", below, refers to any such software library or work which has been distributed under these terms. A "work based on the Library" means either the Library or any derivative work under copyright law: that is to say, a work containing the Library or a portion of it, either verbatim or with modifications and/or translated straightforwardly into another language. (Hereinafter, translation is included without limitation in the term "modification".)

"Source code" for a work means the preferred form of the work for making modifications to it. For a library, complete source code means all the source code for all modules it contains, plus any associated interface definition files, plus the scripts used to control compilation and installation of the library.

Activities other than copying, distribution and modification are not covered by this License; they are outside its scope. The act of running a program using the Library is not restricted, and output from such a program is covered only if its contents constitute a work based on the Library (independent of the use of the Library in a tool for writing it). Whether that is true depends on what the Library does and what the program that uses the Library does.

1. You may copy and distribute verbatim copies of the Library's complete source code as you receive it, in any medium, provided that you conspicuously and appropriately publish on each copy an appropriate copyright notice and disclaimer of warranty; keep intact all the notices that refer to this License and to the absence of any warranty; and distribute a copy of this License along with the Library.

You may charge a fee for the physical act of transferring a copy, and you may at your option offer warranty protection in exchange for a fee.

2. You may modify your copy or copies of the Library or any portion of it, thus forming a work based on the Library, and copy and distribute such modifications or work under the terms of Section 1 above, provided that you also meet all of these conditions:

     a) The modified work must itself be a software library.

     b) You must cause the files modified to carry prominent notices stating that you changed the files and the date of any change.

     c) You must cause the whole of the work to be licensed at no charge to all third parties under the terms of this License.

     d) If a facility in the modified Library refers to a function or a table of data to be supplied by an application program that uses the facility, other than as an argument passed when the facility is invoked, then you must make a good faith effort to ensure that, in the event an application does not supply such function or table, the facility still operates, and performs whatever part of its purpose remains meaningful.

(For example, a function in a library to compute square roots has a purpose that is entirely well-defined independent of the application. Therefore, Subsection 2d requires that any application-supplied function or table used by this function must be optional: if the application does not supply it, the square root function must still compute square roots.)

These requirements apply to the modified work as a whole. If identifiable sections of that work are not derived from the Library, and can be reasonably considered independent and separate works in themselves, then this License, and its terms, do not apply to those sections when you distribute them as separate works. But when you distribute the same sections as part of a whole which is a work based on the Library, the distribution of the whole must be on the terms of this License, whose permissions for other licensees extend to the entire whole, and thus to each and every part regardless of who wrote it.

Thus, it is not the intent of this section to claim rights or contest your rights to work written entirely by you; rather, the intent is to exercise the right to control the distribution of derivative or collective works based on the Library.

In addition, mere aggregation of another work not based on the Library with the Library (or with a work based on the Library) on a volume of a storage or distribution medium does not bring the other work under the scope of this License.

3. You may opt to apply the terms of the ordinary GNU General Public License instead of this License to a given copy of the Library. To do this, you must alter all the notices that refer to this License, so that they refer to the ordinary GNU General Public License, version 2, instead of to this License. (If a newer version than version 2 of the ordinary GNU General Public License has appeared, then you can specify that version instead if you wish.) Do not make any other change in these notices.

Once this change is made in a given copy, it is irreversible for that copy, so the ordinary GNU General Public License applies to all subsequent copies and derivative works made from that copy.

This option is useful when you wish to copy part of the code of the Library into a program that is not a library.

4. You may copy and distribute the Library (or a portion or derivative of it, under Section 2) in object code or executable form under the terms of Sections 1 and 2 above provided that you accompany it with the complete corresponding machine-readable source code, which must be distributed under the terms of Sections 1 and 2 above on a medium customarily used for software interchange.

If distribution of object code is made by offering access to copy from a designated place, then offering equivalent access to copy the source code from the same place satisfies the requirement to distribute the source code, even though third parties are not compelled to copy the source along with the object code.

5. A program that contains no derivative of any portion of the Library, but is designed to work with the Library by being compiled or linked with it, is called a "work that uses the Library". Such a work, in isolation, is not a derivative work of the Library, and therefore falls outside the scope of this License.

However, linking a "work that uses the Library" with the Library creates an executable that is a derivative of the Library (because it contains portions of the Library), rather than a "work that uses the library". The executable is therefore covered by this License. Section 6 states terms for distribution of such executables.

When a "work that uses the Library" uses material from a header file that is part of the Library, the object code for the work may be a derivative work of the Library even though the source code is not. Whether this is true is especially significant if the work can be linked without the Library, or if the work is itself a library. The threshold for this to be true is not precisely defined by law.

If such an object file uses only numerical parameters, data structure layouts and accessors, and small macros and small inline functions (ten lines or less in length), then the use of the object file is unrestricted, regardless of whether it is legally a derivative work. (Executables containing this object code plus portions of the Library will still fall under Section 6.)

Otherwise, if the work is a derivative of the Library, you may distribute the object code for the work under the terms of Section 6. Any executables containing that work also fall under Section 6, whether or not they are linked directly with the Library itself.

6. As an exception to the Sections above, you may also combine or link a "work that uses the Library" with the Library to produce a work containing portions of the Library, and distribute that work under terms of your choice, provided that the terms permit modification of the work for the customer's own use and reverse engineering for debugging such modifications.

You must give prominent notice with each copy of the work that the Library is used in it and that the Library and its use are covered by this License. You must supply a copy of this License. If the work during execution displays copyright notices, you must include the copyright notice for the Library among them, as well as a reference directing the user to the copy of this License. Also, you must do one of these things:

     a) Accompany the work with the complete corresponding machine-readable source code for the Library including whatever changes were used in the work (which must be distributed under Sections 1 and 2 above); and, if the work is an executable linked with the Library, with the complete machine-readable "work that uses the Library", as object code and/or source code, so that the user can modify the Library and then relink to produce a modified executable containing the modified Library. (It is understood that the user who changes the contents of definitions files in the Library will not necessarily be able to recompile the application to use the modified definitions.)

     b) Use a suitable shared library mechanism for linking with the Library. A suitable mechanism is one that (1) uses at run time a copy of the library already present on the user's computer system, rather than copying library functions into the executable, and (2) will operate properly with a modified version of the library, if the user installs one, as long as the modified version is interface-compatible with the version that the work was made with.

     c) Accompany the work with a written offer, valid for at least three years, to give the same user the materials specified in Subsection 6a, above, for a charge no more than the cost of performing this distribution.

     d) If distribution of the work is made by offering access to copy from a designated place, offer equivalent access to copy the above specified materials from the same place.

     e) Verify that the user has already received a copy of these materials or that you have already sent this user a copy.

For an executable, the required form of the "work that uses the Library" must include any data and utility programs needed for reproducing the executable from it. However, as a special exception, the materials to be distributed need not include anything that is normally distributed (in either source or binary form) with the major components (compiler, kernel, and so on) of the operating system on which the executable runs, unless that component itself accompanies the executable.

It may happen that this requirement contradicts the license restrictions of other proprietary libraries that do not normally accompany the operating system. Such a contradiction means you cannot use both them and the Library together in an executable that you distribute.

7. You may place library facilities that are a work based on the Library side-by-side in a single library together with other library facilities not covered by this License, and distribute such a combined library, provided that the separate distribution of the work based on the Library and of the other library facilities is otherwise permitted, and provided that you do these two things:

     a) Accompany the combined library with a copy of the same work based on the Library, uncombined with any other library facilities. This must be distributed under the terms of the Sections above.

     b) Give prominent notice with the combined library of the fact that part of it is a work based on the Library, and explaining where to find the accompanying uncombined form of the same work.

8. You may not copy, modify, sublicense, link with, or distribute the Library except as expressly provided under this License. Any attempt otherwise to copy, modify, sublicense, link with, or distribute the Library is void, and will automatically terminate your rights under this License. However, parties who have received copies, or rights, from you under this License will not have their licenses terminated so long as such parties remain in full compliance.

9. You are not required to accept this License, since you have not signed it. However, nothing else grants you permission to modify or distribute the Library or its derivative works. These actions are prohibited by law if you do not accept this License. Therefore, by modifying or distributing the Library (or any work based on the Library), you indicate your acceptance of this License to do so, and all its terms and conditions for copying, distributing or modifying the Library or works based on it.

10. Each time you redistribute the Library (or any work based on the Library), the recipient automatically receives a license from the original licensor to copy, distribute, link with or modify the Library subject to these terms and conditions. You may not impose any further restrictions on the recipients' exercise of the rights granted herein. You are not responsible for enforcing compliance by third parties with this License.

11. If, as a consequence of a court judgment or allegation of patent infringement or for any other reason (not limited to patent issues), conditions are imposed on you (whether by court order, agreement or otherwise) that contradict the conditions of this License, they do not excuse you from the conditions of this License. If you cannot distribute so as to satisfy simultaneously your obligations under this License and any other pertinent obligations, then as a consequence you may not distribute the Library at all. For example, if a patent license would not permit royalty-free redistribution of the Library by all those who receive copies directly or indirectly through you, then the only way you could satisfy both it and this License would be to refrain entirely from distribution of the Library.

If any portion of this section is held invalid or unenforceable under any particular circumstance, the balance of the section is intended to apply, and the section as a whole is intended to apply in other circumstances.

It is not the purpose of this section to induce you to infringe any patents or other property right claims or to contest validity of any such claims; this section has the sole purpose of protecting the integrity of the free software distribution system which is implemented by public license practices. Many people have made generous contributions to the wide range of software distributed through that system in reliance on consistent application of that system; it is up to the author/donor to decide if he or she is willing to distribute software through any other system and a licensee cannot impose that choice.

This section is intended to make thoroughly clear what is believed to be a consequence of the rest of this License.

12. If the distribution and/or use of the Library is restricted in certain countries either by patents or by copyrighted interfaces, the original copyright holder who places the Library under this License may add an explicit geographical distribution limitation excluding those countries, so that distribution is permitted only in or among countries not thus excluded. In such case, this License incorporates the limitation as if written in the body of this License.

13. The Free Software Foundation may publish revised and/or new versions of the Lesser General Public License from time to time. Such new versions will be similar in spirit to the present version, but may differ in detail to address new problems or concerns.

Each version is given a distinguishing version number. If the Library specifies a version number of this License which applies to it and "any later version", you have the option of following the terms and conditions either of that version or of any later version published by the Free Software Foundation. If the Library does not specify a license version number, you may choose any version ever published by the Free Software Foundation.

14. If you wish to incorporate parts of the Library into other free programs whose distribution conditions are incompatible with these, write to the author to ask for permission. For software which is copyrighted by the Free Software Foundation, write to the Free Software Foundation; we sometimes make exceptions for this. Our decision will be guided by the two goals of preserving the free status of all derivatives of our free software and of promoting the sharing and reuse of software generally.

NO WARRANTY

15. BECAUSE THE LIBRARY IS LICENSED FREE OF CHARGE, THERE IS NO WARRANTY FOR THE LIBRARY, TO THE EXTENT PERMITTED BY APPLICABLE LAW. EXCEPT WHEN OTHERWISE STATED IN WRITING THE COPYRIGHT HOLDERS AND/OR OTHER PARTIES PROVIDE THE LIBRARY "AS IS" WITHOUT WARRANTY OF ANY KIND, EITHER EXPRESSED OR IMPLIED, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE. THE ENTIRE RISK AS TO THE QUALITY AND PERFORMANCE OF THE LIBRARY IS WITH YOU. SHOULD THE LIBRARY PROVE DEFECTIVE, YOU ASSUME THE COST OF ALL NECESSARY SERVICING, REPAIR OR CORRECTION.

16. IN NO EVENT UNLESS REQUIRED BY APPLICABLE LAW OR AGREED TO IN WRITING WILL ANY COPYRIGHT HOLDER, OR ANY OTHER PARTY WHO MAY MODIFY AND/OR REDISTRIBUTE THE LIBRARY AS PERMITTED ABOVE, BE LIABLE TO YOU FOR DAMAGES, INCLUDING ANY GENERAL, SPECIAL, INCIDENTAL OR CONSEQUENTIAL DAMAGES ARISING OUT OF THE USE OR INABILITY TO USE THE LIBRARY (INCLUDING BUT NOT LIMITED TO LOSS OF DATA OR DATA BEING RENDERED INACCURATE OR LOSSES SUSTAINED BY YOU OR THIRD PARTIES OR A FAILURE OF THE LIBRARY TO OPERATE WITH ANY OTHER SOFTWARE), EVEN IF SUCH HOLDER OR OTHER PARTY HAS BEEN ADVISED OF THE POSSIBILITY OF SUCH DAMAGES.

END OF TERMS AND CONDITIONS

How to Apply These Terms to Your New Libraries

If you develop a new library, and you want it to be of the greatest possible use to the public, we recommend making it free software that everyone can redistribute and change. You can do so by permitting redistribution under these terms (or, alternatively, under the terms of the ordinary General Public License).

To apply these terms, attach the following notices to the library. It is safest to attach them to the start of each source file to most effectively convey the exclusion of warranty; and each file should have at least the "copyright" line and a pointer to where the full notice is found.

     one line to give the library's name and an idea of what it does.
     Copyright (C) year  name of author

     This library is free software; you can redistribute it and/or modify it under the terms of the GNU Lesser General Public License as published by the Free Software Foundation; either version 2.1 of the License, or (at your option) any later version.

     This library is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the GNU Lesser General Public License for more details.

     You should have received a copy of the GNU Lesser General Public License along with this library; if not, write to the Free Software Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston, MA  02110-1301  USA Also add information on how to contact you by electronic and paper mail.

You should also get your employer (if you work as a programmer) or your school, if any, to sign a "copyright disclaimer" for the library, if necessary. Here is a sample; alter the names:

Yoyodyne, Inc., hereby disclaims all copyright interest in
the library `Frob' (a library for tweaking knobs) written
by James Random Hacker.

signature of Ty Coon, 1 April 1990
Ty Coon, President of Vice
That's all there is to it!
```

### 5.17 GNU General Public License v2.0 only（`GPL-2.0-only`；1 个包）

> 备注：该许可仅因 `r-efi` / `self_cell` 的许可证表达式含可选分支而列示；本项目在第 2.2 节已选择宽松分支，不适用本许可。

```text
GNU GENERAL PUBLIC LICENSE
Version 2, June 1991

Copyright (C) 1989, 1991 Free Software Foundation, Inc.
51 Franklin Street, Fifth Floor, Boston, MA  02110-1301, USA

Everyone is permitted to copy and distribute verbatim copies of this license document, but changing it is not allowed.

Preamble

The licenses for most software are designed to take away your freedom to share and change it. By contrast, the GNU General Public License is intended to guarantee your freedom to share and change free software--to make sure the software is free for all its users. This General Public License applies to most of the Free Software Foundation's software and to any other program whose authors commit to using it. (Some other Free Software Foundation software is covered by the GNU Lesser General Public License instead.) You can apply it to your programs, too.

When we speak of free software, we are referring to freedom, not price. Our General Public Licenses are designed to make sure that you have the freedom to distribute copies of free software (and charge for this service if you wish), that you receive source code or can get it if you want it, that you can change the software or use pieces of it in new free programs; and that you know you can do these things.

To protect your rights, we need to make restrictions that forbid anyone to deny you these rights or to ask you to surrender the rights. These restrictions translate to certain responsibilities for you if you distribute copies of the software, or if you modify it.

For example, if you distribute copies of such a program, whether gratis or for a fee, you must give the recipients all the rights that you have. You must make sure that they, too, receive or can get the source code. And you must show them these terms so they know their rights.

We protect your rights with two steps: (1) copyright the software, and (2) offer you this license which gives you legal permission to copy, distribute and/or modify the software.

Also, for each author's protection and ours, we want to make certain that everyone understands that there is no warranty for this free software. If the software is modified by someone else and passed on, we want its recipients to know that what they have is not the original, so that any problems introduced by others will not reflect on the original authors' reputations.

Finally, any free program is threatened constantly by software patents. We wish to avoid the danger that redistributors of a free program will individually obtain patent licenses, in effect making the program proprietary. To prevent this, we have made it clear that any patent must be licensed for everyone's free use or not licensed at all.

The precise terms and conditions for copying, distribution and modification follow.

TERMS AND CONDITIONS FOR COPYING, DISTRIBUTION AND MODIFICATION

0. This License applies to any program or other work which contains a notice placed by the copyright holder saying it may be distributed under the terms of this General Public License. The "Program", below, refers to any such program or work, and a "work based on the Program" means either the Program or any derivative work under copyright law: that is to say, a work containing the Program or a portion of it, either verbatim or with modifications and/or translated into another language. (Hereinafter, translation is included without limitation in the term "modification".) Each licensee is addressed as "you".

Activities other than copying, distribution and modification are not covered by this License; they are outside its scope. The act of running the Program is not restricted, and the output from the Program is covered only if its contents constitute a work based on the Program (independent of having been made by running the Program). Whether that is true depends on what the Program does.

1. You may copy and distribute verbatim copies of the Program's source code as you receive it, in any medium, provided that you conspicuously and appropriately publish on each copy an appropriate copyright notice and disclaimer of warranty; keep intact all the notices that refer to this License and to the absence of any warranty; and give any other recipients of the Program a copy of this License along with the Program.

You may charge a fee for the physical act of transferring a copy, and you may at your option offer warranty protection in exchange for a fee.

2. You may modify your copy or copies of the Program or any portion of it, thus forming a work based on the Program, and copy and distribute such modifications or work under the terms of Section 1 above, provided that you also meet all of these conditions:

     a) You must cause the modified files to carry prominent notices stating that you changed the files and the date of any change.

     b) You must cause any work that you distribute or publish, that in whole or in part contains or is derived from the Program or any part thereof, to be licensed as a whole at no charge to all third parties under the terms of this License.

     c) If the modified program normally reads commands interactively when run, you must cause it, when started running for such interactive use in the most ordinary way, to print or display an announcement including an appropriate copyright notice and a notice that there is no warranty (or else, saying that you provide a warranty) and that users may redistribute the program under these conditions, and telling the user how to view a copy of this License. (Exception: if the Program itself is interactive but does not normally print such an announcement, your work based on the Program is not required to print an announcement.)

These requirements apply to the modified work as a whole. If identifiable sections of that work are not derived from the Program, and can be reasonably considered independent and separate works in themselves, then this License, and its terms, do not apply to those sections when you distribute them as separate works. But when you distribute the same sections as part of a whole which is a work based on the Program, the distribution of the whole must be on the terms of this License, whose permissions for other licensees extend to the entire whole, and thus to each and every part regardless of who wrote it.

Thus, it is not the intent of this section to claim rights or contest your rights to work written entirely by you; rather, the intent is to exercise the right to control the distribution of derivative or collective works based on the Program.

In addition, mere aggregation of another work not based on the Program with the Program (or with a work based on the Program) on a volume of a storage or distribution medium does not bring the other work under the scope of this License.

3. You may copy and distribute the Program (or a work based on it, under Section 2) in object code or executable form under the terms of Sections 1 and 2 above provided that you also do one of the following:

     a) Accompany it with the complete corresponding machine-readable source code, which must be distributed under the terms of Sections 1 and 2 above on a medium customarily used for software interchange; or,

     b) Accompany it with a written offer, valid for at least three years, to give any third party, for a charge no more than your cost of physically performing source distribution, a complete machine-readable copy of the corresponding source code, to be distributed under the terms of Sections 1 and 2 above on a medium customarily used for software interchange; or,

     c) Accompany it with the information you received as to the offer to distribute corresponding source code. (This alternative is allowed only for noncommercial distribution and only if you received the program in object code or executable form with such an offer, in accord with Subsection b above.)

The source code for a work means the preferred form of the work for making modifications to it. For an executable work, complete source code means all the source code for all modules it contains, plus any associated interface definition files, plus the scripts used to control compilation and installation of the executable. However, as a special exception, the source code distributed need not include anything that is normally distributed (in either source or binary form) with the major components (compiler, kernel, and so on) of the operating system on which the executable runs, unless that component itself accompanies the executable.

If distribution of executable or object code is made by offering access to copy from a designated place, then offering equivalent access to copy the source code from the same place counts as distribution of the source code, even though third parties are not compelled to copy the source along with the object code.

4. You may not copy, modify, sublicense, or distribute the Program except as expressly provided under this License. Any attempt otherwise to copy, modify, sublicense or distribute the Program is void, and will automatically terminate your rights under this License. However, parties who have received copies, or rights, from you under this License will not have their licenses terminated so long as such parties remain in full compliance.

5. You are not required to accept this License, since you have not signed it. However, nothing else grants you permission to modify or distribute the Program or its derivative works. These actions are prohibited by law if you do not accept this License. Therefore, by modifying or distributing the Program (or any work based on the Program), you indicate your acceptance of this License to do so, and all its terms and conditions for copying, distributing or modifying the Program or works based on it.

6. Each time you redistribute the Program (or any work based on the Program), the recipient automatically receives a license from the original licensor to copy, distribute or modify the Program subject to these terms and conditions. You may not impose any further restrictions on the recipients' exercise of the rights granted herein. You are not responsible for enforcing compliance by third parties to this License.

7. If, as a consequence of a court judgment or allegation of patent infringement or for any other reason (not limited to patent issues), conditions are imposed on you (whether by court order, agreement or otherwise) that contradict the conditions of this License, they do not excuse you from the conditions of this License. If you cannot distribute so as to satisfy simultaneously your obligations under this License and any other pertinent obligations, then as a consequence you may not distribute the Program at all. For example, if a patent license would not permit royalty-free redistribution of the Program by all those who receive copies directly or indirectly through you, then the only way you could satisfy both it and this License would be to refrain entirely from distribution of the Program.

If any portion of this section is held invalid or unenforceable under any particular circumstance, the balance of the section is intended to apply and the section as a whole is intended to apply in other circumstances.

It is not the purpose of this section to induce you to infringe any patents or other property right claims or to contest validity of any such claims; this section has the sole purpose of protecting the integrity of the free software distribution system, which is implemented by public license practices. Many people have made generous contributions to the wide range of software distributed through that system in reliance on consistent application of that system; it is up to the author/donor to decide if he or she is willing to distribute software through any other system and a licensee cannot impose that choice.

This section is intended to make thoroughly clear what is believed to be a consequence of the rest of this License.

8. If the distribution and/or use of the Program is restricted in certain countries either by patents or by copyrighted interfaces, the original copyright holder who places the Program under this License may add an explicit geographical distribution limitation excluding those countries, so that distribution is permitted only in or among countries not thus excluded. In such case, this License incorporates the limitation as if written in the body of this License.

9. The Free Software Foundation may publish revised and/or new versions of the General Public License from time to time. Such new versions will be similar in spirit to the present version, but may differ in detail to address new problems or concerns.

Each version is given a distinguishing version number. If the Program specifies a version number of this License which applies to it and "any later version", you have the option of following the terms and conditions either of that version or of any later version published by the Free Software Foundation. If the Program does not specify a version number of this License, you may choose any version ever published by the Free Software Foundation.

10. If you wish to incorporate parts of the Program into other free programs whose distribution conditions are different, write to the author to ask for permission. For software which is copyrighted by the Free Software Foundation, write to the Free Software Foundation; we sometimes make exceptions for this. Our decision will be guided by the two goals of preserving the free status of all derivatives of our free software and of promoting the sharing and reuse of software generally.

NO WARRANTY

11. BECAUSE THE PROGRAM IS LICENSED FREE OF CHARGE, THERE IS NO WARRANTY FOR THE PROGRAM, TO THE EXTENT PERMITTED BY APPLICABLE LAW. EXCEPT WHEN OTHERWISE STATED IN WRITING THE COPYRIGHT HOLDERS AND/OR OTHER PARTIES PROVIDE THE PROGRAM "AS IS" WITHOUT WARRANTY OF ANY KIND, EITHER EXPRESSED OR IMPLIED, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE. THE ENTIRE RISK AS TO THE QUALITY AND PERFORMANCE OF THE PROGRAM IS WITH YOU. SHOULD THE PROGRAM PROVE DEFECTIVE, YOU ASSUME THE COST OF ALL NECESSARY SERVICING, REPAIR OR CORRECTION.

12. IN NO EVENT UNLESS REQUIRED BY APPLICABLE LAW OR AGREED TO IN WRITING WILL ANY COPYRIGHT HOLDER, OR ANY OTHER PARTY WHO MAY MODIFY AND/OR REDISTRIBUTE THE PROGRAM AS PERMITTED ABOVE, BE LIABLE TO YOU FOR DAMAGES, INCLUDING ANY GENERAL, SPECIAL, INCIDENTAL OR CONSEQUENTIAL DAMAGES ARISING OUT OF THE USE OR INABILITY TO USE THE PROGRAM (INCLUDING BUT NOT LIMITED TO LOSS OF DATA OR DATA BEING RENDERED INACCURATE OR LOSSES SUSTAINED BY YOU OR THIRD PARTIES OR A FAILURE OF THE PROGRAM TO OPERATE WITH ANY OTHER PROGRAMS), EVEN IF SUCH HOLDER OR OTHER PARTY HAS BEEN ADVISED OF THE POSSIBILITY OF SUCH DAMAGES.

END OF TERMS AND CONDITIONS

How to Apply These Terms to Your New Programs

If you develop a new program, and you want it to be of the greatest possible use to the public, the best way to achieve this is to make it free software which everyone can redistribute and change under these terms.

To do so, attach the following notices to the program. It is safest to attach them to the start of each source file to most effectively convey the exclusion of warranty; and each file should have at least the "copyright" line and a pointer to where the full notice is found.

     one line to give the program's name and an idea of what it does. Copyright (C) yyyy name of author

     This program is free software; you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation; either version 2 of the License, or (at your option) any later version.

     This program is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General Public License for more details.

     You should have received a copy of the GNU General Public License along with this program; if not, write to the Free Software Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston, MA 02110-1301, USA. Also add information on how to contact you by electronic and paper mail.

If the program is interactive, make it output a short notice like this when it starts in an interactive mode:

     Gnomovision version 69, Copyright (C) year name of author Gnomovision comes with ABSOLUTELY NO WARRANTY; for details type `show w'. This is free software, and you are welcome to redistribute it under certain conditions; type `show c' for details.

The hypothetical commands `show w' and `show c' should show the appropriate parts of the General Public License. Of course, the commands you use may be called something other than `show w' and `show c'; they could even be mouse-clicks or menu items--whatever suits your program.

You should also get your employer (if you work as a programmer) or your school, if any, to sign a "copyright disclaimer" for the program, if necessary. Here is a sample; alter the names:

     Yoyodyne, Inc., hereby disclaims all copyright interest in the program `Gnomovision' (which makes passes at compilers) written by James Hacker.

signature of Ty Coon, 1 April 1989 Ty Coon, President of Vice
```

### 5.18 LLVM Exceptions to the Apache 2.0 License（`Apache-2.0 WITH LLVM-exception`；49 个包）

适用包：`cranelift-assembler-x64 0.139.1`、`cranelift-assembler-x64-meta 0.139.1`、`cranelift-bforest 0.139.1`、`cranelift-bitset 0.139.1`、`cranelift-codegen 0.139.1`、`cranelift-codegen-meta 0.139.1`、`cranelift-codegen-shared 0.139.1`、`cranelift-control 0.139.1`、`cranelift-entity 0.139.1`、`cranelift-frontend 0.139.1`、`cranelift-isle 0.139.1`、`cranelift-native 0.139.1`、`cranelift-srcgen 0.139.1`、`linux-raw-sys 0.12.1`、`pulley-interpreter 52.0.1`、`pulley-macros 52.0.1`、`regalloc2 0.15.4`、`rustix 1.1.6`、`rustix-linux-procfs 0.1.1`、`target-lexicon 0.13.6`、`wasi 0.11.1+wasi-snapshot-preview1`、`wasip2 1.0.4+wasi-0.2.12`、`wasm-encoder 0.264.0`、`wasm-metadata 0.264.0`、`wasmparser 0.264.0`、`wasmprinter 0.264.0`、`wasmtime 52.0.1`、`wasmtime-environ 52.0.1`、`wasmtime-internal-component-macro 52.0.1`、`wasmtime-internal-component-util 52.0.1`、`wasmtime-internal-core 52.0.1`、`wasmtime-internal-cranelift 52.0.1`、`wasmtime-internal-fiber 52.0.1`、`wasmtime-internal-jit-debug 52.0.1`、`wasmtime-internal-jit-icache-coherence 52.0.1`、`wasmtime-internal-unwinder 52.0.1`、`wasmtime-internal-versioned-export-macros 52.0.1`、`wasmtime-internal-wit-bindgen 52.0.1`、`wasmtime-wasi 52.0.1`、`wasmtime-wasi-io 52.0.1`、`wast 264.0.0`、`wast 35.0.2`、`wat 1.264.0`、`wiggle 52.0.1`、`wiggle-generate 52.0.1`、`wiggle-macro 52.0.1`、`wit-bindgen 0.57.1`、`wit-component 0.264.0`、`wit-parser 0.264.0`。全文为 Apache-2.0（见 5.2）加上以下 LLVM 例外条款（取自随包 `LICENSE-Apache-2.0_WITH_LLVM-exception`）：

```text
--- LLVM Exceptions to the Apache 2.0 License ----

As an exception, if, as a result of your compiling your source code, portions
of this Software are embedded into an Object form of such source code, you
may redistribute such embedded portions in such Object form without complying
with the conditions of Sections 4(a), 4(b) and 4(d) of the License.

In addition, if you combine or link compiled forms of this Software with
software that is licensed under the GPLv2 ("Combined Software") and if a
court of competent jurisdiction determines that the patent provision (Section
3), the indemnity provision (Section 9) or other Section of the License
conflicts with the conditions of the GPLv2, you may retroactively and
prospectively choose to deem waived or otherwise exclude such Section(s) of
the License, but only in their entirety and only with respect to the Combined
Software.
```

### 5.19 ring / BoringSSL / once_cell / fiat 附加许可

`ring 0.17.14` 声明 `Apache-2.0 AND ISC`。除 Apache-2.0 与 ISC 标准文本（5.2、5.5）外，其随包 `LICENSE`、`LICENSE-other-bits`、`LICENSE-BoringSSL`、`third_party/fiat/LICENSE`、`src/polyfill/once_cell/LICENSE-APACHE`、`src/polyfill/once_cell/LICENSE-MIT` 的完整文本见附录 B。

## 6. 重新生成与 CI 检查

1. **重新生成**：在仓库根执行 `python tools/generate_third_party_notices.py`。脚本依赖 Python 3.11+、Cargo 与本地已解包的 registry 源码（必要时先执行 `cargo fetch --locked`）；SPDX 标准许可证文本读取仓库内 `tools/spdx-licenses/`（离线可用），新增许可证标识时才需要从 `https://spdx.org/licenses/` 下载并提交缓存。`--check` 模式只校验现有文件是否与锁定依赖一致，不写文件。
2. **CI 过时检查**：在依赖变更（`Cargo.lock` 变化）的 PR 与 `package` workflow 的 preflight job 中运行 `python tools/generate_third_party_notices.py --check`；若退出码非 0，提示运行生成脚本并提交更新后的 `THIRD_PARTY_NOTICES.md` 与 `Cargo.lock`。
3. **许可证策略检查**：在 CI 增加只读门禁，解析 `cargo metadata --locked` 的许可证表达式：
   - 允许清单：`MIT`、`Apache-2.0`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Zlib`、`Unicode-3.0`、`CC0-1.0`、`Unlicense`、`BSL-1.0`、`0BSD`、`MIT-0`、`NCSA`、`CDLA-Permissive-2.0`，以及表达式中的 `Apache-2.0 WITH LLVM-exception`；
   - 需人工复核：`MPL-2.0`（确认未修改源文件并保留源码获取说明）；任何新的 `GPL*`/`LGPL*`/`AGPL*`/`SSPL*`/`Commons-Clause` 或未知标识默认失败（fail closed）；`r-efi`、`self_cell` 仅允许当前选择的宽松分支表达式，并在变更时审阅。
4. **打包门禁**：三平台打包脚本与 `verify-*` 脚本必须断言 `LICENSE`、`NOTICE` 与 `THIRD_PARTY_NOTICES.md` 随包存在且非空；`LICENSE` 与 `NOTICE` 必须保留 `LicenseRef-NCL-1.0` 标识，不得包含占位符。
5. **变更流程**：新增/升级依赖后重新生成本文件；新增移植代码或素材时同步更新第 3、4 节。

## 附录 A：第三方 Rust 依赖完整清单（784 项）

排序：按 crate 名称（不区分大小写）、版本升序。许可证表达式保持 `Cargo.toml` 原文（包括历史 `/` 写法）；“版权声明 / 作者”列优先取随包 LICENSE/COPYRIGHT/AUTHORS 中的版权行，其次取 Cargo.toml `authors`（以“Cargo authors”标注），均无时标注“随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS）”。版本以 `Cargo.lock` 锁定为准。

| # | crate | 版本 | 许可证表达式 | 版权声明 / 作者 | 仓库 / 来源 |
| ---: | --- | --- | --- | --- | --- |
| 1 | `accesskit` | 0.24.1 | `MIT OR Apache-2.0` | The AccessKit contributors（Cargo authors） | https://github.com/AccessKit/accesskit |
| 2 | `accesskit_atspi_common` | 0.19.1 | `MIT OR Apache-2.0` | The AccessKit contributors（Cargo authors） | https://github.com/AccessKit/accesskit |
| 3 | `accesskit_consumer` | 0.38.0 | `MIT OR Apache-2.0` | The AccessKit contributors（Cargo authors） | https://github.com/AccessKit/accesskit |
| 4 | `accesskit_macos` | 0.26.3 | `MIT OR Apache-2.0` | The AccessKit contributors（Cargo authors） | https://github.com/AccessKit/accesskit |
| 5 | `accesskit_unix` | 0.22.1 | `MIT OR Apache-2.0` | The AccessKit contributors（Cargo authors） | https://github.com/AccessKit/accesskit |
| 6 | `accesskit_windows` | 0.34.0 | `MIT OR Apache-2.0` | The AccessKit contributors（Cargo authors） | https://github.com/AccessKit/accesskit |
| 7 | `addr2line` | 0.26.1 | `Apache-2.0 OR MIT` | Copyright (c) 2016-2018 The gimli Developers | https://github.com/gimli-rs/addr2line |
| 8 | `addr2line` | 0.27.1 | `Apache-2.0 OR MIT` | Copyright (c) 2016-2018 The gimli Developers | https://github.com/gimli-rs/addr2line |
| 9 | `adler2` | 2.0.1 | `0BSD OR MIT OR Apache-2.0` | Jonas Schievink &lt;jonasschievink@gmail.com&gt;; oyvindln &lt;oyvindln@users.noreply.github.com&gt;（Cargo authors） | https://github.com/oyvindln/adler2 |
| 10 | `aes` | 0.9.4 | `MIT OR Apache-2.0` | Copyright (c) 2018-2024 The RustCrypto Project Developers; Copyright (c) 2018 Artyom Pavlov | https://github.com/RustCrypto/block-ciphers |
| 11 | `ahash` | 0.8.17 | `MIT OR Apache-2.0` | Copyright (c) 2018 Tom Kaitchuck | https://github.com/tkaitchuck/ahash |
| 12 | `aho-corasick` | 1.1.5 | `Unlicense OR MIT` | Copyright (c) 2015 Andrew Gallant | https://github.com/BurntSushi/aho-corasick |
| 13 | `aligned` | 0.4.3 | `MIT OR Apache-2.0` | Copyright (c) 2017 Jorge Aparicio | https://github.com/rust-embedded-community/aligned |
| 14 | `aligned-vec` | 0.6.4 | `MIT` | Copyright (c) 2022 sarah | https://github.com/sarah-ek/aligned-vec/ |
| 15 | `allocator-api2` | 0.2.22 | `MIT OR Apache-2.0` | Zakarum &lt;zaq.dev@icloud.com&gt;（Cargo authors） | https://github.com/zakarumych/allocator-api2 |
| 16 | `alsa` | 0.11.0 | `Apache-2.0/MIT` | Copyright (c) 2015-2021 David Henningsson, and other contributors. | https://github.com/diwic/alsa-rs |
| 17 | `alsa-sys` | 0.4.0 | `MIT` | Copyright (c) 2018 diwic | https://github.com/diwic/alsa-sys |
| 18 | `android_system_properties` | 0.1.7 | `MIT OR Apache-2.0` | Copyright 2016 Nicolas Silva; Copyright (c) 2013 Nicolas Silva | https://github.com/nical/android_system_properties |
| 19 | `anyhow` | 1.0.105 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/anyhow |
| 20 | `arbitrary` | 1.5.0 | `MIT OR Apache-2.0` | Copyright (c) 2019 Manish Goregaokar | https://github.com/rust-fuzz/arbitrary/ |
| 21 | `arg_enum_proc_macro` | 0.3.4 | `MIT` | Copyright (c) 2018 Luca Barbato | https://github.com/lu-zero/arg_enum_proc_macro |
| 22 | `arrayref` | 0.3.9 | `BSD-2-Clause` | David Roundy &lt;roundyd@physics.oregonstate.edu&gt;（Cargo authors） | https://github.com/droundy/arrayref |
| 23 | `arrayvec` | 0.7.9 | `MIT OR Apache-2.0` | Copyright (c) Ulrik Sverdrup "bluss" 2015-2023 | https://github.com/bluss/arrayvec |
| 24 | `as-raw-xcb-connection` | 1.0.1 | `MIT OR Apache-2.0` | Copyright 2019 as-raw-xcb-connection Contributers | https://github.com/psychon/as-raw-xcb-connection |
| 25 | `as-slice` | 0.2.1 | `MIT OR Apache-2.0` | Copyright (c) 2018 Jorge Aparicio | https://github.com/japaric/as-slice |
| 26 | `ash` | 0.38.0+1.3.281 | `MIT OR Apache-2.0` | Copyright 2016 Maik Klein; Copyright (c) 2016 ASH | https://github.com/ash-rs/ash |
| 27 | `ashpd` | 0.13.13 | `MIT` | Copyright (c) 2020 Bilal Elmoussaoui | https://github.com/bilelmoussaoui/ashpd |
| 28 | `ashpd` | 0.14.3 | `MIT` | Copyright (c) 2020 Bilal Elmoussaoui | https://github.com/bilelmoussaoui/ashpd |
| 29 | `async-broadcast` | 0.7.2 | `MIT OR Apache-2.0` | Copyright 2020 Yoshua Wuyts; Copyright (c) 2020 Yoshua Wuyts | https://github.com/smol-rs/async-broadcast |
| 30 | `async-channel` | 2.5.0 | `Apache-2.0 OR MIT` | Stjepan Glavina &lt;stjepang@gmail.com&gt;（Cargo authors） | https://github.com/smol-rs/async-channel |
| 31 | `async-executor` | 1.14.1 | `Apache-2.0 OR MIT` | Stjepan Glavina &lt;stjepang@gmail.com&gt;; John Nunley &lt;dev@notgull.net&gt;（Cargo authors） | https://github.com/smol-rs/async-executor |
| 32 | `async-fs` | 2.3.0 | `Apache-2.0 OR MIT` | Stjepan Glavina &lt;stjepang@gmail.com&gt;（Cargo authors） | https://github.com/smol-rs/async-fs |
| 33 | `async-io` | 2.7.0 | `Apache-2.0 OR MIT` | Stjepan Glavina &lt;stjepang@gmail.com&gt;（Cargo authors） | https://github.com/smol-rs/async-io |
| 34 | `async-lock` | 3.5.0 | `Apache-2.0 OR MIT` | Stjepan Glavina &lt;stjepang@gmail.com&gt;（Cargo authors） | https://github.com/smol-rs/async-lock |
| 35 | `async-net` | 2.0.0 | `Apache-2.0 OR MIT` | Stjepan Glavina &lt;stjepang@gmail.com&gt;（Cargo authors） | https://github.com/smol-rs/async-net |
| 36 | `async-process` | 2.6.0 | `Apache-2.0 OR MIT` | Stjepan Glavina &lt;stjepang@gmail.com&gt;（Cargo authors） | https://github.com/smol-rs/async-process |
| 37 | `async-recursion` | 1.2.0 | `MIT OR Apache-2.0` | Robert Usher &lt;266585+dcchut@users.noreply.github.com&gt;（Cargo authors） | https://github.com/dcchut/async-recursion |
| 38 | `async-signal` | 0.2.15 | `Apache-2.0 OR MIT` | John Nunley &lt;dev@notgull.net&gt;（Cargo authors） | https://github.com/smol-rs/async-signal |
| 39 | `async-task` | 4.8.0 | `Apache-2.0 OR MIT` | Stjepan Glavina &lt;stjepang@gmail.com&gt;（Cargo authors） | https://github.com/smol-rs/async-task |
| 40 | `async-trait` | 0.1.92 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/async-trait |
| 41 | `atomic-waker` | 1.1.2 | `Apache-2.0 OR MIT` | Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors | https://github.com/smol-rs/atomic-waker |
| 42 | `atspi` | 0.29.0 | `Apache-2.0 OR MIT` | Alberto Tirla &lt;albertotirla@gmail.com&gt;; DataTriny &lt;datatriny@gmail.com&gt;; Luuk van der Duim &lt;luukvanderduim@gmail.com&gt;; Michael Connor Buchan &lt;mikey@blindcomputing.org&gt;; Tait Hoyem &lt;tait@tait.tech&gt;（Cargo authors） | https://github.com/odilia-app/atspi |
| 43 | `atspi-common` | 0.13.0 | `Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/odilia-app/atspi |
| 44 | `atspi-proxies` | 0.13.0 | `Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/odilia-app/atspi |
| 45 | `autocfg` | 1.5.2 | `Apache-2.0 OR MIT` | Copyright (c) 2018 Josh Stone | https://github.com/cuviper/autocfg |
| 46 | `av-scenechange` | 0.14.1 | `MIT` | Copyright (c) 2019 Multimedia and Rust | https://github.com/rust-av/av-scenechange |
| 47 | `av1-grain` | 0.2.5 | `BSD-2-Clause` | Copyright (c) 2022-2022, the rav1e contributors | https://github.com/rust-av/av1-grain |
| 48 | `avif-serialize` | 0.8.9 | `BSD-3-Clause` | Copyright (c) 2020, Cloudflare, Inc. | https://github.com/kornelski/avif-serialize |
| 49 | `backtrace` | 0.3.77 | `MIT OR Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/rust-lang/backtrace-rs |
| 50 | `base64` | 0.23.1 | `MIT OR Apache-2.0` | Copyright (c) 2025 Alice Maz, Marshall Pierce | https://github.com/marshallpierce/rust-base64 |
| 51 | `bit-set` | 0.11.1 | `Apache-2.0 OR MIT` | Copyright (c) 2023 The Rust Project Developers | https://github.com/contain-rs/bit-vec |
| 52 | `bit-vec` | 0.10.2 | `Apache-2.0 OR MIT` | Copyright (c) 2023 The Rust Project Developers | https://github.com/contain-rs/bit-vec |
| 53 | `bit_field` | 0.10.4 | `MIT OR Apache-2.0` | Copyright (c) 2016 Philipp Oppermann | https://github.com/phil-opp/rust-bit-field |
| 54 | `bitflags` | 1.3.2 | `MIT/Apache-2.0` | Copyright (c) 2014 The Rust Project Developers | https://github.com/bitflags/bitflags |
| 55 | `bitflags` | 2.13.2 | `MIT OR Apache-2.0` | Copyright (c) 2014 The Rust Project Developers | https://github.com/bitflags/bitflags |
| 56 | `bitstream-io` | 4.10.0 | `MIT/Apache-2.0` | Copyright (c) 2017 Brian Langenberger | https://github.com/tuffy/bitstream-io |
| 57 | `block-buffer` | 0.10.4 | `MIT OR Apache-2.0` | Copyright (c) 2018-2019 The RustCrypto Project Developers | https://github.com/RustCrypto/utils |
| 58 | `block-buffer` | 0.12.3 | `MIT OR Apache-2.0` | Copyright (c) 2018-2025 The RustCrypto Project Developers | https://github.com/RustCrypto/utils |
| 59 | `block-padding` | 0.4.2 | `MIT OR Apache-2.0` | Copyright (c) 2018-2025 The RustCrypto Project Developers | https://github.com/RustCrypto/utils |
| 60 | `block2` | 0.5.1 | `MIT` | Steven Sheldon; Mads Marquart &lt;mads@marquart.dk&gt;（Cargo authors） | https://github.com/madsmtm/objc2 |
| 61 | `block2` | 0.6.2 | `MIT` | Mads Marquart &lt;mads@marquart.dk&gt;（Cargo authors） | https://github.com/madsmtm/objc2 |
| 62 | `blocking` | 1.7.0 | `Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/smol-rs/blocking |
| 63 | `built` | 0.8.1 | `MIT` | Copyright (c) 2017-2023 Lukas Lueg | https://github.com/lukaslueg/built |
| 64 | `bumpalo` | 3.20.4 | `MIT OR Apache-2.0` | Copyright (c) 2019 Nick Fitzgerald | https://github.com/fitzgen/bumpalo |
| 65 | `bytemuck` | 1.25.2 | `Zlib OR Apache-2.0 OR MIT` | Copyright (c) 2019 Daniel "Lokathor" Gee. | https://github.com/Lokathor/bytemuck |
| 66 | `bytemuck_derive` | 1.12.1 | `Zlib OR Apache-2.0 OR MIT` | Copyright (c) 2019 Daniel "Lokathor" Gee. | https://github.com/Lokathor/bytemuck |
| 67 | `byteorder` | 1.5.1 | `Unlicense OR MIT` | Copyright (c) 2015 Andrew Gallant | https://github.com/BurntSushi/byteorder |
| 68 | `byteorder-lite` | 0.1.0 | `Unlicense OR MIT` | Copyright (c) 2015 Andrew Gallant | https://github.com/image-rs/byteorder-lite |
| 69 | `bytes` | 1.12.2 | `MIT` | Copyright (c) 2018 Carl Lerche | https://github.com/tokio-rs/bytes |
| 70 | `calloop` | 0.14.5 | `MIT` | Copyright (c) 2018 Victor Berger | https://github.com/Smithay/calloop |
| 71 | `calloop-wayland-source` | 0.4.2 | `MIT` | Copyright (c) 2023 Kirill Chibisov | https://github.com/smithay/calloop-wayland-source |
| 72 | `cbc` | 0.2.1 | `MIT OR Apache-2.0` | Copyright (c) 2018-2022 RustCrypto Developers; Copyright (c) 2018 Artyom Pavlov | https://github.com/RustCrypto/block-modes |
| 73 | `cbindgen` | 0.28.0 | `MPL-2.0` | Emilio Cobos Álvarez &lt;emilio@crisal.io&gt;; Jeff Muizelaar &lt;jmuizelaar@mozilla.com&gt;; Kartikaya Gupta &lt;kats@mozilla.com&gt;; Ryan Hunt &lt;rhunt@eqrion.net&gt;（Cargo authors） | https://github.com/mozilla/cbindgen |
| 74 | `cc` | 1.15.0 | `MIT OR Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/rust-lang/cc-rs |
| 75 | `cfg-if` | 1.0.5 | `MIT OR Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/rust-lang/cfg-if |
| 76 | `cfg_aliases` | 0.2.2 | `MIT` | Copyright (c) 2020 Katharos Technology | https://github.com/katharostech/cfg_aliases |
| 77 | `chacha20` | 0.10.2 | `MIT OR Apache-2.0` | Copyright (c) 2019-2026 The RustCrypto Project Developers | https://github.com/RustCrypto/stream-ciphers |
| 78 | `cipher` | 0.5.2 | `MIT OR Apache-2.0` | Copyright (c) 2016-2025 RustCrypto Developers | https://github.com/RustCrypto/traits |
| 79 | `cmov` | 0.5.4 | `Apache-2.0 OR MIT` | Copyright (c) 2022-2026 The RustCrypto Project Developers | https://github.com/RustCrypto/utils |
| 80 | `cobs` | 0.3.0 | `MIT OR Apache-2.0` | Copyright (c) 2015 The cobs.rs Developers | https://github.com/jamesmunns/cobs.rs |
| 81 | `codespan-reporting` | 0.13.1 | `Apache-2.0` | Brendan Zabarauskas &lt;bjzaba@yahoo.com.au&gt;（Cargo authors） | https://github.com/brendanzab/codespan |
| 82 | `color_quant` | 1.1.0 | `MIT` | Copyright (c) 2016 PistonDevelopers | https://github.com/image-rs/color_quant.git |
| 83 | `concurrent-queue` | 2.5.0 | `Apache-2.0 OR MIT` | Stjepan Glavina &lt;stjepang@gmail.com&gt;; Taiki Endo &lt;te316e89@gmail.com&gt;; John Nunley &lt;dev@notgull.net&gt;（Cargo authors） | https://github.com/smol-rs/concurrent-queue |
| 84 | `console_error_panic_hook` | 0.1.7 | `Apache-2.0/MIT` | Copyright (c) 2018 Nick Fitzgerald | https://github.com/rustwasm/console_error_panic_hook |
| 85 | `const-oid` | 0.10.3 | `Apache-2.0 OR MIT` | Copyright (c) 2020-2026 The RustCrypto Project Developers | https://github.com/RustCrypto/formats |
| 86 | `const-random` | 0.1.20 | `MIT OR Apache-2.0` | Copyright (c) 2016 Amanieu d'Antras | https://github.com/tkaitchuck/constrandom |
| 87 | `const-random-macro` | 0.1.18 | `MIT OR Apache-2.0` | Copyright (c) 2016 Amanieu d'Antras | https://github.com/tkaitchuck/constrandom |
| 88 | `convert_case` | 0.10.0 | `MIT` | Copyright (c) 2025 rutrum | https://github.com/rutrum/convert-case |
| 89 | `core-foundation` | 0.10.1 | `MIT OR Apache-2.0` | Copyright (c) 2012-2013 Mozilla Foundation | https://github.com/servo/core-foundation-rs |
| 90 | `core-foundation-sys` | 0.8.7 | `MIT OR Apache-2.0` | Copyright (c) 2012-2013 Mozilla Foundation | https://github.com/servo/core-foundation-rs |
| 91 | `core-graphics` | 0.24.0 | `MIT OR Apache-2.0` | Copyright (c) 2012-2013 Mozilla Foundation | https://github.com/servo/core-foundation-rs |
| 92 | `core-graphics-types` | 0.2.0 | `MIT OR Apache-2.0` | Copyright (c) 2012-2013 Mozilla Foundation | https://github.com/servo/core-foundation-rs |
| 93 | `core-text` | 21.0.0 | `MIT OR Apache-2.0` | Copyright (c) 2012-2013 Mozilla Foundation | https://github.com/servo/core-foundation-rs |
| 94 | `core_detect` | 1.0.0 | `MIT/Apache-2.0` | Copyright (c) 2017-2020 The Rust Project Developers | https://github.com/thomcc/core_detect |
| 95 | `core_maths` | 0.1.1 | `MIT` | Copyright (c) 2024 Robert Bastian | https://github.com/robertbastian/core_maths |
| 96 | `coreaudio-rs` | 0.14.2 | `MIT/Apache-2.0` | Copyright (c) 2015 | https://github.com/RustAudio/coreaudio-rs.git |
| 97 | `cosmic-text` | 0.19.0 | `MIT OR Apache-2.0` | Copyright (c) 2022 System76 | https://github.com/pop-os/cosmic-text |
| 98 | `cpal` | 0.18.2 | `Apache-2.0` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/RustAudio/cpal |
| 99 | `cpp_demangle` | 0.5.1 | `MIT OR Apache-2.0` | Copyright (c) 2015 The Rust Project Developers | https://github.com/gimli-rs/cpp_demangle |
| 100 | `cpubits` | 0.1.1 | `MIT OR Apache-2.0` | Copyright (c) 2023-2026 The RustCrypto Project Developers | https://github.com/RustCrypto/utils |
| 101 | `cpufeatures` | 0.2.17 | `MIT OR Apache-2.0` | Copyright (c) 2020-2025 The RustCrypto Project Developers | https://github.com/RustCrypto/utils |
| 102 | `cpufeatures` | 0.3.2 | `MIT OR Apache-2.0` | Copyright (c) 2020-2026 The RustCrypto Project Developers | https://github.com/RustCrypto/utils |
| 103 | `cranelift-assembler-x64` | 0.139.1 | `Apache-2.0 WITH LLVM-exception` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://crates.io/crates/cranelift-assembler-x64/0.139.1 |
| 104 | `cranelift-assembler-x64-meta` | 0.139.1 | `Apache-2.0 WITH LLVM-exception` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://crates.io/crates/cranelift-assembler-x64-meta/0.139.1 |
| 105 | `cranelift-bforest` | 0.139.1 | `Apache-2.0 WITH LLVM-exception` | The Cranelift Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 106 | `cranelift-bitset` | 0.139.1 | `Apache-2.0 WITH LLVM-exception` | The Cranelift Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 107 | `cranelift-codegen` | 0.139.1 | `Apache-2.0 WITH LLVM-exception` | The Cranelift Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 108 | `cranelift-codegen-meta` | 0.139.1 | `Apache-2.0 WITH LLVM-exception` | The Cranelift Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 109 | `cranelift-codegen-shared` | 0.139.1 | `Apache-2.0 WITH LLVM-exception` | The Cranelift Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 110 | `cranelift-control` | 0.139.1 | `Apache-2.0 WITH LLVM-exception` | The Cranelift Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 111 | `cranelift-entity` | 0.139.1 | `Apache-2.0 WITH LLVM-exception` | The Cranelift Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 112 | `cranelift-frontend` | 0.139.1 | `Apache-2.0 WITH LLVM-exception` | The Cranelift Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 113 | `cranelift-isle` | 0.139.1 | `Apache-2.0 WITH LLVM-exception` | The Cranelift Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime/tree/main/cranelift/isle |
| 114 | `cranelift-native` | 0.139.1 | `Apache-2.0 WITH LLVM-exception` | The Cranelift Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 115 | `cranelift-srcgen` | 0.139.1 | `Apache-2.0 WITH LLVM-exception` | The Wasmtime Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 116 | `crc32fast` | 1.5.6 | `MIT OR Apache-2.0` | Copyright (c) 2018 Sam Rijs, Alex Crichton and contributors | https://github.com/srijs/rust-crc32fast |
| 117 | `crossbeam-deque` | 0.8.8 | `MIT OR Apache-2.0` | Copyright (c) 2019 The Crossbeam Project Developers | https://github.com/crossbeam-rs/crossbeam |
| 118 | `crossbeam-epoch` | 0.9.21 | `MIT OR Apache-2.0` | Copyright (c) 2019 The Crossbeam Project Developers | https://github.com/crossbeam-rs/crossbeam |
| 119 | `crossbeam-utils` | 0.8.23 | `MIT OR Apache-2.0` | Copyright (c) 2019 The Crossbeam Project Developers | https://github.com/crossbeam-rs/crossbeam |
| 120 | `crunchy` | 0.2.4 | `MIT` | Copyright 2017-2023 Eira Fransham. | https://github.com/eira-fransham/crunchy |
| 121 | `crypto-common` | 0.1.7 | `MIT OR Apache-2.0` | Copyright (c) 2021 RustCrypto Developers | https://github.com/RustCrypto/traits |
| 122 | `crypto-common` | 0.2.2 | `MIT OR Apache-2.0` | Copyright (c) 2021-2026 RustCrypto Developers | https://github.com/RustCrypto/traits |
| 123 | `ctor` | 1.0.15 | `Apache-2.0 OR MIT` | Matt Mastracci &lt;matthew@mastracci.com&gt;（Cargo authors） | https://github.com/mmastrac/linktime |
| 124 | `ctutils` | 0.4.9 | `Apache-2.0 OR MIT` | Copyright (c) 2025-2026 The RustCrypto Project Developers | https://github.com/RustCrypto/utils |
| 125 | `dasp_sample` | 0.11.0 | `MIT OR Apache-2.0` | mitchmindtree &lt;mitchell.nordine@gmail.com&gt;（Cargo authors） | https://github.com/rustaudio/sample.git |
| 126 | `data-encoding` | 2.11.1 | `MIT` | Copyright (c) 2015-2020 Julien Cretin; Copyright (c) 2017-2020 Google Inc. | https://github.com/ia0/data-encoding |
| 127 | `data-url` | 0.3.2 | `MIT OR Apache-2.0` | Copyright (c) 2013-2025 The rust-url developers | https://github.com/servo/rust-url |
| 128 | `deranged` | 0.5.9 | `MIT OR Apache-2.0` | Copyright 2024 Jacob Pratt et al.; Copyright (c) 2024 Jacob Pratt et al. | https://github.com/jhpratt/deranged |
| 129 | `derive_arbitrary` | 1.5.0 | `MIT OR Apache-2.0` | Copyright (c) 2019 Manish Goregaokar | https://github.com/rust-fuzz/arbitrary |
| 130 | `derive_more` | 2.1.1 | `MIT` | Copyright (c) 2016 Jelte Fennema | https://github.com/JelteF/derive_more |
| 131 | `derive_more-impl` | 2.1.1 | `MIT` | Copyright (c) 2016 Jelte Fennema | https://github.com/JelteF/derive_more |
| 132 | `digest` | 0.10.7 | `MIT OR Apache-2.0` | Copyright (c) 2017 Artyom Pavlov | https://github.com/RustCrypto/traits |
| 133 | `digest` | 0.11.3 | `MIT OR Apache-2.0` | Copyright (c) 2017-2025 RustCrypto Developers; Copyright (c) 2017 Artyom Pavlov | https://github.com/RustCrypto/traits |
| 134 | `directories` | 6.0.0 | `MIT OR Apache-2.0` | Copyright (c) 2018 directories-rs contributors | https://github.com/soc/directories-rs |
| 135 | `dirs` | 6.0.0 | `MIT OR Apache-2.0` | Copyright (c) 2018-2019 dirs-rs contributors | https://github.com/soc/dirs-rs |
| 136 | `dirs-sys` | 0.5.0 | `MIT OR Apache-2.0` | Copyright (c) 2018-2019 dirs-rs contributors | https://github.com/dirs-dev/dirs-sys-rs |
| 137 | `dispatch2` | 0.3.1 | `Zlib OR Apache-2.0 OR MIT` | Mads Marquart &lt;mads@marquart.dk&gt;; Mary &lt;mary@mary.zone&gt;（Cargo authors） | https://github.com/madsmtm/objc2 |
| 138 | `displaydoc` | 0.2.7 | `MIT OR Apache-2.0` | Jane Lusby &lt;jlusby@yaah.dev&gt;（Cargo authors） | https://github.com/yaahc/displaydoc |
| 139 | `dlib` | 0.5.3 | `MIT` | Copyright (c) 2015 Victor Berger | https://github.com/elinorbgr/dlib |
| 140 | `document-features` | 0.2.12 | `MIT OR Apache-2.0` | Slint Developers &lt;info@slint.dev&gt;（Cargo authors） | https://github.com/slint-ui/document-features |
| 141 | `downcast-rs` | 1.2.1 | `MIT/Apache-2.0` | Copyright (c) 2020 Ashish Myles and contributors | https://github.com/marcianx/downcast-rs |
| 142 | `dunce` | 1.0.5 | `CC0-1.0 OR MIT-0 OR Apache-2.0` | Kornel &lt;kornel@geekhood.net&gt;（Cargo authors） | https://gitlab.com/kornelski/dunce |
| 143 | `dwrote` | 0.11.5 | `MPL-2.0` | The Servo Project Developers; Vladimir Vukicevic &lt;vladimir@pobox.com&gt;（Cargo authors） | https://github.com/servo/dwrote-rs |
| 144 | `dyn-clone` | 1.0.20 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/dyn-clone |
| 145 | `either` | 1.19.0 | `MIT OR Apache-2.0` | Copyright (c) 2015 | https://github.com/rayon-rs/either |
| 146 | `embed-resource` | 3.0.12 | `MIT` | Copyright (c) 2017 nabijaczleweli | https://github.com/nabijaczleweli/rust-embed-resource |
| 147 | `embedded-io` | 0.4.0 | `MIT OR Apache-2.0` | Copyright (c) 2022 The embedded-io authors | https://github.com/embassy-rs/embedded-io |
| 148 | `embedded-io` | 0.6.1 | `MIT OR Apache-2.0` | Copyright (c) 2023 The embedded-io authors | https://github.com/rust-embedded/embedded-hal |
| 149 | `encoding_rs` | 0.8.44 | `(Apache-2.0 OR MIT) AND BSD-3-Clause` | Copyright Mozilla Foundation; Copyright © WHATWG (Apple, Google, Mozilla, Microsoft). | https://github.com/hsivonen/encoding_rs |
| 150 | `endi` | 1.1.1 | `MIT` | Zeeshan Ali Khan &lt;zeenix@gmail.com&gt;（Cargo authors） | https://github.com/zeenix/endi |
| 151 | `enumflags2` | 0.7.12 | `MIT OR Apache-2.0` | Copyright 2017-2023 Maik Klein, Maja Kądziołka; Copyright (c) 2017-2023 Maik Klein, Maja Kądziołka | https://github.com/meithecatte/enumflags2 |
| 152 | `enumflags2_derive` | 0.7.12 | `MIT OR Apache-2.0` | Copyright (c) 2017 Maik Klein | https://github.com/meithecatte/enumflags2 |
| 153 | `enumn` | 0.1.14 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/enumn |
| 154 | `equator` | 0.4.2 | `MIT` | Copyright (c) 2023 sarah | https://github.com/sarah-ek/equator/ |
| 155 | `equator-macro` | 0.4.2 | `MIT` | Copyright (c) 2023 sarah | https://github.com/sarah-ek/equator/ |
| 156 | `equivalent` | 1.0.3 | `Apache-2.0 OR MIT` | Copyright (c) 2016--2023 | https://github.com/indexmap-rs/equivalent |
| 157 | `errno` | 0.3.15 | `MIT OR Apache-2.0` | Copyright (c) 2014 Chris Wong | https://github.com/lambda-fairy/rust-errno |
| 158 | `etagere` | 0.2.15 | `MIT/Apache-2.0` | Copyright 2020 Nicolas Silva; Copyright (c) 2020 Nicolas Silva | https://github.com/nical/etagere |
| 159 | `euclid` | 0.22.14 | `MIT OR Apache-2.0` | Copyright (c) 2012-2013 Mozilla Foundation | https://github.com/servo/euclid |
| 160 | `event-listener` | 5.4.2 | `Apache-2.0 OR MIT` | Stjepan Glavina &lt;stjepang@gmail.com&gt;; John Nunley &lt;dev@notgull.net&gt;（Cargo authors） | https://github.com/smol-rs/event-listener |
| 161 | `event-listener-strategy` | 0.5.4 | `Apache-2.0 OR MIT` | John Nunley &lt;dev@notgull.net&gt;（Cargo authors） | https://github.com/smol-rs/event-listener-strategy |
| 162 | `exr` | 1.74.3 | `BSD-3-Clause` | Copyright (c) Contributors to the OpenEXR Project. All rights reserved.; Copyright (c) Contributors to the exrs Project. All rights reserved. | https://github.com/johannesvollmer/exrs |
| 163 | `extended` | 0.1.0 | `MIT` | Copyright 2022 Dietrich Epp | https://github.com/depp/extended-rs |
| 164 | `fastrand` | 2.5.0 | `Apache-2.0 OR MIT` | Stjepan Glavina &lt;stjepang@gmail.com&gt;（Cargo authors） | https://github.com/smol-rs/fastrand |
| 165 | `fax` | 0.2.7 | `MIT` | Copyright © 2021 The pdf-rs contributers. | https://github.com/pdf-rs/fax |
| 166 | `fdeflate` | 0.3.7 | `MIT OR Apache-2.0` | The image-rs Developers（Cargo authors） | https://github.com/image-rs/fdeflate |
| 167 | `filedescriptor` | 0.8.3 | `MIT` | Copyright (c) 2018 Wez Furlong | https://github.com/wezterm/wezterm |
| 168 | `find-msvc-tools` | 0.1.18 | `MIT OR Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/rust-lang/cc-rs |
| 169 | `flate2` | 1.1.11 | `MIT OR Apache-2.0` | Copyright (c) 2014-2026 Alex Crichton | https://github.com/rust-lang/flate2-rs |
| 170 | `float-cmp` | 0.9.0 | `MIT` | Copyright (c) 2014-2020 Optimal Computing (NZ) Ltd | https://github.com/mikedilger/float-cmp |
| 171 | `float-ord` | 0.3.2 | `MIT / Apache-2.0` | Copyright (c) 2015 The rust-float-ord Developers | https://github.com/notriddle/rust-float-ord |
| 172 | `flume` | 0.12.0 | `Apache-2.0/MIT` | Joshua Barretto &lt;joshua.s.barretto@gmail.com&gt;（Cargo authors） | https://github.com/zesterer/flume |
| 173 | `fnv` | 1.0.7 | `Apache-2.0 / MIT` | Copyright (c) 2017 Contributors | https://github.com/servo/rust-fnv |
| 174 | `foldhash` | 0.2.0 | `Zlib` | Copyright (c) 2024 Orson Peters | https://github.com/orlp/foldhash |
| 175 | `font-types` | 0.11.3 | `MIT OR Apache-2.0` | Copyright 2019 Colin Rothfels; Copyright (c) 2019 Colin Rothfels | https://github.com/googlefonts/fontations |
| 176 | `font-types` | 0.12.7 | `MIT OR Apache-2.0` | Copyright 2019 Fontations Developers; Copyright (c) 2019 Fontations Developers | https://github.com/googlefonts/fontations |
| 177 | `fontconfig-parser` | 0.5.9 | `MIT` | Copyright (c) 2021 Riey | https://github.com/Riey/fontconfig-parser |
| 178 | `fontdb` | 0.23.0 | `MIT` | Copyright (c) 2020 Yevhenii Reizner | https://github.com/RazrFalcon/fontdb |
| 179 | `fontdb` | 0.24.0 | `MIT` | Copyright (c) 2020 Yevhenii Reizner | https://github.com/RazrFalcon/fontdb |
| 180 | `foreign-types` | 0.5.0 | `MIT/Apache-2.0` | Copyright (c) 2017 The foreign-types Developers | https://github.com/sfackler/foreign-types |
| 181 | `foreign-types-macros` | 0.2.4 | `MIT/Apache-2.0` | Copyright (c) 2017 The foreign-types Developers | https://github.com/sfackler/foreign-types |
| 182 | `foreign-types-shared` | 0.3.1 | `MIT/Apache-2.0` | Copyright (c) 2017 The foreign-types Developers | https://github.com/sfackler/foreign-types |
| 183 | `form_urlencoded` | 1.2.3 | `MIT OR Apache-2.0` | Copyright (c) 2013-2016 The rust-url developers | https://github.com/servo/rust-url |
| 184 | `freetype-sys` | 0.20.1 | `MIT` | Copyright (c) 2014 PistonDevelopers | https://github.com/PistonDevelopers/freetype-sys.git |
| 185 | `futures` | 0.3.34 | `MIT OR Apache-2.0` | Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors | https://github.com/rust-lang/futures-rs |
| 186 | `futures-channel` | 0.3.34 | `MIT OR Apache-2.0` | Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors | https://github.com/rust-lang/futures-rs |
| 187 | `futures-core` | 0.3.34 | `MIT OR Apache-2.0` | Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors | https://github.com/rust-lang/futures-rs |
| 188 | `futures-executor` | 0.3.34 | `MIT OR Apache-2.0` | Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors | https://github.com/rust-lang/futures-rs |
| 189 | `futures-io` | 0.3.34 | `MIT OR Apache-2.0` | Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors | https://github.com/rust-lang/futures-rs |
| 190 | `futures-lite` | 2.7.0 | `Apache-2.0 OR MIT` | Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors | https://github.com/smol-rs/futures-lite |
| 191 | `futures-macro` | 0.3.34 | `MIT OR Apache-2.0` | Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors | https://github.com/rust-lang/futures-rs |
| 192 | `futures-sink` | 0.3.34 | `MIT OR Apache-2.0` | Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors | https://github.com/rust-lang/futures-rs |
| 193 | `futures-task` | 0.3.34 | `MIT OR Apache-2.0` | Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors | https://github.com/rust-lang/futures-rs |
| 194 | `futures-util` | 0.3.34 | `MIT OR Apache-2.0` | Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors | https://github.com/rust-lang/futures-rs |
| 195 | `generic-array` | 0.14.7 | `MIT` | Copyright (c) 2015 Bartłomiej Kamiński | https://github.com/fizyk20/generic-array.git |
| 196 | `gethostname` | 1.1.0 | `Apache-2.0` | Sebastian Wiesner &lt;sebastian@swsnr.de&gt;（Cargo authors） | https://codeberg.org/swsnr/gethostname.rs.git |
| 197 | `getrandom` | 0.2.17 | `MIT OR Apache-2.0` | Copyright (c) 2018-2024 The rust-random Project Developers; Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-random/getrandom |
| 198 | `getrandom` | 0.3.4 | `MIT OR Apache-2.0` | Copyright (c) 2018-2025 The rust-random Project Developers; Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-random/getrandom |
| 199 | `getrandom` | 0.4.4 | `MIT OR Apache-2.0` | Copyright (c) 2018-2026 The rust-random Project Developers; Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-random/getrandom |
| 200 | `gif` | 0.14.2 | `MIT OR Apache-2.0` | Copyright (c) 2015 nwin | https://github.com/image-rs/image-gif |
| 201 | `gimli` | 0.33.0 | `MIT OR Apache-2.0` | Copyright (c) 2015 The Rust Project Developers | https://github.com/gimli-rs/gimli |
| 202 | `gimli` | 0.34.1 | `MIT OR Apache-2.0` | Copyright (c) 2015 The Rust Project Developers | https://github.com/gimli-rs/gimli |
| 203 | `gl_generator` | 0.14.0 | `Apache-2.0` | Brendan Zabarauskas &lt;bjzaba@yahoo.com.au&gt;; Corey Richardson; Arseny Kapoulkine（Cargo authors） | https://github.com/brendanzab/gl-rs/ |
| 204 | `glow` | 0.18.0 | `MIT OR Apache-2.0 OR Zlib` | Joshua Groves &lt;josh@joshgroves.com&gt;; Dzmitry Malyshau &lt;kvarkus@gmail.com&gt;（Cargo authors） | https://github.com/grovesNL/glow |
| 205 | `glutin_wgl_sys` | 0.6.1 | `Apache-2.0` | Copyright 2022 Kirill Chibisov | https://github.com/rust-windowing/glutin |
| 206 | `gpu-allocator` | 0.28.0 | `MIT OR Apache-2.0` | Copyright 2021 Traverse Research B.V.; Copyright (c) 2021 Traverse Research B.V. | https://github.com/Traverse-Research/gpu-allocator |
| 207 | `gpui` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 208 | `gpui-macros` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 209 | `gpui_derive_refineable` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 210 | `gpui_http_client` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 211 | `gpui_platform` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 212 | `gpui_platform_apple` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 213 | `gpui_platform_ios` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 214 | `gpui_platform_linux` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 215 | `gpui_platform_macos` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 216 | `gpui_platform_web` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 217 | `gpui_platform_windows` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | 本仓库 `vendor/gpui_platform_windows`（上游仓库：https://github.com/zed-industries/gpui） |
| 218 | `gpui_refineable` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 219 | `gpui_renderer_d3d11` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 220 | `gpui_renderer_wgpu` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 221 | `gpui_scheduler` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 222 | `gpui_shared_string` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 223 | `gpui_sum_tree` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 224 | `gpui_util` | 0.3.0 | `Apache-2.0` | Copyright 2022 - 2025 Zed Industries, Inc. | https://github.com/zed-industries/gpui |
| 225 | `half` | 2.7.1 | `MIT OR Apache-2.0` | Kathryn Long &lt;squeeself@gmail.com&gt;（Cargo authors） | https://github.com/VoidStarKat/half-rs |
| 226 | `harfrust` | 0.12.0 | `MIT` | Copyright (c) HarfBuzz developers; Copyright (c) 2020 Yevhenii Reizner | https://github.com/harfbuzz/harfrust |
| 227 | `harfrust` | 0.5.2 | `MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/harfbuzz/harfrust |
| 228 | `hash32` | 0.3.1 | `MIT OR Apache-2.0` | Copyright (c) 2018 Jorge Aparicio | https://github.com/japaric/hash32 |
| 229 | `hashbrown` | 0.14.5 | `MIT OR Apache-2.0` | Copyright (c) 2016 Amanieu d'Antras | https://github.com/rust-lang/hashbrown |
| 230 | `hashbrown` | 0.16.1 | `MIT OR Apache-2.0` | Copyright (c) 2016 Amanieu d'Antras | https://github.com/rust-lang/hashbrown |
| 231 | `hashbrown` | 0.17.2 | `MIT OR Apache-2.0` | Copyright (c) 2016 Amanieu d'Antras | https://github.com/rust-lang/hashbrown |
| 232 | `heapless` | 0.9.4 | `MIT OR Apache-2.0` | Copyright (c) 2017 Jorge Aparicio | https://github.com/rust-embedded/heapless |
| 233 | `heck` | 0.4.1 | `MIT OR Apache-2.0` | Copyright (c) 2015 The Rust Project Developers | https://github.com/withoutboats/heck |
| 234 | `heck` | 0.5.0 | `MIT OR Apache-2.0` | Copyright (c) 2015 The Rust Project Developers | https://github.com/withoutboats/heck |
| 235 | `hermit-abi` | 0.5.3 | `MIT OR Apache-2.0` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/hermit-os/hermit-rs |
| 236 | `hex` | 0.4.3 | `MIT OR Apache-2.0` | Copyright (c) 2013-2014 The Rust Project Developers.; Copyright (c) 2015-2020 The rust-hex Developers | https://github.com/KokaKiwi/rust-hex |
| 237 | `hkdf` | 0.13.0 | `MIT OR Apache-2.0` | Copyright (c) 2015-2018 Vlad Filippov; Copyright (c) 2018-2021 RustCrypto Developers | https://github.com/RustCrypto/KDFs/ |
| 238 | `hmac` | 0.13.0 | `MIT OR Apache-2.0` | Copyright (c) 2017 Artyom Pavlov | https://github.com/RustCrypto/MACs |
| 239 | `http` | 1.6.0 | `MIT OR Apache-2.0` | Copyright 2017 http-rs authors; Copyright (c) 2017 http-rs authors | https://github.com/hyperium/http |
| 240 | `http-body` | 1.1.0 | `MIT` | Copyright (c) 2019-2026 Sean McArthur & Hyper Contributors | https://github.com/hyperium/http-body |
| 241 | `http-body-util` | 0.1.5 | `MIT` | Copyright (c) 2019-2026 Sean McArthur & Hyper Contributors | https://github.com/hyperium/http-body |
| 242 | `httparse` | 1.10.1 | `MIT OR Apache-2.0` | Copyright (c) 2015-2025 Sean McArthur | https://github.com/seanmonstar/httparse |
| 243 | `hybrid-array` | 0.4.16 | `MIT OR Apache-2.0` | Copyright (c) 2022-2026 The RustCrypto Project Developers | https://github.com/RustCrypto/hybrid-array |
| 244 | `hyper` | 1.13.1 | `MIT` | Copyright (c) 2014-2026 Sean McArthur | https://github.com/hyperium/hyper |
| 245 | `hyper-rustls` | 0.27.11 | `Apache-2.0 OR ISC OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/rustls/hyper-rustls |
| 246 | `hyper-util` | 0.1.22 | `MIT` | Copyright (c) 2023-2025 Sean McArthur | https://github.com/hyperium/hyper-util |
| 247 | `icu_collections` | 2.4.0 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 248 | `icu_locale_core` | 2.4.0 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 249 | `icu_locale_fallback` | 2.4.0 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 250 | `icu_locale_fallback_data` | 2.4.0 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 251 | `icu_normalizer` | 2.4.0 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 252 | `icu_normalizer_data` | 2.4.0 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 253 | `icu_properties` | 2.4.0 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 254 | `icu_properties_data` | 2.4.0 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 255 | `icu_provider` | 2.4.0 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 256 | `icu_segmenter` | 2.4.0 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 257 | `icu_segmenter_data` | 2.4.0 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 258 | `id-arena` | 2.3.0 | `MIT/Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/fitzgen/id-arena |
| 259 | `idna` | 1.1.0 | `MIT OR Apache-2.0` | Copyright (c) 2013-2025 The rust-url developers | https://github.com/servo/rust-url/ |
| 260 | `idna_adapter` | 1.2.2 | `Apache-2.0 OR MIT` | Copyright (c) The rust-url developers | https://github.com/hsivonen/idna_adapter |
| 261 | `image` | 0.25.10 | `MIT OR Apache-2.0` | The image-rs Developers（Cargo authors） | https://github.com/image-rs/image |
| 262 | `image-webp` | 0.2.5 | `MIT OR Apache-2.0` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/image-rs/image-webp |
| 263 | `imagesize` | 0.15.0 | `MIT` | Copyright (c) 2017 Maiddog | https://github.com/Roughsketch/imagesize |
| 264 | `imgref` | 1.12.3 | `CC0-1.0 OR Apache-2.0` | Kornel Lesiński &lt;kornel@geekhood.net&gt;（Cargo authors） | https://github.com/kornelski/imgref |
| 265 | `indexmap` | 2.15.0 | `Apache-2.0 OR MIT` | Copyright (c) 2016--2017 | https://github.com/indexmap-rs/indexmap |
| 266 | `inout` | 0.2.6 | `MIT OR Apache-2.0` | Copyright (c) 2022-2025 The RustCrypto Project Developers; Copyright (c) 2022 Artyom Pavlov | https://github.com/RustCrypto/utils |
| 267 | `interpolate_name` | 0.2.4 | `MIT` | Copyright (c) 2018 Luca Barbato | https://github.com/lu-zero/interpolate_name |
| 268 | `inventory` | 0.3.27 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/inventory |
| 269 | `ipnet` | 2.12.3 | `MIT OR Apache-2.0` | Copyright 2017 Juniper Networks, Inc. | https://github.com/krisprice/ipnet |
| 270 | `is-docker` | 0.2.0 | `MIT` | Copyright (c) 2023 Sean Larkin | https://github.com/TheLarkInn/is-docker |
| 271 | `is-wsl` | 0.4.0 | `MIT` | Copyright (c) 2023 Sean Larkin | https://github.com/TheLarkInn/is-wsl |
| 272 | `itertools` | 0.14.0 | `MIT OR Apache-2.0` | Copyright (c) 2015 | https://github.com/rust-itertools/itertools |
| 273 | `itoa` | 1.0.19 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/itoa |
| 274 | `jiff` | 0.2.46 | `Unlicense OR MIT` | Copyright (c) 2015 Andrew Gallant | https://github.com/BurntSushi/jiff |
| 275 | `jiff-core` | 0.1.8 | `Unlicense OR MIT` | Copyright (c) 2015 Andrew Gallant | https://github.com/BurntSushi/jiff |
| 276 | `jiff-static` | 0.2.46 | `Unlicense OR MIT` | Copyright (c) 2015 Andrew Gallant | https://github.com/BurntSushi/jiff |
| 277 | `jiff-tzdb` | 0.1.10 | `Unlicense OR MIT` | Copyright (c) 2015 Andrew Gallant | https://github.com/BurntSushi/jiff |
| 278 | `jiff-tzdb-platform` | 0.1.3 | `Unlicense OR MIT` | Copyright (c) 2015 Andrew Gallant | https://github.com/BurntSushi/jiff |
| 279 | `jni` | 0.22.5 | `MIT OR Apache-2.0` | jni team（Cargo authors） | https://github.com/jni-rs/jni-rs |
| 280 | `jni-macros` | 0.22.5 | `MIT OR Apache-2.0` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/jni-rs/jni-rs |
| 281 | `jni-sys` | 0.3.1 | `MIT OR Apache-2.0` | Copyright (c) 2015 The rust-jni-sys Developers | https://github.com/jni-rs/jni-sys |
| 282 | `jni-sys` | 0.4.1 | `MIT OR Apache-2.0` | Copyright (c) 2015 The rust-jni-sys Developers | https://github.com/jni-rs/jni-sys |
| 283 | `jni-sys-macros` | 0.4.1 | `MIT OR Apache-2.0` | Robert Bragg &lt;robert@sixbynine.org&gt;（Cargo authors） | https://github.com/jni-rs/jni-sys |
| 284 | `jobserver` | 0.1.36 | `MIT OR Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/rust-lang/jobserver-rs |
| 285 | `js-sys` | 0.3.107 | `MIT OR Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys |
| 286 | `khronos-egl` | 6.0.0 | `MIT/Apache-2.0` | Timothée Haudebourg &lt;author@haudebourg.net&gt;; Sean Kerr &lt;sean@metatomic.io&gt;（Cargo authors） | https://github.com/timothee-haudebourg/khronos-egl |
| 287 | `khronos_api` | 3.1.0 | `Apache-2.0` | Brendan Zabarauskas &lt;bjzaba@yahoo.com.au&gt;; Corey Richardson; Arseny Kapoulkine; Pierre Krieger &lt;pierre.krieger1708@gmail.com&gt;（Cargo authors） | https://github.com/brendanzab/gl-rs/ |
| 288 | `kurbo` | 0.13.2 | `Apache-2.0 OR MIT` | Copyright (c) 2018 Raph Levien | https://github.com/linebender/kurbo |
| 289 | `lazy_static` | 1.5.1 | `MIT OR Apache-2.0` | Marvin Löbel &lt;loebel.marvin@gmail.com&gt;（Cargo authors） | https://github.com/rust-lang-nursery/lazy-static.rs |
| 290 | `leb128` | 0.2.7 | `MIT OR Apache-2.0` | Copyright (c) 2015 The Rust Project Developers | https://github.com/gimli-rs/leb128 |
| 291 | `leb128fmt` | 0.1.0 | `MIT OR Apache-2.0` | Bryant Luk &lt;code@bryantluk.com&gt;（Cargo authors） | https://github.com/bluk/leb128fmt |
| 292 | `lebe` | 0.5.3 | `BSD-3-Clause` | Copyright (c) 2022 Contributors to the lebe Project. All rights reserved. | https://github.com/johannesvollmer/lebe |
| 293 | `libc` | 0.2.192 | `MIT OR Apache-2.0` | Copyright (c) The Rust Project Developers | https://github.com/rust-lang/libc |
| 294 | `libfuzzer-sys` | 0.4.13 | `(MIT OR Apache-2.0) AND NCSA` | Copyright (c) 2010 The Rust Project Developers | https://github.com/rust-fuzz/libfuzzer |
| 295 | `libloading` | 0.8.9 | `ISC` | Copyright © 2015, Simonas Kazlauskas | https://github.com/nagisa/rust_libloading/ |
| 296 | `libm` | 0.2.16 | `MIT` | Copyright (c) 2018 Jorge Aparicio; Copyright © 2005-2020 Rich Felker, et al.; Copyright © 1993,2004 Sun Microsystems or; Copyright © 2003-2011 David Schultz or | https://github.com/rust-lang/compiler-builtins |
| 297 | `libredox` | 0.1.25 | `MIT` | Copyright (c) 2023 4lDO2 | https://gitlab.redox-os.org/redox-os/libredox.git |
| 298 | `linebender_resource_handle` | 0.1.1 | `Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/linebender/raw_resource_handle |
| 299 | `link-section` | 0.19.5 | `Apache-2.0 OR MIT` | Matt Mastracci &lt;matthew@mastracci.com&gt;（Cargo authors） | https://github.com/mmastrac/linktime |
| 300 | `linktime-proc-macro` | 0.2.3 | `Apache-2.0 OR MIT` | Matt Mastracci &lt;matthew@mastracci.com&gt;（Cargo authors） | https://github.com/mmastrac/linktime |
| 301 | `linux-raw-sys` | 0.12.1 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | Dan Gohman &lt;dev@sunfishcode.online&gt;（Cargo authors） | https://github.com/sunfishcode/linux-raw-sys |
| 302 | `litemap` | 0.8.3 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 303 | `litrs` | 1.1.0 | `MIT OR Apache-2.0` | Copyright (c) 2020 Project Developers | https://github.com/LukasKalbertodt/litrs |
| 304 | `lock_api` | 0.4.14 | `MIT OR Apache-2.0` | Copyright (c) 2016 The Rust Project Developers | https://github.com/Amanieu/parking_lot |
| 305 | `lofty` | 0.26.0 | `MIT OR Apache-2.0` | Serial &lt;69764315+Serial-ATA@users.noreply.github.com&gt;（Cargo authors） | https://github.com/Serial-ATA/lofty-rs |
| 306 | `lofty_attr` | 0.14.0 | `MIT OR Apache-2.0` | Serial &lt;69764315+Serial-ATA@users.noreply.github.com&gt;（Cargo authors） | https://github.com/Serial-ATA/lofty-rs |
| 307 | `log` | 0.4.35 | `MIT OR Apache-2.0` | Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-lang/log |
| 308 | `loop9` | 0.1.5 | `MIT` | © Kornel Lesiński | https://gitlab.com/kornelski/loop9.git |
| 309 | `lyon_geom` | 1.0.20 | `MIT OR Apache-2.0` | Nicolas Silva &lt;nical@fastmail.com&gt;（Cargo authors） | https://github.com/nical/lyon |
| 310 | `lyon_path` | 1.0.19 | `MIT OR Apache-2.0` | Nicolas Silva &lt;nical@fastmail.com&gt;（Cargo authors） | https://github.com/nical/lyon |
| 311 | `mac-notification-sys` | 0.6.16 | `MIT/Apache-2.0` | Felix Döring &lt;development@felixdoering.com&gt;; Hendrik Sollich &lt;hendrik@hoodie.de&gt;（Cargo authors） | https://github.com/h4llow3En/mac-notification-sys |
| 312 | `mach2` | 0.6.0 | `BSD-2-Clause OR MIT OR Apache-2.0` | Copyright (c) 2019 Nick Fitzgerald, 2021 Yuki Okushi | https://github.com/JohnTitor/mach2 |
| 313 | `macro_rules_attribute` | 0.2.3 | `Apache-2.0 OR MIT OR Zlib` | Daniel Henry-Mantilla &lt;daniel.henry.mantilla@gmail.com&gt;（Cargo authors） | https://github.com/danielhenrymantilla/macro_rules_attribute-rs |
| 314 | `macro_rules_attribute-proc_macro` | 0.2.3 | `Apache-2.0 OR MIT OR Zlib` | Daniel Henry-Mantilla &lt;daniel.henry.mantilla@gmail.com&gt;（Cargo authors） | https://github.com/danielhenrymantilla/macro_rules_attribute-rs |
| 315 | `maybe-rayon` | 0.1.1 | `MIT` | Copyright (c) 2021 Joshua Holmer | https://github.com/shssoichiro/maybe-rayon |
| 316 | `md-5` | 0.11.0 | `MIT OR Apache-2.0` | Copyright (c) 2016-2026 The RustCrypto Project Developers; Copyright (c) 2016 Artyom Pavlov; Copyright (c) 2009-2013 Mozilla Foundation; Copyright (c) 2006-2009 Graydon Hoare | https://github.com/RustCrypto/hashes |
| 317 | `memchr` | 2.8.4 | `Unlicense OR MIT` | Copyright (c) 2015 Andrew Gallant | https://github.com/BurntSushi/memchr |
| 318 | `memfd` | 0.6.6 | `MIT OR Apache-2.0` | Luca Bruno &lt;lucab@lucabruno.net&gt;; Simonas Kazlauskas &lt;memfd@kazlauskas.me&gt;（Cargo authors） | https://github.com/lucab/memfd-rs |
| 319 | `memmap2` | 0.9.12 | `MIT OR Apache-2.0` | Copyright (c) 2020 Yevhenii Reizner; Copyright (c) 2015 Dan Burkert | https://github.com/RazrFalcon/memmap2-rs |
| 320 | `memoffset` | 0.9.1 | `MIT` | Copyright (c) 2017 Gilad Naaman | https://github.com/Gilnaa/memoffset |
| 321 | `miniz_oxide` | 0.8.9 | `MIT OR Zlib OR Apache-2.0` | Copyright 2013-2014 RAD Game Tools and Valve Software; Copyright 2010-2014 Rich Geldreich and Tenacious Software LLC; Copyright (c) 2017 Frommi; Copyright (c) 2017-2024 oyvindln | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |
| 322 | `miniz_oxide` | 0.9.1 | `MIT OR Zlib OR Apache-2.0` | Copyright 2013-2014 RAD Game Tools and Valve Software; Copyright 2010-2014 Rich Geldreich and Tenacious Software LLC; Copyright (c) 2017 Frommi; Copyright (c) 2017-2024 oyvindln | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |
| 323 | `mio` | 1.2.6 | `MIT` | Copyright (c) 2014 Carl Lerche and other MIO contributors | https://github.com/tokio-rs/mio |
| 324 | `moxcms` | 0.8.2 | `BSD-3-Clause OR Apache-2.0` | Copyright 2024 Radzivon Bartoshyk; Copyright (c) Radzivon Bartoshyk. All rights reserved. | https://github.com/awxkee/moxcms.git |
| 325 | `multiversion` | 0.8.1 | `MIT OR Apache-2.0` | Copyright 2019 Caleb Zulawski | https://github.com/calebzulawski/multiversion |
| 326 | `multiversion-macros` | 0.8.1 | `MIT OR Apache-2.0` | Copyright 2019 Caleb Zulawski | https://github.com/calebzulawski/multiversion |
| 327 | `multiversion_no_op` | 1.0.0 | `Apache-2.0 OR MIT` | Copyright Mozilla Foundation | https://github.com/hsivonen/multiversion_no_op |
| 328 | `naga` | 31.0.1 | `MIT OR Apache-2.0` | Copyright (c) 2026 The gfx-rs developers | https://github.com/gfx-rs/wgpu |
| 329 | `naga-types` | 31.0.1 | `MIT OR Apache-2.0` | Copyright (c) 2026 The gfx-rs developers | https://github.com/gfx-rs/wgpu |
| 330 | `ndk` | 0.9.0 | `MIT OR Apache-2.0` | The Rust Mobile contributors（Cargo authors） | https://github.com/rust-mobile/ndk |
| 331 | `ndk-context` | 0.1.1 | `MIT OR Apache-2.0` | The Rust Windowing contributors（Cargo authors） | https://github.com/rust-windowing/android-ndk-rs |
| 332 | `ndk-sys` | 0.6.0+11769913 | `MIT OR Apache-2.0` | The Rust Windowing contributors（Cargo authors） | https://github.com/rust-mobile/ndk |
| 333 | `new_debug_unreachable` | 1.0.6 | `MIT` | Copyright (c) 2015 Jonathan Reem | https://github.com/mbrubeck/rust-debug-unreachable |
| 334 | `no_std_io2` | 0.9.4 | `Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/wcampbell0x2a/no-std-io2 |
| 335 | `nom` | 8.0.0 | `MIT` | Copyright (c) 2014-2019 Geoffroy Couprie | https://github.com/rust-bakery/nom |
| 336 | `noop_proc_macro` | 0.3.0 | `MIT` | Copyright (c) 2019 Luca Barbato | https://github.com/lu-zero/noop_proc_macro |
| 337 | `notify-rust` | 4.19.1 | `MIT OR Apache-2.0` | Copyright (c) 2017 Hendrik Sollich | https://github.com/hoodie/notify-rust |
| 338 | `ntapi` | 0.4.3 | `Apache-2.0 OR MIT` | MSxDOS &lt;melcodos@gmail.com&gt;（Cargo authors） | https://github.com/MSxDOS/ntapi |
| 339 | `num` | 0.4.3 | `MIT OR Apache-2.0` | Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-num/num |
| 340 | `num-bigint` | 0.4.8 | `MIT OR Apache-2.0` | Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-num/num-bigint |
| 341 | `num-bigint-dig` | 0.9.1 | `MIT/Apache-2.0` | Copyright (c) 2014 The Rust Project Developers | https://github.com/dignifiedquire/num-bigint |
| 342 | `num-complex` | 0.4.6 | `MIT OR Apache-2.0` | Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-num/num-complex |
| 343 | `num-conv` | 0.2.2 | `MIT OR Apache-2.0` | Copyright (c) Jacob Pratt | https://github.com/jhpratt/num-conv |
| 344 | `num-derive` | 0.4.2 | `MIT OR Apache-2.0` | Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-num/num-derive |
| 345 | `num-integer` | 0.1.47 | `MIT OR Apache-2.0` | Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-num/num-integer |
| 346 | `num-iter` | 0.1.46 | `MIT OR Apache-2.0` | Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-num/num-iter |
| 347 | `num-rational` | 0.4.2 | `MIT OR Apache-2.0` | Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-num/num-rational |
| 348 | `num-traits` | 0.2.19 | `MIT OR Apache-2.0` | Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-num/num-traits |
| 349 | `num_cpus` | 1.17.0 | `MIT OR Apache-2.0` | Copyright (c) 2015-2025 Sean McArthur | https://github.com/seanmonstar/num_cpus |
| 350 | `num_enum` | 0.7.6 | `BSD-3-Clause OR MIT OR Apache-2.0` | Copyright (c) 2018, Daniel Wagner-Hall | https://github.com/illicitonion/num_enum |
| 351 | `num_enum_derive` | 0.7.6 | `BSD-3-Clause OR MIT OR Apache-2.0` | Copyright (c) 2018, Daniel Wagner-Hall | https://github.com/illicitonion/num_enum |
| 352 | `objc-sys` | 0.3.5 | `MIT` | Mads Marquart &lt;mads@marquart.dk&gt;（Cargo authors） | https://github.com/madsmtm/objc2 |
| 353 | `objc2` | 0.5.3 | `MIT` | Steven Sheldon; Mads Marquart &lt;mads@marquart.dk&gt;（Cargo authors） | https://github.com/madsmtm/objc2 |
| 354 | `objc2` | 0.6.5 | `MIT` | Mads Marquart &lt;mads@marquart.dk&gt;（Cargo authors） | https://github.com/madsmtm/objc2 |
| 355 | `objc2-app-kit` | 0.2.2 | `MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 356 | `objc2-app-kit` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 357 | `objc2-audio-toolbox` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 358 | `objc2-avf-audio` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 359 | `objc2-core-audio` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 360 | `objc2-core-audio-types` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 361 | `objc2-core-data` | 0.2.2 | `MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 362 | `objc2-core-foundation` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 363 | `objc2-core-graphics` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 364 | `objc2-core-image` | 0.2.2 | `MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 365 | `objc2-core-text` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 366 | `objc2-core-video` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 367 | `objc2-encode` | 4.1.0 | `MIT` | Mads Marquart &lt;mads@marquart.dk&gt;（Cargo authors） | https://github.com/madsmtm/objc2 |
| 368 | `objc2-foundation` | 0.2.2 | `MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 369 | `objc2-foundation` | 0.3.2 | `MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 370 | `objc2-io-surface` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 371 | `objc2-metal` | 0.2.2 | `MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 372 | `objc2-metal` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 373 | `objc2-quartz-core` | 0.2.2 | `MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 374 | `objc2-quartz-core` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 375 | `objc2-security` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 376 | `objc2-ui-kit` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 377 | `objc2-uniform-type-identifiers` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 378 | `objc2-user-notifications` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/madsmtm/objc2 |
| 379 | `object` | 0.40.0 | `Apache-2.0 OR MIT` | Copyright (c) 2015 The Gimli Developers | https://github.com/gimli-rs/object |
| 380 | `ogg_pager` | 0.8.0 | `MIT OR Apache-2.0` | Serial &lt;69764315+Serial-ATA@users.noreply.github.com&gt;（Cargo authors） | https://github.com/Serial-ATA/lofty-rs |
| 381 | `once_cell` | 1.21.4 | `MIT OR Apache-2.0` | Aleksey Kladov &lt;aleksey.kladov@gmail.com&gt;（Cargo authors） | https://github.com/matklad/once_cell |
| 382 | `oo7` | 0.7.3 | `MIT` | Copyright (c) 2022 Bilal Elmoussaoui, Sophie Herold, Maximiliano Sandoval, Dhanuka Warusadura | https://github.com/linux-credentials/oo7 |
| 383 | `open` | 5.4.5 | `MIT` | Copyright © `2015` `Sebastian Thiel` | https://github.com/Byron/open-rs |
| 384 | `openssl-probe` | 0.2.2 | `MIT OR Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/rustls/openssl-probe |
| 385 | `option-ext` | 0.2.0 | `MPL-2.0` | Simon Ochsenreither &lt;simon@ochsenreither.de&gt;（Cargo authors） | https://github.com/soc/option-ext.git |
| 386 | `ordered-float` | 5.5.1 | `MIT` | Copyright (c) 2015 Jonathan Reem | https://github.com/reem/rust-ordered-float |
| 387 | `ordered-stream` | 0.2.1 | `MIT OR Apache-2.0` | Daniel De Graaf &lt;code@danieldg.net&gt;; Zeeshan Ali Khan &lt;zeenix@z-gala.xyz&gt;（Cargo authors） | https://github.com/z-galaxy/ordered-stream |
| 388 | `parking` | 2.2.1 | `Apache-2.0 OR MIT` | Copyright 2014-2020 The Rust Project Developers | https://github.com/smol-rs/parking |
| 389 | `parking_lot` | 0.12.5 | `MIT OR Apache-2.0` | Copyright (c) 2016 The Rust Project Developers | https://github.com/Amanieu/parking_lot |
| 390 | `parking_lot_core` | 0.9.12 | `MIT OR Apache-2.0` | Copyright (c) 2016 The Rust Project Developers | https://github.com/Amanieu/parking_lot |
| 391 | `paste` | 1.0.15 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/paste |
| 392 | `pastey` | 0.1.1 | `MIT OR Apache-2.0` | Aditya Kumar &lt;git@adityais.dev&gt;; David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/as1100k/pastey |
| 393 | `pastey` | 0.2.3 | `MIT OR Apache-2.0` | Aditya Kumar &lt;git@adityais.dev&gt;; David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/as1100k/pastey |
| 394 | `pathfinder_geometry` | 0.5.1 | `MIT/Apache-2.0` | Patrick Walton &lt;pcwalton@mimiga.net&gt;（Cargo authors） | https://github.com/servo/pathfinder |
| 395 | `pathfinder_simd` | 0.5.7 | `MIT OR Apache-2.0` | Patrick Walton &lt;pcwalton@mimiga.net&gt;（Cargo authors） | https://github.com/servo/pathfinder |
| 396 | `pbkdf2` | 0.13.0 | `MIT OR Apache-2.0` | Copyright (c) 2017 Artyom Pavlov; Copyright (c) 2018-2023 The RustCrypto Project Developers | https://github.com/RustCrypto/password-hashes |
| 397 | `percent-encoding` | 2.3.2 | `MIT OR Apache-2.0` | Copyright (c) 2013-2025 The rust-url developers | https://github.com/servo/rust-url/ |
| 398 | `phf` | 0.13.1 | `MIT` | Copyright (c) 2014-2022 Steven Fackler, Yuki Okushi | https://github.com/rust-phf/rust-phf |
| 399 | `phf_generator` | 0.13.1 | `MIT` | Copyright (c) 2014-2022 Steven Fackler, Yuki Okushi | https://github.com/rust-phf/rust-phf |
| 400 | `phf_macros` | 0.13.1 | `MIT` | Copyright (c) 2014-2022 Steven Fackler, Yuki Okushi | https://github.com/rust-phf/rust-phf |
| 401 | `phf_shared` | 0.13.1 | `MIT` | Copyright (c) 2014-2022 Steven Fackler, Yuki Okushi | https://github.com/rust-phf/rust-phf |
| 402 | `pico-args` | 0.5.0 | `MIT` | Copyright (c) 2019 Yevhenii Reizner | https://github.com/RazrFalcon/pico-args |
| 403 | `pin-project` | 1.2.0 | `Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/taiki-e/pin-project |
| 404 | `pin-project-internal` | 1.2.0 | `Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/taiki-e/pin-project |
| 405 | `pin-project-lite` | 0.2.19 | `Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/taiki-e/pin-project-lite |
| 406 | `piper` | 0.2.5 | `MIT OR Apache-2.0` | Stjepan Glavina &lt;stjepang@gmail.com&gt;; John Nunley &lt;dev@notgull.net&gt;（Cargo authors） | https://github.com/smol-rs/piper |
| 407 | `pkg-config` | 0.3.34 | `MIT OR Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/rust-lang/pkg-config-rs |
| 408 | `png` | 0.18.1 | `MIT OR Apache-2.0` | Copyright (c) 2015 nwin | https://github.com/image-rs/image-png |
| 409 | `polling` | 3.12.0 | `Apache-2.0 OR MIT` | Stjepan Glavina &lt;stjepang@gmail.com&gt;; John Nunley &lt;dev@notgull.net&gt;（Cargo authors） | https://github.com/smol-rs/polling |
| 410 | `pollster` | 0.4.0 | `Apache-2.0/MIT` | Copyright (c) 2020-2021 Joshua Barretto | https://github.com/zesterer/pollster |
| 411 | `pollster` | 1.0.3 | `MIT OR Apache-2.0` | Copyright (c) 2020-2021 Joshua Barretto | https://github.com/zesterer/pollster |
| 412 | `polycool` | 0.4.0 | `MIT OR Apache-2.0` | Copyright (c) 2018 Raph Levien | https://github.com/linebender/kurbo |
| 413 | `portable-atomic` | 1.15.0 | `Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/taiki-e/portable-atomic |
| 414 | `portable-atomic-util` | 0.2.8 | `Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/taiki-e/portable-atomic-util |
| 415 | `postcard` | 1.2.0 | `MIT OR Apache-2.0` | Copyright (c) 2019 Anthony James Munns | https://github.com/jamesmunns/postcard |
| 416 | `potential_utf` | 0.1.6 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 417 | `powerfmt` | 0.2.1 | `MIT OR Apache-2.0` | Copyright 2023 Jacob Pratt et al.; Copyright (c) 2023 Jacob Pratt et al. | https://github.com/jhpratt/powerfmt |
| 418 | `ppv-lite86` | 0.2.21 | `MIT OR Apache-2.0` | Copyright 2019 The CryptoCorrosion Contributors; Copyright (c) 2019 The CryptoCorrosion Contributors | https://github.com/cryptocorrosion/cryptocorrosion |
| 419 | `presser` | 0.3.1 | `MIT OR Apache-2.0` | Copyright (c) 2019 Embark Studios | https://github.com/EmbarkStudios/presser |
| 420 | `primal-check` | 0.3.4 | `MIT OR Apache-2.0` | Copyright (c) 2014 Huon Wilson | https://github.com/huonw/primal |
| 421 | `proc-macro-crate` | 3.5.0 | `MIT OR Apache-2.0` | Bastian Köcher &lt;git@kchr.de&gt;（Cargo authors） | https://github.com/bkchr/proc-macro-crate |
| 422 | `proc-macro2` | 1.0.107 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;; Alex Crichton &lt;alex@alexcrichton.com&gt;（Cargo authors） | https://github.com/dtolnay/proc-macro2 |
| 423 | `profiling` | 1.0.18 | `MIT OR Apache-2.0` | Philip Degarmo &lt;aclysma@gmail.com&gt;（Cargo authors） | https://github.com/aclysma/profiling |
| 424 | `profiling-procmacros` | 1.0.18 | `MIT OR Apache-2.0` | Philip Degarmo &lt;aclysma@gmail.com&gt;（Cargo authors） | https://github.com/aclysma/profiling |
| 425 | `pulley-interpreter` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | The Pulley Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime/tree/main/pulley |
| 426 | `pulley-macros` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/bytecodealliance/wasmtime/tree/main/pulley/macros |
| 427 | `pxfm` | 0.2.2 | `BSD-3-Clause OR Apache-2.0` | Copyright 2024 Radzivon Bartoshyk; Copyright (c) Radzivon Bartoshyk. All rights reserved. | https://github.com/awxkee/pxfm |
| 428 | `qoi` | 0.4.1 | `MIT/Apache-2.0` | Copyright (c) 2022 Ivan Smirnov | https://github.com/aldanor/qoi-rust |
| 429 | `quick-error` | 2.0.1 | `MIT/Apache-2.0` | Copyright (c) 2015 The quick-error Developers | http://github.com/tailhook/quick-error |
| 430 | `quick-xml` | 0.41.0 | `MIT` | Copyright (c) 2016 Johann Tuffe | https://github.com/tafia/quick-xml |
| 431 | `quote` | 1.0.47 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/quote |
| 432 | `r-efi` | 5.3.0 | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | Copyright (C) 2017-2023 Red Hat, Inc.; Copyright (C) 2019-2023 Microsoft Corporation; Copyright (C) 2022-2023 David Rheinsberg | https://github.com/r-efi/r-efi |
| 433 | `r-efi` | 7.2.0 | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | Copyright (C) 2017-2023 Red Hat, Inc.; Copyright (C) 2019-2023 Microsoft Corporation; Copyright (C) 2022-2023 David Rheinsberg | https://github.com/r-efi/r-efi |
| 434 | `rand` | 0.10.5 | `MIT OR Apache-2.0` | Copyright 2018 Developers of the Rand project; Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-random/rand |
| 435 | `rand` | 0.8.8 | `MIT OR Apache-2.0` | Copyright 2018 Developers of the Rand project; Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-random/rand |
| 436 | `rand` | 0.9.5 | `MIT OR Apache-2.0` | Copyright 2018 Developers of the Rand project; Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-random/rand |
| 437 | `rand_chacha` | 0.3.1 | `MIT OR Apache-2.0` | Copyright 2018 Developers of the Rand project; Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-random/rand |
| 438 | `rand_chacha` | 0.9.0 | `MIT OR Apache-2.0` | Copyright 2018 Developers of the Rand project; Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-random/rand |
| 439 | `rand_core` | 0.10.1 | `MIT OR Apache-2.0` | Copyright (c) 2018-2026 The Rand Project Developers | https://github.com/rust-random/rand_core |
| 440 | `rand_core` | 0.6.4 | `MIT OR Apache-2.0` | Copyright 2018 Developers of the Rand project; Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-random/rand |
| 441 | `rand_core` | 0.9.5 | `MIT OR Apache-2.0` | Copyright 2018 Developers of the Rand project; Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-random/rand |
| 442 | `range-alloc` | 0.1.5 | `MIT OR Apache-2.0` | Copyright (c) 2023 The gfx-rs developers | https://github.com/gfx-rs/range-alloc |
| 443 | `rangemap` | 1.10.0 | `MIT/Apache-2.0` | Copyright 2019 Jeffrey Parsons | https://github.com/jeffparsons/rangemap |
| 444 | `rav1e` | 0.8.1 | `BSD-2-Clause` | Copyright (c) 2017-2023, the rav1e contributors | https://github.com/xiph/rav1e/ |
| 445 | `ravif` | 0.13.0 | `BSD-3-Clause` | Copyright (c) 2020, Kornel | https://github.com/kornelski/cavif-rs |
| 446 | `raw-window-handle` | 0.6.2 | `MIT OR Apache-2.0 OR Zlib` | Copyright (c) 2019 Osspial; Copyright (c) 2020 Osspial | https://github.com/rust-windowing/raw-window-handle |
| 447 | `raw-window-metal` | 1.1.0 | `MIT OR Apache-2.0` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/rust-windowing/raw-window-metal |
| 448 | `rayon` | 1.12.0 | `MIT OR Apache-2.0` | Copyright (c) 2010 The Rust Project Developers | https://github.com/rayon-rs/rayon |
| 449 | `rayon-core` | 1.13.0 | `MIT OR Apache-2.0` | Copyright (c) 2010 The Rust Project Developers | https://github.com/rayon-rs/rayon |
| 450 | `read-fonts` | 0.37.0 | `MIT OR Apache-2.0` | Copyright 2019 Colin Rothfels; Copyright (c) 2019 Colin Rothfels | https://github.com/googlefonts/fontations |
| 451 | `read-fonts` | 0.41.0 | `MIT OR Apache-2.0` | Copyright 2019 Fontations Developers; Copyright (c) 2019 Fontations Developers | https://github.com/googlefonts/fontations |
| 452 | `read-fonts` | 0.47.0 | `MIT OR Apache-2.0` | Copyright 2019 Fontations Developers; Copyright (c) 2019 Fontations Developers | https://github.com/googlefonts/fontations |
| 453 | `redox_syscall` | 0.5.18 | `MIT` | Copyright (c) 2017 Redox OS Developers | https://gitlab.redox-os.org/redox-os/syscall |
| 454 | `redox_users` | 0.5.3 | `MIT` | Copyright (c) 2017 Jose Narvaez | https://gitlab.redox-os.org/redox-os/users |
| 455 | `ref-cast` | 1.0.27 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/ref-cast |
| 456 | `ref-cast-impl` | 1.0.27 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/ref-cast |
| 457 | `regalloc2` | 0.15.4 | `Apache-2.0 WITH LLVM-exception` | Chris Fallin &lt;chris@cfallin.org&gt;; Mozilla SpiderMonkey Developers（Cargo authors） | https://github.com/bytecodealliance/regalloc2 |
| 458 | `regex` | 1.13.2 | `MIT OR Apache-2.0` | Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-lang/regex |
| 459 | `regex-automata` | 0.4.19 | `MIT OR Apache-2.0` | Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-lang/regex |
| 460 | `regex-syntax` | 0.8.12 | `MIT OR Apache-2.0` | Copyright (c) 2014 The Rust Project Developers | https://github.com/rust-lang/regex |
| 461 | `renderdoc-sys` | 1.1.0 | `MIT OR Apache-2.0` | Copyright (c) 2022 Eyal Kalderon | https://github.com/ebkalderon/renderdoc-rs |
| 462 | `reqwest` | 0.13.5 | `MIT OR Apache-2.0` | Copyright 2016 Sean McArthur; Copyright (c) 2016-2026 Sean McArthur | https://github.com/seanmonstar/reqwest |
| 463 | `resvg` | 0.49.0 | `Apache-2.0 OR MIT` | Copyright 2017 the Resvg Authors | https://github.com/linebender/resvg |
| 464 | `rfd` | 0.18.0 | `MIT` | Copyright (c) 2022 Bartłomiej Maryńczak | https://github.com/PolyMeilex/rfd |
| 465 | `rgb` | 0.8.53 | `MIT` | Copyright (c) 2019 Kornel | https://github.com/kornelski/rust-rgb |
| 466 | `ring` | 0.17.14 | `Apache-2.0 AND ISC` | Copyright (c) 2009 The Go Authors. All rights reserved.; Copyright 2015 The Chromium Authors. All rights reserved.; Copyright 2015-2025 Brian Smith. | https://github.com/briansmith/ring |
| 467 | `rodio` | 0.23.0 | `MIT OR Apache-2.0` | Copyright (c) The Rodio Project Contributors | https://github.com/RustAudio/rodio |
| 468 | `roxmltree` | 0.21.3 | `MIT OR Apache-2.0` | Copyright (c) 2018 Yevhenii Reizner | https://github.com/RazrFalcon/roxmltree |
| 469 | `rustc-demangle` | 0.1.28 | `MIT/Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/rust-lang/rustc-demangle |
| 470 | `rustc-hash` | 1.1.0 | `Apache-2.0/MIT` | The Rust Project Developers（Cargo authors） | https://github.com/rust-lang-nursery/rustc-hash |
| 471 | `rustc-hash` | 2.1.5 | `Apache-2.0 OR MIT` | The Rust Project Developers（Cargo authors） | https://github.com/rust-lang/rustc-hash |
| 472 | `rustc_version` | 0.4.1 | `MIT OR Apache-2.0` | Copyright (c) 2016 The Rust Project Developers | https://github.com/djc/rustc-version-rs |
| 473 | `rustfft` | 6.4.1 | `MIT OR Apache-2.0` | Copyright (c) 2015 The RustFFT Developers | https://github.com/ejmahler/RustFFT |
| 474 | `rustix` | 1.1.6 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | Dan Gohman &lt;dev@sunfishcode.online&gt;; Jakub Konka &lt;kubkon@jakubkonka.com&gt;（Cargo authors） | https://github.com/bytecodealliance/rustix |
| 475 | `rustix-linux-procfs` | 0.1.1 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | Dan Gohman &lt;dev@sunfishcode.online&gt;（Cargo authors） | https://github.com/sunfishcode/rustix-linux-procfs |
| 476 | `rustls` | 0.23.49 | `Apache-2.0 OR ISC OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/rustls/rustls |
| 477 | `rustls-native-certs` | 0.8.5 | `Apache-2.0 OR ISC OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/rustls/rustls-native-certs |
| 478 | `rustls-pki-types` | 1.16.0 | `MIT OR Apache-2.0` | Copyright 2023 Dirkjan Ochtman | https://github.com/rustls/pki-types |
| 479 | `rustls-platform-verifier` | 0.7.1 | `MIT OR Apache-2.0` | Copyright (c) 2022 1Password | https://github.com/rustls/rustls-platform-verifier |
| 480 | `rustls-platform-verifier-android` | 0.2.0 | `MIT OR Apache-2.0` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/rustls/rustls-platform-verifier |
| 481 | `rustls-webpki` | 0.103.17 | `ISC` | Copyright 2015 Brian Smith. | https://github.com/rustls/webpki |
| 482 | `rustversion` | 1.0.23 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/rustversion |
| 483 | `ryu` | 1.0.23 | `Apache-2.0 OR BSL-1.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/ryu |
| 484 | `same-file` | 1.0.6 | `Unlicense/MIT` | Copyright (c) 2017 Andrew Gallant | https://github.com/BurntSushi/same-file |
| 485 | `schannel` | 0.1.31 | `MIT` | Copyright (c) 2015 steffengy | https://github.com/steffengy/schannel-rs |
| 486 | `schemars` | 1.2.3 | `MIT` | Copyright (c) 2019 Graham Esau | https://github.com/GREsau/schemars |
| 487 | `schemars_derive` | 1.2.3 | `MIT` | Copyright (c) 2019 Graham Esau | https://github.com/GREsau/schemars |
| 488 | `scoped-tls` | 1.0.1 | `MIT/Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/alexcrichton/scoped-tls |
| 489 | `scopeguard` | 1.2.0 | `MIT OR Apache-2.0` | Copyright (c) 2016-2019 Ulrik Sverdrup "bluss" and scopeguard developers | https://github.com/bluss/scopeguard |
| 490 | `seahash` | 4.1.0 | `MIT` | ticki &lt;ticki@users.noreply.github.com&gt;; Tom Almeida &lt;tom@tommoa.me&gt;（Cargo authors） | https://gitlab.redox-os.org/redox-os/seahash |
| 491 | `security-framework` | 3.7.0 | `MIT OR Apache-2.0` | Copyright (c) 2015 Steven Fackler | https://github.com/kornelski/rust-security-framework |
| 492 | `security-framework-sys` | 2.17.0 | `MIT OR Apache-2.0` | Copyright (c) 2015 Steven Fackler | https://github.com/kornelski/rust-security-framework |
| 493 | `self_cell` | 1.3.0 | `Apache-2.0 OR GPL-2.0-only` | Copyright (C) 1989, 1991 Free Software Foundation, Inc., | https://github.com/Voultapher/self_cell |
| 494 | `semver` | 1.0.28 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/semver |
| 495 | `serde` | 1.0.230 | `MIT OR Apache-2.0` | Erick Tryzelaar &lt;erick.tryzelaar@gmail.com&gt;; David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/serde-rs/serde |
| 496 | `serde_bytes` | 0.11.19 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/serde-rs/bytes |
| 497 | `serde_core` | 1.0.230 | `MIT OR Apache-2.0` | Erick Tryzelaar &lt;erick.tryzelaar@gmail.com&gt;; David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/serde-rs/serde |
| 498 | `serde_derive` | 1.0.230 | `MIT OR Apache-2.0` | Erick Tryzelaar &lt;erick.tryzelaar@gmail.com&gt;; David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/serde-rs/serde |
| 499 | `serde_derive_internals` | 0.30.0 | `MIT OR Apache-2.0` | Erick Tryzelaar &lt;erick.tryzelaar@gmail.com&gt;; David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/serde-rs/serde |
| 500 | `serde_json` | 1.0.157 | `MIT OR Apache-2.0` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/serde-rs/json |
| 501 | `serde_repr` | 0.1.21 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/serde-repr |
| 502 | `serde_spanned` | 0.6.9 | `MIT OR Apache-2.0` | Copyright (c) Individual contributors | https://github.com/toml-rs/toml |
| 503 | `serde_spanned` | 1.1.3 | `MIT OR Apache-2.0` | Copyright Individual contributors; Copyright (c) Individual contributors | https://github.com/toml-rs/toml |
| 504 | `serde_urlencoded` | 0.7.1 | `MIT/Apache-2.0` | Copyright (c) 2016 Anthony Ramine | https://github.com/nox/serde_urlencoded |
| 505 | `sha1_smol` | 1.0.1 | `BSD-3-Clause` | Copyright (c) 2018, the respective contributors, as shown by the AUTHORS file.; Copyright (c) 2006-2009 Graydon Hoare; Copyright (c) 2009-2013 Mozilla Foundation | https://github.com/mitsuhiko/sha1-smol |
| 506 | `sha2` | 0.10.9 | `MIT OR Apache-2.0` | Copyright (c) 2006-2009 Graydon Hoare; Copyright (c) 2009-2013 Mozilla Foundation; Copyright (c) 2016 Artyom Pavlov | https://github.com/RustCrypto/hashes |
| 507 | `sha2` | 0.11.3 | `MIT OR Apache-2.0` | Copyright (c) 2016-2026 The RustCrypto Project Developers; Copyright (c) 2016 Artyom Pavlov; Copyright (c) 2009-2013 Mozilla Foundation; Copyright (c) 2006-2009 Graydon Hoare | https://github.com/RustCrypto/hashes |
| 508 | `shlex` | 2.0.1 | `MIT OR Apache-2.0` | Copyright 2015 Nicholas Allegra (comex).; Copyright (c) 2015 Nicholas Allegra (comex). | https://github.com/comex/rust-shlex |
| 509 | `signal-hook-registry` | 1.4.9 | `MIT OR Apache-2.0` | Copyright (c) 2017 tokio-jsonrpc developers | https://github.com/vorner/signal-hook |
| 510 | `simd-adler32` | 0.3.10 | `MIT` | Marvin Countryman &lt;me@maar.vin&gt;（Cargo authors） | https://github.com/mcountryman/simd-adler32 |
| 511 | `simd_cesu8` | 1.2.1 | `Apache-2.0 OR MIT` | Sean C. Roach &lt;me@seancroach.dev&gt;（Cargo authors） | https://github.com/seancroach/simd_cesu8 |
| 512 | `simd_helpers` | 0.1.1 | `MIT` | Copyright (c) 2019 Luca Barbato | https://github.com/lu-zero/simd_helpers |
| 513 | `simdutf8` | 0.1.5 | `MIT OR Apache-2.0` | Hans Kratz &lt;hans@appfour.com&gt;（Cargo authors） | https://github.com/rusticstuff/simdutf8 |
| 514 | `simplecss` | 0.2.2 | `Apache-2.0 OR MIT` | Copyright (c) 2018 Reizner Evgeniy | https://github.com/linebender/simplecss |
| 515 | `siphasher` | 1.0.5 | `MIT OR Apache-2.0` | Copyright 2012-2016 The Rust Project Developers.; Copyright 2016-2026 Frank Denis. | https://github.com/jedisct1/rust-siphash |
| 516 | `skrifa` | 0.40.0 | `MIT OR Apache-2.0` | Copyright 2019 Colin Rothfels; Copyright (c) 2019 Colin Rothfels | https://github.com/googlefonts/fontations |
| 517 | `skrifa` | 0.44.0 | `MIT OR Apache-2.0` | Copyright 2019 Fontations Developers; Copyright (c) 2019 Fontations Developers | https://github.com/googlefonts/fontations |
| 518 | `skrifa` | 0.50.0 | `MIT OR Apache-2.0` | Copyright 2019 Fontations Developers; Copyright (c) 2019 Fontations Developers | https://github.com/googlefonts/fontations |
| 519 | `slab` | 0.4.12 | `MIT` | Copyright (c) 2019 Carl Lerche | https://github.com/tokio-rs/slab |
| 520 | `slotmap` | 1.1.1 | `Zlib` | Orson Peters &lt;orsonpeters@gmail.com&gt;（Cargo authors） | https://github.com/orlp/slotmap |
| 521 | `smallvec` | 1.16.7 | `MIT OR Apache-2.0` | Copyright (c) 2018 The Servo Project Developers | https://github.com/smallvec/smallvec |
| 522 | `smol` | 2.0.2 | `Apache-2.0 OR MIT` | Stjepan Glavina &lt;stjepang@gmail.com&gt;（Cargo authors） | https://github.com/smol-rs/smol |
| 523 | `smol_str` | 0.3.7 | `MIT OR Apache-2.0` | Aleksey Kladov &lt;aleksey.kladov@gmail.com&gt;; Lukas Wirth &lt;lukastw97@gmail.com&gt;（Cargo authors） | https://github.com/rust-lang/rust-analyzer/tree/master/lib/smol_str |
| 524 | `socket2` | 0.6.7 | `MIT OR Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/rust-lang/socket2 |
| 525 | `spin` | 0.10.1 | `MIT` | Copyright (c) 2014 Mathijs van de Nes | https://github.com/mvdnes/spin-rs.git |
| 526 | `spin` | 0.9.9 | `MIT` | Copyright (c) 2014 Mathijs van de Nes | https://github.com/mvdnes/spin-rs.git |
| 527 | `spirv` | 0.4.0+sdk-1.4.341.0 | `Apache-2.0` | Lei Zhang &lt;antiagainst@gmail.com&gt;（Cargo authors） | https://github.com/gfx-rs/rspirv |
| 528 | `stable_deref_trait` | 1.2.1 | `MIT OR Apache-2.0` | Copyright (c) 2017 Robert Grosse | https://github.com/storyyeller/stable_deref_trait |
| 529 | `static_assertions` | 1.1.0 | `MIT OR Apache-2.0` | Copyright (c) 2017 Nikolai Vazquez | https://github.com/nvzqz/static-assertions-rs |
| 530 | `strength_reduce` | 0.2.4 | `MIT OR Apache-2.0` | Copyright (c) 2015 The RustFFT Developers | http://github.com/ejmahler/strength_reduce |
| 531 | `strict-num` | 0.1.1 | `MIT` | Copyright (c) 2022 Yevhenii Reizner | https://github.com/RazrFalcon/strict-num |
| 532 | `strum` | 0.28.0 | `MIT` | Copyright (c) 2019 Peter Glotfelty | https://github.com/Peternator7/strum |
| 533 | `strum_macros` | 0.28.0 | `MIT` | Copyright (c) 2019 Peter Glotfelty | https://github.com/Peternator7/strum |
| 534 | `subtle` | 2.6.1 | `BSD-3-Clause` | Copyright (c) 2016-2017 Isis Agora Lovecruft, Henry de Valence. All rights reserved.; Copyright (c) 2016-2024 Isis Agora Lovecruft. All rights reserved. | https://github.com/dalek-cryptography/subtle |
| 535 | `svg_fmt` | 0.4.5 | `MIT/Apache-2.0` | Nicolas Silva &lt;nical@fastmail.com&gt;（Cargo authors） | https://github.com/nical/rust_debug |
| 536 | `svgtypes` | 0.16.2 | `Apache-2.0 OR MIT` | Copyright (c) 2018 Yevhenii Reizner | https://github.com/linebender/svgtypes |
| 537 | `swash` | 0.2.11 | `Apache-2.0 OR MIT` | Copyright (c) 2020 Chad Brokaw | https://github.com/dfrg/swash |
| 538 | `symphonia` | 0.5.5 | `MPL-2.0` | Philip Deljanov &lt;philip.deljanov@gmail.com&gt;（Cargo authors） | https://github.com/pdeljanov/Symphonia |
| 539 | `symphonia-bundle-flac` | 0.5.5 | `MPL-2.0` | Philip Deljanov &lt;philip.deljanov@gmail.com&gt;（Cargo authors） | https://github.com/pdeljanov/Symphonia |
| 540 | `symphonia-bundle-mp3` | 0.5.5 | `MPL-2.0` | Philip Deljanov &lt;philip.deljanov@gmail.com&gt;（Cargo authors） | https://github.com/pdeljanov/Symphonia |
| 541 | `symphonia-codec-aac` | 0.5.5 | `MPL-2.0` | Philip Deljanov &lt;philip.deljanov@gmail.com&gt;; Kostya Shishkov &lt;kostya.shiskov@gmail.com&gt;（Cargo authors） | https://github.com/pdeljanov/Symphonia |
| 542 | `symphonia-codec-alac` | 0.5.5 | `MPL-2.0` | Philip Deljanov &lt;philip.deljanov@gmail.com&gt;（Cargo authors） | https://github.com/pdeljanov/Symphonia |
| 543 | `symphonia-codec-pcm` | 0.5.5 | `MPL-2.0` | Philip Deljanov &lt;philip.deljanov@gmail.com&gt;（Cargo authors） | https://github.com/pdeljanov/Symphonia |
| 544 | `symphonia-codec-vorbis` | 0.5.5 | `MPL-2.0` | Philip Deljanov &lt;philip.deljanov@gmail.com&gt;（Cargo authors） | https://github.com/pdeljanov/Symphonia |
| 545 | `symphonia-core` | 0.5.5 | `MPL-2.0` | Philip Deljanov &lt;philip.deljanov@gmail.com&gt;（Cargo authors） | https://github.com/pdeljanov/Symphonia |
| 546 | `symphonia-format-isomp4` | 0.5.5 | `MPL-2.0` | Philip Deljanov &lt;philip.deljanov@gmail.com&gt;（Cargo authors） | https://github.com/pdeljanov/Symphonia |
| 547 | `symphonia-format-mkv` | 0.5.5 | `MPL-2.0` | Dariusz Niedoba &lt;dariusz.niedoba@gmail.com&gt;（Cargo authors） | https://github.com/pdeljanov/Symphonia |
| 548 | `symphonia-format-ogg` | 0.5.5 | `MPL-2.0` | Philip Deljanov &lt;philip.deljanov@gmail.com&gt;（Cargo authors） | https://github.com/pdeljanov/Symphonia |
| 549 | `symphonia-format-riff` | 0.5.5 | `MPL-2.0` | Philip Deljanov &lt;philip.deljanov@gmail.com&gt;; dedobbin &lt;dedobbindedobbin@gmail.com&gt;（Cargo authors） | https://github.com/pdeljanov/Symphonia |
| 550 | `symphonia-metadata` | 0.5.5 | `MPL-2.0` | Philip Deljanov &lt;philip.deljanov@gmail.com&gt;（Cargo authors） | https://github.com/pdeljanov/Symphonia |
| 551 | `symphonia-utils-xiph` | 0.5.5 | `MPL-2.0` | Philip Deljanov &lt;philip.deljanov@gmail.com&gt;（Cargo authors） | https://github.com/pdeljanov/Symphonia |
| 552 | `syn` | 2.0.119 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/syn |
| 553 | `syn` | 3.0.10 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/syn |
| 554 | `sync_wrapper` | 1.0.3 | `Apache-2.0` | Actyx AG &lt;developer@actyx.io&gt;（Cargo authors） | https://github.com/Actyx/sync_wrapper |
| 555 | `synstructure` | 0.14.0 | `MIT` | Copyright 2016 Nika Layzell | https://github.com/mystor/synstructure |
| 556 | `sys-locale` | 0.3.2 | `MIT OR Apache-2.0` | Copyright (c) 2021 1Password | https://github.com/1Password/sys-locale |
| 557 | `sysinfo` | 0.31.4 | `MIT` | Copyright (c) 2015 Guillaume Gomez | https://github.com/GuillaumeGomez/sysinfo |
| 558 | `taffy` | 0.16.1 | `MIT` | Alice Cecile &lt;alice.i.cecile@gmail.com&gt;; Johnathan Kelley &lt;jkelleyrtp@gmail.com&gt;; Nico Burns &lt;nico@nicoburns.com&gt;（Cargo authors） | https://github.com/DioxusLabs/taffy |
| 559 | `target-features` | 0.1.6 | `MIT OR Apache-2.0` | Copyright 2022 Caleb Zulawski | https://github.com/calebzulawski/target-features |
| 560 | `target-lexicon` | 0.13.6 | `Apache-2.0 WITH LLVM-exception` | Dan Gohman &lt;sunfish@mozilla.com&gt;（Cargo authors） | https://github.com/bytecodealliance/target-lexicon |
| 561 | `tauri-winrt-notification` | 0.8.1 | `MIT OR Apache-2.0` | Copyright (c) 2017 - Present Tauri Apps Contributors | https://github.com/tauri-apps/winrt-notification |
| 562 | `tempfile` | 3.27.0 | `MIT OR Apache-2.0` | Copyright (c) 2015 Steven Allen | https://github.com/Stebalien/tempfile |
| 563 | `termcolor` | 1.4.1 | `Unlicense OR MIT` | Copyright (c) 2015 Andrew Gallant | https://github.com/BurntSushi/termcolor |
| 564 | `thiserror` | 1.0.69 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/thiserror |
| 565 | `thiserror` | 2.0.21 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/thiserror |
| 566 | `thiserror-impl` | 1.0.69 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/thiserror |
| 567 | `thiserror-impl` | 2.0.21 | `MIT OR Apache-2.0` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/thiserror |
| 568 | `tiff` | 0.11.3 | `MIT` | Copyright (c) 2018 PistonDevelopers | https://github.com/image-rs/image-tiff |
| 569 | `time` | 0.3.55 | `MIT OR Apache-2.0` | Copyright (c) Jacob Pratt et al. | https://github.com/time-rs/time |
| 570 | `time-core` | 0.1.9 | `MIT OR Apache-2.0` | Copyright (c) Jacob Pratt et al. | https://github.com/time-rs/time |
| 571 | `tiny-keccak` | 2.0.2 | `CC0-1.0` | debris &lt;marek.kotewicz@gmail.com&gt;（Cargo authors） | https://crates.io/crates/tiny-keccak/2.0.2 |
| 572 | `tiny-skia` | 0.12.0 | `BSD-3-Clause` | Copyright (c) 2011 Google Inc. All rights reserved.; Copyright (c) 2020 Yevhenii Reizner All rights reserved. | https://github.com/linebender/tiny-skia |
| 573 | `tiny-skia-path` | 0.12.0 | `BSD-3-Clause` | Copyright (c) 2011 Google Inc. All rights reserved.; Copyright (c) 2020 Yevhenii Reizner All rights reserved. | https://github.com/linebender/tiny-skia/tree/master/path |
| 574 | `tinystr` | 0.8.5 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 575 | `tinyvec` | 1.13.3 | `Zlib OR Apache-2.0 OR MIT` | Copyright (c) 2019 Daniel "Lokathor" Gee. | https://github.com/Lokathor/tinyvec |
| 576 | `tokio` | 1.55.0 | `MIT` | Copyright (c) Tokio Contributors | https://github.com/tokio-rs/tokio |
| 577 | `tokio-rustls` | 0.26.6 | `MIT OR Apache-2.0` | Copyright 2017 quininer kel; Copyright (c) 2017 quininer kel | https://github.com/rustls/tokio-rustls |
| 578 | `toml` | 0.8.23 | `MIT OR Apache-2.0` | Copyright (c) Individual contributors | https://github.com/toml-rs/toml |
| 579 | `toml` | 1.2.3+spec-1.1.0 | `MIT OR Apache-2.0` | Copyright Individual contributors; Copyright (c) Individual contributors | https://github.com/toml-rs/toml |
| 580 | `toml_datetime` | 0.6.11 | `MIT OR Apache-2.0` | Copyright (c) Individual contributors | https://github.com/toml-rs/toml |
| 581 | `toml_datetime` | 1.1.3+spec-1.1.0 | `MIT OR Apache-2.0` | Copyright Individual contributors; Copyright (c) Individual contributors | https://github.com/toml-rs/toml |
| 582 | `toml_edit` | 0.22.27 | `MIT OR Apache-2.0` | Copyright (c) Individual contributors | https://github.com/toml-rs/toml |
| 583 | `toml_edit` | 0.25.22+spec-1.1.0 | `MIT OR Apache-2.0` | Copyright Individual contributors; Copyright (c) Individual contributors | https://github.com/toml-rs/toml |
| 584 | `toml_parser` | 1.1.7+spec-1.1.0 | `MIT OR Apache-2.0` | Copyright Individual contributors; Copyright (c) Individual contributors | https://github.com/toml-rs/toml |
| 585 | `toml_write` | 0.1.2 | `MIT OR Apache-2.0` | Copyright (c) Individual contributors | https://github.com/toml-rs/toml |
| 586 | `toml_writer` | 1.2.0+spec-1.1.0 | `MIT OR Apache-2.0` | Copyright Individual contributors; Copyright (c) Individual contributors | https://github.com/toml-rs/toml |
| 587 | `tower` | 0.5.3 | `MIT` | Copyright (c) 2019 Tower Contributors | https://github.com/tower-rs/tower |
| 588 | `tower-http` | 0.6.11 | `MIT` | Copyright (c) 2019-2021 Tower Contributors | https://github.com/tower-rs/tower-http |
| 589 | `tower-layer` | 0.3.3 | `MIT` | Copyright (c) 2019 Tower Contributors | https://github.com/tower-rs/tower |
| 590 | `tower-service` | 0.3.3 | `MIT` | Copyright (c) 2019 Tower Contributors | https://github.com/tower-rs/tower |
| 591 | `tracing` | 0.1.45 | `MIT` | Copyright (c) 2019 Tokio Contributors | https://github.com/tokio-rs/tracing |
| 592 | `tracing-attributes` | 0.1.32 | `MIT` | Copyright (c) 2019 Tokio Contributors | https://github.com/tokio-rs/tracing |
| 593 | `tracing-core` | 0.1.37 | `MIT` | Copyright (c) 2019 Tokio Contributors | https://github.com/tokio-rs/tracing |
| 594 | `transpose` | 0.2.3 | `MIT OR Apache-2.0` | Copyright 2022 The transpose developers; Copyright (c) 2022 The transpose Developers | https://github.com/ejmahler/transpose |
| 595 | `try-lock` | 0.2.5 | `MIT` | Copyright (c) 2018-2023 Sean McArthur; Copyright (c) 2016 Alex Crichton | https://github.com/seanmonstar/try-lock |
| 596 | `ttf-parser` | 0.25.1 | `MIT OR Apache-2.0` | Copyright (c) 2018 Yevhenii Reizner | https://github.com/harfbuzz/ttf-parser |
| 597 | `typenum` | 1.20.1 | `MIT OR Apache-2.0` | Copyright 2014 Paho Lurie-Gregg; Copyright (c) 2014 Paho Lurie-Gregg | https://github.com/paholg/typenum |
| 598 | `uds_windows` | 1.2.1 | `MIT` | Copyright (c) Microsoft Corporation. All rights reserved. | https://github.com/haraldh/rust_uds_windows |
| 599 | `unicode-bidi` | 0.3.18 | `MIT OR Apache-2.0` | Copyright (c) 2015 The Rust Project Developers | https://github.com/servo/unicode-bidi |
| 600 | `unicode-ident` | 1.0.27 | `(MIT OR Apache-2.0) AND Unicode-3.0` | Copyright © 1991-2023 Unicode, Inc. | https://github.com/dtolnay/unicode-ident |
| 601 | `unicode-linebreak` | 0.1.5 | `Apache-2.0` | Axel Forsman &lt;axelsfor@gmail.com&gt;（Cargo authors） | https://github.com/axelf4/unicode-linebreak |
| 602 | `unicode-properties` | 0.1.3 | `MIT/Apache-2.0` | Copyright (c) 2015 The Rust Project Developers | https://github.com/unicode-rs/unicode-properties |
| 603 | `unicode-script` | 0.5.9 | `MIT OR Apache-2.0` | Copyright 2021 The Unicode-rs Developers; Copyright (c) 2019 Manish Goregaokar | https://github.com/unicode-rs/unicode-script |
| 604 | `unicode-segmentation` | 1.14.0 | `MIT OR Apache-2.0` | Copyright (c) 2015 The Rust Project Developers | https://github.com/unicode-rs/unicode-segmentation |
| 605 | `unicode-vo` | 0.1.0 | `MIT/Apache-2.0` | Copyright (c) 2018 Reizner Evgeniy | https://github.com/RazrFalcon/unicode-vo |
| 606 | `unicode-width` | 0.2.3 | `MIT OR Apache-2.0` | Copyright (c) 2015 The Rust Project Developers | https://github.com/unicode-rs/unicode-width |
| 607 | `untrusted` | 0.9.0 | `ISC` | Brian Smith &lt;brian@briansmith.org&gt;（Cargo authors） | https://github.com/briansmith/untrusted |
| 608 | `url` | 2.5.9 | `MIT OR Apache-2.0` | Copyright (c) 2013-2025 The rust-url developers | https://github.com/servo/rust-url |
| 609 | `usvg` | 0.49.0 | `Apache-2.0 OR MIT` | Copyright 2017 the Resvg Authors | https://github.com/linebender/resvg |
| 610 | `utf8_iter` | 1.1.0 | `Apache-2.0 OR MIT` | Copyright Mozilla Foundation | https://github.com/hsivonen/utf8_iter |
| 611 | `utf_types` | 1.0.0 | `Apache-2.0 OR MIT` | Copyright Mozilla Foundation | https://github.com/hsivonen/utf_types |
| 612 | `uuid` | 1.29.3 | `Apache-2.0 OR MIT` | Copyright (c) 2014 The Rust Project Developers; Copyright (c) 2018 Ashley Mannix, Christopher Armstrong, Dylan DPC, Hunar Roop Kahlon | https://github.com/uuid-rs/uuid |
| 613 | `v_frame` | 0.3.9 | `BSD-2-Clause` | Copyright (c) 2017-2022, the rav1e contributors | https://github.com/rust-av/v_frame |
| 614 | `version_check` | 0.9.5 | `MIT/Apache-2.0` | Copyright (c) 2017-2018 Sergio Benitez | https://github.com/SergioBenitez/version_check |
| 615 | `vswhom` | 0.1.0 | `MIT` | Copyright (c) 2019 nabijaczleweli | https://github.com/nabijaczleweli/vswhom.rs |
| 616 | `vswhom-sys` | 0.1.3 | `MIT` | Copyright (c) 2019 nabijaczleweli | https://github.com/nabijaczleweli/vswhom-sys.rs |
| 617 | `waker-fn` | 1.2.0 | `Apache-2.0 OR MIT` | Stjepan Glavina &lt;stjepang@gmail.com&gt;（Cargo authors） | https://github.com/smol-rs/waker-fn |
| 618 | `walkdir` | 2.5.1 | `Unlicense/MIT` | Copyright (c) 2015 Andrew Gallant | https://github.com/BurntSushi/walkdir |
| 619 | `want` | 0.3.2 | `MIT` | Copyright (c) 2018-2019 Sean McArthur | https://github.com/seanmonstar/want |
| 620 | `wasi` | 0.11.1+wasi-snapshot-preview1 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | The Cranelift Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasi |
| 621 | `wasip2` | 1.0.4+wasi-0.2.12 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/bytecodealliance/wasi-rs |
| 622 | `wasm-bindgen` | 0.2.130 | `MIT OR Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/wasm-bindgen/wasm-bindgen |
| 623 | `wasm-bindgen-futures` | 0.4.80 | `MIT OR Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/futures |
| 624 | `wasm-bindgen-macro` | 0.2.130 | `MIT OR Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro |
| 625 | `wasm-bindgen-macro-support` | 0.2.130 | `MIT OR Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support |
| 626 | `wasm-bindgen-shared` | 0.2.130 | `MIT OR Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared |
| 627 | `wasm-encoder` | 0.264.0 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | Nick Fitzgerald &lt;fitzgen@gmail.com&gt;（Cargo authors） | https://github.com/bytecodealliance/wasm-tools/tree/main/crates/wasm-encoder |
| 628 | `wasm-metadata` | 0.264.0 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/bytecodealliance/wasm-tools/tree/main/crates/wasm-metadata |
| 629 | `wasm_thread` | 0.3.3 | `Apache-2.0 OR MIT` | Jurgis Balciunas &lt;chemicstry@gmail.com&gt;（Cargo authors） | https://github.com/chemicstry/wasm_thread |
| 630 | `wasmparser` | 0.264.0 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | Yury Delendik &lt;ydelendik@mozilla.com&gt;（Cargo authors） | https://github.com/bytecodealliance/wasm-tools/tree/main/crates/wasmparser |
| 631 | `wasmprinter` | 0.264.0 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | Alex Crichton &lt;alex@alexcrichton.com&gt;（Cargo authors） | https://github.com/bytecodealliance/wasm-tools/tree/main/crates/wasmprinter |
| 632 | `wasmtime` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | The Wasmtime Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 633 | `wasmtime-environ` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | The Wasmtime Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 634 | `wasmtime-internal-component-macro` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | The Wasmtime Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 635 | `wasmtime-internal-component-util` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | The Wasmtime Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 636 | `wasmtime-internal-core` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | The Wasmtime Project Developers（Cargo authors） | https://crates.io/crates/wasmtime-internal-core/52.0.1 |
| 637 | `wasmtime-internal-cranelift` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | The Wasmtime Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 638 | `wasmtime-internal-fiber` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | The Wasmtime Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 639 | `wasmtime-internal-jit-debug` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | The Wasmtime Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 640 | `wasmtime-internal-jit-icache-coherence` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | The Wasmtime Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 641 | `wasmtime-internal-unwinder` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | The Wasmtime Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 642 | `wasmtime-internal-versioned-export-macros` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | The Wasmtime Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 643 | `wasmtime-internal-wit-bindgen` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | The Wasmtime Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 644 | `wasmtime-wasi` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | The Wasmtime Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 645 | `wasmtime-wasi-io` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | The Wasmtime Project Developers（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 646 | `wast` | 264.0.0 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | Alex Crichton &lt;alex@alexcrichton.com&gt;（Cargo authors） | https://github.com/bytecodealliance/wasm-tools/tree/main/crates/wast |
| 647 | `wast` | 35.0.2 | `Apache-2.0 WITH LLVM-exception` | Alex Crichton &lt;alex@alexcrichton.com&gt;（Cargo authors） | https://github.com/bytecodealliance/wasm-tools/tree/main/crates/wast |
| 648 | `wat` | 1.264.0 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | Alex Crichton &lt;alex@alexcrichton.com&gt;（Cargo authors） | https://github.com/bytecodealliance/wasm-tools/tree/main/crates/wat |
| 649 | `wayland-backend` | 0.3.17 | `MIT` | Copyright (c) 2015 Elinor Berger | https://github.com/smithay/wayland-rs |
| 650 | `wayland-client` | 0.31.15 | `MIT` | Copyright (c) 2015 Elinor Berger | https://github.com/smithay/wayland-rs |
| 651 | `wayland-cursor` | 0.31.14 | `MIT` | Copyright (c) 2015 Elinor Berger | https://github.com/smithay/wayland-rs |
| 652 | `wayland-protocols` | 0.32.13 | `MIT` | Copyright (c) 2015 Elinor Berger | https://github.com/smithay/wayland-rs |
| 653 | `wayland-protocols-plasma` | 0.3.12 | `MIT` | Copyright (c) 2015 Elinor Berger | https://github.com/smithay/wayland-rs |
| 654 | `wayland-protocols-wlr` | 0.3.12 | `MIT` | Copyright (c) 2015 Elinor Berger | https://github.com/smithay/wayland-rs |
| 655 | `wayland-scanner` | 0.31.11 | `MIT` | Copyright (c) 2015 Elinor Berger | https://github.com/smithay/wayland-rs |
| 656 | `wayland-sys` | 0.31.11 | `MIT` | Copyright (c) 2015 Elinor Berger | https://github.com/smithay/wayland-rs |
| 657 | `web-sys` | 0.3.107 | `MIT OR Apache-2.0` | Copyright (c) 2014 Alex Crichton | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/web-sys |
| 658 | `web-time` | 1.1.0 | `MIT OR Apache-2.0` | Copyright 2023 dAxpeDDa; Copyright (c) 2023 dAxpeDDa | https://github.com/daxpedda/web-time |
| 659 | `webpki-root-certs` | 1.0.12 | `CDLA-Permissive-2.0` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/rustls/webpki-roots |
| 660 | `weezl` | 0.1.12 | `MIT OR Apache-2.0` | Copyright (c) HeroicKatora 2020 | https://github.com/image-rs/weezl |
| 661 | `wgpu` | 31.0.1 | `MIT OR Apache-2.0` | Copyright (c) 2026 The gfx-rs developers | https://github.com/gfx-rs/wgpu |
| 662 | `wgpu-core` | 31.0.1 | `MIT OR Apache-2.0` | Copyright (c) 2026 The gfx-rs developers | https://github.com/gfx-rs/wgpu |
| 663 | `wgpu-core-deps-apple` | 31.0.1 | `MIT OR Apache-2.0` | Copyright (c) 2026 The gfx-rs developers | https://github.com/gfx-rs/wgpu |
| 664 | `wgpu-core-deps-emscripten` | 31.0.1 | `MIT OR Apache-2.0` | Copyright (c) 2026 The gfx-rs developers | https://github.com/gfx-rs/wgpu |
| 665 | `wgpu-core-deps-linux-android-bsd` | 31.0.1 | `MIT OR Apache-2.0` | Copyright (c) 2026 The gfx-rs developers | https://github.com/gfx-rs/wgpu |
| 666 | `wgpu-core-deps-wasm` | 31.0.1 | `MIT OR Apache-2.0` | Copyright (c) 2026 The gfx-rs developers | https://github.com/gfx-rs/wgpu |
| 667 | `wgpu-core-deps-windows` | 31.0.1 | `MIT OR Apache-2.0` | Copyright (c) 2026 The gfx-rs developers | https://github.com/gfx-rs/wgpu |
| 668 | `wgpu-hal` | 31.0.1 | `MIT OR Apache-2.0` | Copyright (c) 2026 The gfx-rs developers | https://github.com/gfx-rs/wgpu |
| 669 | `wgpu-naga-bridge` | 31.0.1 | `MIT OR Apache-2.0` | Copyright (c) 2026 The gfx-rs developers | https://github.com/gfx-rs/wgpu |
| 670 | `wgpu-sync` | 31.0.1 | `MIT OR Apache-2.0` | Copyright (c) 2026 The gfx-rs developers | https://github.com/gfx-rs/wgpu |
| 671 | `wgpu-types` | 31.0.1 | `MIT OR Apache-2.0` | Copyright (c) 2026 The gfx-rs developers | https://github.com/gfx-rs/wgpu |
| 672 | `which` | 8.0.7 | `MIT` | Copyright (c) 2015 fangyuanziti | https://github.com/harryfei/which-rs.git |
| 673 | `wiggle` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | Pat Hickey &lt;phickey@fastly.com&gt;; Jakub Konka &lt;kubkonk@jakubkonka.com&gt;; Alex Crichton &lt;alex@alexcrichton.com&gt;（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 674 | `wiggle-generate` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | Pat Hickey &lt;phickey@fastly.com&gt;; Jakub Konka &lt;kubkon@jakubkonka.com&gt;; Alex Crichton &lt;alex@alexcrichton.com&gt;（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 675 | `wiggle-macro` | 52.0.1 | `Apache-2.0 WITH LLVM-exception` | Pat Hickey &lt;phickey@fastly.com&gt;; Jakub Konka &lt;kubkon@jakubkonka.com&gt;; Alex Crichton &lt;alex@alexcrichton.com&gt;（Cargo authors） | https://github.com/bytecodealliance/wasmtime |
| 676 | `winapi` | 0.3.9 | `MIT/Apache-2.0` | Copyright (c) 2015-2018 The winapi-rs Developers | https://github.com/retep998/winapi-rs |
| 677 | `winapi-i686-pc-windows-gnu` | 0.4.0 | `MIT/Apache-2.0` | Peter Atashian &lt;retep998@gmail.com&gt;（Cargo authors） | https://github.com/retep998/winapi-rs |
| 678 | `winapi-util` | 0.1.11 | `Unlicense OR MIT` | Copyright (c) 2017 Andrew Gallant | https://github.com/BurntSushi/winapi-util |
| 679 | `winapi-x86_64-pc-windows-gnu` | 0.4.0 | `MIT/Apache-2.0` | Peter Atashian &lt;retep998@gmail.com&gt;（Cargo authors） | https://github.com/retep998/winapi-rs |
| 680 | `windows` | 0.57.0 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 681 | `windows` | 0.61.3 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 682 | `windows` | 0.62.2 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 683 | `windows-capture` | 1.5.0 | `MIT` | Copyright (c) 2023 NiiightmareXD | https://github.com/NiiightmareXD/windows-capture |
| 684 | `windows-collections` | 0.2.0 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 685 | `windows-collections` | 0.3.2 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 686 | `windows-core` | 0.57.0 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 687 | `windows-core` | 0.61.2 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 688 | `windows-core` | 0.62.2 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 689 | `windows-future` | 0.2.1 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 690 | `windows-future` | 0.3.2 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 691 | `windows-implement` | 0.57.0 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 692 | `windows-implement` | 0.60.2 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 693 | `windows-interface` | 0.57.0 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 694 | `windows-interface` | 0.59.3 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 695 | `windows-link` | 0.1.3 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 696 | `windows-link` | 0.100.0 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 697 | `windows-link` | 0.101.0 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 698 | `windows-link` | 0.2.1 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 699 | `windows-numerics` | 0.2.0 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 700 | `windows-numerics` | 0.3.1 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 701 | `windows-registry` | 0.6.1 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 702 | `windows-result` | 0.1.2 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 703 | `windows-result` | 0.3.4 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 704 | `windows-result` | 0.4.1 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 705 | `windows-strings` | 0.4.2 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 706 | `windows-strings` | 0.5.1 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 707 | `windows-sys` | 0.101.0 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 708 | `windows-sys` | 0.52.0 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 709 | `windows-sys` | 0.61.2 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 710 | `windows-targets` | 0.52.6 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 711 | `windows-threading` | 0.1.0 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 712 | `windows-threading` | 0.2.1 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 713 | `windows-version` | 0.1.7 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 714 | `windows_aarch64_gnullvm` | 0.52.6 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 715 | `windows_aarch64_msvc` | 0.52.6 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 716 | `windows_i686_gnu` | 0.52.6 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 717 | `windows_i686_gnullvm` | 0.52.6 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 718 | `windows_i686_msvc` | 0.52.6 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 719 | `windows_x86_64_gnu` | 0.52.6 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 720 | `windows_x86_64_gnullvm` | 0.52.6 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 721 | `windows_x86_64_msvc` | 0.52.6 | `MIT OR Apache-2.0` | Copyright (c) Microsoft Corporation. | https://github.com/microsoft/windows-rs |
| 722 | `winnow` | 0.7.15 | `MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/winnow-rs/winnow |
| 723 | `winnow` | 1.0.5 | `MIT` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/winnow-rs/winnow |
| 724 | `winreg` | 0.56.0 | `MIT` | Copyright (c) 2015 Igor Shaula | https://github.com/gentoo90/winreg-rs |
| 725 | `wio` | 0.2.2 | `MIT/Apache-2.0` | Copyright (c) 2015 The winapi-rs Developers | https://github.com/retep998/wio-rs |
| 726 | `wit-bindgen` | 0.57.1 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | Alex Crichton &lt;alex@alexcrichton.com&gt;（Cargo authors） | https://github.com/bytecodealliance/wit-bindgen |
| 727 | `wit-component` | 0.264.0 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | Peter Huene &lt;peter@huene.dev&gt;（Cargo authors） | https://github.com/bytecodealliance/wasm-tools/tree/main/crates/wit-component |
| 728 | `wit-parser` | 0.264.0 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | Alex Crichton &lt;alex@alexcrichton.com&gt;（Cargo authors） | https://github.com/bytecodealliance/wasm-tools/tree/main/crates/wit-parser |
| 729 | `witx` | 0.9.1 | `Apache-2.0` | Copyright 2019 WebAssembly Community Group participants | https://github.com/WebAssembly/WASI |
| 730 | `writeable` | 0.6.4 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 731 | `x11` | 2.21.0 | `MIT` | daggerbot &lt;daggerbot@gmail.com&gt;; Erle Pereira &lt;erle@erlepereira.com&gt;; AltF02 &lt;contact@altf2.dev&gt;（Cargo authors） | https://github.com/AltF02/x11-rs.git |
| 732 | `x11rb` | 0.13.2 | `MIT OR Apache-2.0` | Copyright 2019 x11rb Contributers | https://github.com/psychon/x11rb |
| 733 | `x11rb-protocol` | 0.13.2 | `MIT OR Apache-2.0` | Copyright 2019 x11rb Contributers | https://github.com/psychon/x11rb |
| 734 | `xcb` | 1.7.1 | `MIT` | Remi Thebault &lt;remi.thebault@gmail.com&gt;（Cargo authors） | https://github.com/rust-x-bindings/rust-xcb |
| 735 | `xcursor` | 0.3.12 | `MIT` | Copyright (c) 2020 Samuele Esposito | https://github.com/esposm03/xcursor-rs |
| 736 | `xkbcommon` | 0.8.0 | `MIT` | Remi THEBAULT &lt;remi.thebault@gmail.com&gt;（Cargo authors） | https://github.com/rust-x-bindings/xkbcommon-rs |
| 737 | `xkeysym` | 0.2.1 | `MIT OR Apache-2.0 OR Zlib` | Copyright 2022-2023 John Nunley; Copyright (c) 2022-2023 John Nunley | https://github.com/notgull/xkeysym |
| 738 | `xml-rs` | 0.8.29 | `MIT` | Copyright (c) 2014 Vladimir Matveev | https://github.com/kornelski/xml-rs |
| 739 | `xmlwriter` | 0.1.0 | `MIT` | Copyright (c) 2019 Reizner Evgeniy | https://github.com/RazrFalcon/xmlwriter |
| 740 | `y4m` | 0.8.0 | `MIT` | Copyright (c) 2015-2019 PistonDevelopers; Copyright (c) 2019 image-rs contributors | https://github.com/image-rs/y4m.git |
| 741 | `yazi` | 0.2.2 | `Apache-2.0 OR MIT` | Copyright (c) 2020 Chad Brokaw | https://github.com/dfrg/yazi |
| 742 | `yeslogic-fontconfig-sys` | 6.0.2 | `MIT` | Copyright 2019 YesLogic Pty. Ltd.; Copyright 2016 Manuel Reinhardt; Copyright 2014 Austin Bonander; Copyright 2013 The Servo Project Developers. | https://github.com/yeslogic/fontconfig-rs |
| 743 | `yoke` | 0.8.4 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 744 | `yoke-derive` | 0.8.4 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 745 | `zbus` | 5.19.0 | `MIT` | Copyright (c) 2024 Zeeshan Ali Khan & zbus contributors | https://github.com/z-galaxy/zbus/ |
| 746 | `zbus` | 6.8.0 | `MIT` | Copyright (c) 2024 Zeeshan Ali Khan & zbus contributors | https://github.com/z-galaxy/zbus/ |
| 747 | `zbus-lockstep` | 0.5.2 | `MIT` | Luuk van der Duim &lt;luukvanderduim@gmail.com&gt;; Tait Hoyem&lt;tait@tait.tech&gt;（Cargo authors） | https://github.com/luukvanderduim/zbus-lockstep |
| 748 | `zbus-lockstep-macros` | 0.5.2 | `MIT` | Luuk van der Duim &lt;luukvanderduim@gmail.com&gt;（Cargo authors） | https://github.com/luukvanderduim/zbus-lockstep |
| 749 | `zbus_macros` | 5.19.0 | `MIT` | Copyright (c) 2024 Zeeshan Ali Khan & zbus contributors | https://github.com/z-galaxy/zbus/ |
| 750 | `zbus_macros` | 6.8.0 | `MIT` | Copyright (c) 2024 Zeeshan Ali Khan & zbus contributors | https://github.com/z-galaxy/zbus/ |
| 751 | `zbus_names` | 4.3.5 | `MIT` | Copyright (c) 2024 Zeeshan Ali Khan & zbus contributors | https://github.com/z-galaxy/zbus/ |
| 752 | `zbus_utils` | 6.2.0 | `MIT` | Copyright (c) 2024 Zeeshan Ali Khan & zbus contributors | https://github.com/z-galaxy/zbus/ |
| 753 | `zbus_xml` | 5.2.1 | `MIT` | Copyright (c) 2024 Zeeshan Ali Khan & zbus contributors | https://github.com/z-galaxy/zbus/ |
| 754 | `zcheapstr` | 1.4.0 | `MIT` | Copyright (c) 2026 Zeeshan Ali Khan & zcheapstr contributors | https://github.com/z-galaxy/zcheapstr/ |
| 755 | `zed-font-kit` | 0.3.0 | `MIT OR Apache-2.0` | Patrick Walton &lt;pcwalton@mimiga.net&gt;（Cargo authors） | https://github.com/servo/font-kit |
| 756 | `zed-scap` | 0.3.0 | `MIT` | Copyright (c) 2024 Siddharth Jha | https://github.com/helmerapp/scap |
| 757 | `zed-xim` | 0.3.0 | `MIT` | Copyright (c) 2020 Riey | https://github.com/Riey/xim-rs |
| 758 | `zed-xim-ctext` | 0.3.0 | `MIT` | Riey &lt;creeper844@gmail.com&gt;（Cargo authors） | https://github.com/Riey/xim-rs |
| 759 | `zed-xim-parser` | 0.3.0 | `MIT` | Riey &lt;creeper844@gmail.com&gt;（Cargo authors） | https://github.com/Riey/xim-rs |
| 760 | `zeno` | 0.3.3 | `Apache-2.0 OR MIT` | Copyright (c) 2020 Chad Brokaw | https://github.com/dfrg/zeno |
| 761 | `zerocopy` | 0.8.66 | `BSD-2-Clause OR Apache-2.0 OR MIT` | Copyright 2023 The Fuchsia Authors; Copyright 2019 The Fuchsia Authors. | https://github.com/google/zerocopy |
| 762 | `zerocopy-derive` | 0.8.66 | `BSD-2-Clause OR Apache-2.0 OR MIT` | Copyright 2023 The Fuchsia Authors; Copyright 2019 The Fuchsia Authors. | https://github.com/google/zerocopy |
| 763 | `zerofrom` | 0.1.8 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 764 | `zerofrom-derive` | 0.1.8 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 765 | `zeroize` | 1.9.2 | `Apache-2.0 OR MIT` | Copyright (c) 2018-2026 The RustCrypto Project Developers | https://github.com/RustCrypto/utils |
| 766 | `zeroize_derive` | 1.5.0 | `Apache-2.0 OR MIT` | Copyright (c) 2019-2026 The RustCrypto Project Developers | https://github.com/RustCrypto/utils |
| 767 | `zerotrie` | 0.2.5 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 768 | `zerovec` | 0.11.9 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 769 | `zerovec-derive` | 0.11.7 | `Unicode-3.0` | Copyright © 2020-2024 Unicode, Inc. | https://github.com/unicode-org/icu4x |
| 770 | `zgvariant` | 2.0.0 | `MIT` | Copyright (c) 2026 Zeeshan Ali Khan & zgvariant contributors | https://github.com/z-galaxy/zgvariant/ |
| 771 | `zgvariant_derive` | 2.0.0 | `MIT` | Copyright (c) 2026 Zeeshan Ali Khan & zgvariant contributors | https://github.com/z-galaxy/zgvariant/ |
| 772 | `zip` | 4.6.1 | `MIT` | Copyright (c) 2014 Mathijs van de Nes | https://github.com/zip-rs/zip2.git |
| 773 | `zlib-rs` | 0.6.10 | `Zlib` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/trifectatechfoundation/zlib-rs |
| 774 | `zmij` | 1.0.23 | `MIT` | David Tolnay &lt;dtolnay@gmail.com&gt;（Cargo authors） | https://github.com/dtolnay/zmij |
| 775 | `zocket` | 0.2.1 | `MIT` | Copyright (c) 2026 Zeeshan Ali Khan & zocket contributors | https://github.com/z-galaxy/zocket |
| 776 | `zopfli` | 0.8.4 | `Apache-2.0` | Copyright 2011 Google Inc. | https://github.com/zopfli-rs/zopfli |
| 777 | `zoter` | 0.3.0 | `MIT` | Copyright (c) 2026 Zeeshan Ali Khan & zoter contributors | https://github.com/z-galaxy/zoter |
| 778 | `zruntime` | 0.2.5 | `MIT` | Copyright (c) 2026 Zeeshan Ali Khan & zruntime contributors; Copyright (c) 2020 Yoshua Wuyts, Stjepan Glavina & Zeeshan Ali Khan | https://github.com/z-galaxy/zruntime |
| 779 | `zune-core` | 0.5.5 | `MIT OR Apache-2.0 OR Zlib` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/etemesi254/zune-image |
| 780 | `zune-inflate` | 0.2.55 | `MIT OR Apache-2.0 OR Zlib` | 随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS） | https://github.com/etemesi254/zune-image/tree/dev/crates/zune-inflate |
| 781 | `zune-jpeg` | 0.5.17 | `MIT OR Apache-2.0 OR Zlib` | caleb &lt;etemesicaleb@gmail.com&gt;（Cargo authors） | https://github.com/etemesi254/zune-image/tree/dev/crates/zune-jpeg |
| 782 | `zvariant` | 5.15.1 | `MIT` | Copyright (c) 2024 Zeeshan Ali Khan & zbus contributors | https://github.com/z-galaxy/zbus/ |
| 783 | `zvariant_derive` | 5.15.1 | `MIT` | Copyright (c) 2024 Zeeshan Ali Khan & zbus contributors | https://github.com/z-galaxy/zbus/ |
| 784 | `zvariant_utils` | 4.2.0 | `MIT` | Zeeshan Ali Khan &lt;zeeshanak@gnome.org&gt;; turbocooler &lt;turbocooler@cocaine.ninja&gt;（Cargo authors） | https://github.com/z-galaxy/zbus/ |

合计：784 项（其中 `vendor/gpui_platform_windows 0.3.0` 为本仓库修改副本，其余 783 项来自 crates.io registry）。

## 附录 B：NOTICE / 附加版权声明全文

以下汇总随包 NOTICE、THIRD-PARTY、COPYRIGHT、AUTHORS、PATENTS 及附加许可文件，按内容去重后共 **34** 份文本；每份列明适用包与文件名。

### B.1 适用：`atomic-waker 1.1.2` 的 `LICENSE-THIRD-PARTY`；`futures-lite 2.7.0` 的 `LICENSE-THIRD-PARTY`

```text
===============================================================================

Copyright (c) 2016 Alex Crichton
Copyright (c) 2017 The Tokio Authors

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

	http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.

===============================================================================

Copyright (c) 2016 Alex Crichton
Copyright (c) 2017 The Tokio Authors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
```

### B.2 适用：`cfg_aliases 0.2.2` 的 `NOTICES.md`

```text
# 3rd Party Notices

The `cfg_aliases!` macro uses a lot of the code from [`tectonic_cfg_support::target_cfg!`] macro which is under the following license:

[`tectonic_cfg_support::target_cfg!`]: https://github.com/tectonic-typesetting/tectonic/blob/f2439b936470ad27bdf92882064bc4702ee01899/cfg_support/src/lib.rs#L166

    tectonic_cfg_support is licensed under the MIT License.

    Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the “Software”), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in all
    copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
    SOFTWARE.
---
```

### B.3 适用：`core-graphics 0.24.0` 的 `COPYRIGHT`；`core-text 21.0.0` 的 `COPYRIGHT`；`euclid 0.22.14` 的 `COPYRIGHT`

```text
Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
<LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
option. All files in the project carrying such notice may not be
copied, modified, or distributed except according to those terms.
```

### B.4 适用：`encoding_rs 0.8.44` 的 `COPYRIGHT`

```text
encoding_rs is copyright Mozilla Foundation.

Licensed under the Apache License, Version 2.0
<LICENSE-APACHE or
https://www.apache.org/licenses/LICENSE-2.0> or the MIT
license <LICENSE-MIT or https://opensource.org/licenses/MIT>,
at your option. All files in the project carrying such
notice may not be copied, modified, or distributed except
according to those terms.

This crate includes data derived from the data files supplied
with the WHATWG Encoding Standard, which, when incorporated into
source code, are licensed under the BSD 3-Clause License
<LICENSE-WHATWG>.

Test code within encoding_rs is dedicated to the Public Domain when so
designated (see the individual files for PD/CC0-dedicated sections).
```

### B.5 适用：`encoding_rs 0.8.44` 的 `LICENSE-WHATWG`

```text
Copyright © WHATWG (Apple, Google, Mozilla, Microsoft).

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
   contributors may be used to endorse or promote products derived from
   this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### B.6 适用：`linebender_resource_handle 0.1.1` 的 `AUTHORS`

```text
# This is the list of Raw Resource Handle's significant contributors.
#
# This does not necessarily list everyone who has contributed code,
# especially since many employees of one corporation may be contributing.
# To see the full list of contributors, see the revision history in
# source control.
Google LLC
Chad Brokaw
```

### B.7 适用：`linux-raw-sys 0.12.1` 的 `COPYRIGHT`

```text
Short version for non-lawyers:

`linux-raw-sys` is triple-licensed under Apache 2.0 with the LLVM Exception,
Apache 2.0, and MIT terms.


Longer version:

Copyrights in the `linux-raw-sys` project are retained by their contributors.
No copyright assignment is required to contribute to the `linux-raw-sys`
project.

Some files include code derived from Rust's `libstd`; see the comments in
the code for details.

Except as otherwise noted (below and/or in individual files), `linux-raw-sys`
is licensed under:

 - the Apache License, Version 2.0, with the LLVM Exception
   <LICENSE-Apache-2.0_WITH_LLVM-exception> or
   <http://llvm.org/foundation/relicensing/LICENSE.txt>
 - the Apache License, Version 2.0
   <LICENSE-APACHE> or
   <http://www.apache.org/licenses/LICENSE-2.0>,
 - or the MIT license
   <LICENSE-MIT> or
   <http://opensource.org/licenses/MIT>,

at your option.
```

### B.8 适用：`multiversion_no_op 1.0.0` 的 `COPYRIGHT`

```text
Copyright Mozilla Foundation

Licensed under the Apache License (Version 2.0), or the MIT license,
(the "Licenses") at your option. You may not use this file except in
compliance with one of the Licenses. You may obtain copies of the
Licenses at:

   https://www.apache.org/licenses/LICENSE-2.0
   https://opensource.org/licenses/MIT

Unless required by applicable law or agreed to in writing, software
distributed under the Licenses is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the Licenses for the specific language governing permissions and
limitations under the Licenses.
```

### B.9 适用：`parking 2.2.1` 的 `LICENSE-THIRD-PARTY`

```text
===============================================================================

Copyright 2014-2020 The Rust Project Developers

Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
<LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
option. All files in the project carrying such notice may not be
copied, modified, or distributed except according to those terms.
```

### B.10 适用：`r-efi 5.3.0` 的 `AUTHORS`

```text
LICENSE:
        This project is triple-licensed under the MIT License, the Apache
        License, Version 2.0, and the GNU Lesser General Public License,
        Version 2.1+.

AUTHORS-MIT:
        Permission is hereby granted, free of charge, to any person obtaining a
        copy of this software and associated documentation files (the
        "Software"), to deal in the Software without restriction, including
        without limitation the rights to use, copy, modify, merge, publish,
        distribute, sublicense, and/or sell copies of the Software, and to
        permit persons to whom the Software is furnished to do so, subject to
        the following conditions:

        The above copyright notice and this permission notice shall be included
        in all copies or substantial portions of the Software.

        THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
        OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
        MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
        IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
        CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT,
        TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
        SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

AUTHORS-ASL:
        Licensed under the Apache License, Version 2.0 (the "License");
        you may not use this file except in compliance with the License.
        You may obtain a copy of the License at

                http://www.apache.org/licenses/LICENSE-2.0

        Unless required by applicable law or agreed to in writing, software
        distributed under the License is distributed on an "AS IS" BASIS,
        WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
        See the License for the specific language governing permissions and
        limitations under the License.

AUTHORS-LGPL:
        This program is free software; you can redistribute it and/or modify it
        under the terms of the GNU Lesser General Public License as published
        by the Free Software Foundation; either version 2.1 of the License, or
        (at your option) any later version.

        This program is distributed in the hope that it will be useful, but
        WITHOUT ANY WARRANTY; without even the implied warranty of
        MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
        Lesser General Public License for more details.

        You should have received a copy of the GNU Lesser General Public License
        along with this program; If not, see <http://www.gnu.org/licenses/>.

COPYRIGHT: (ordered alphabetically)
        Copyright (C) 2017-2023 Red Hat, Inc.
        Copyright (C) 2019-2023 Microsoft Corporation
        Copyright (C) 2022-2023 David Rheinsberg

AUTHORS: (ordered alphabetically)
        Alex James <theracermaster@gmail.com>
        Ayush Singh <ayushsingh1325@gmail.com>
        Boris-Chengbiao Zhou <bobo1239@web.de>
        Bret Barkelew <bret@corthon.com>
        Christopher Zurcher <christopher.zurcher@microsoft.com>
        David Rheinsberg <david@readahead.eu>
        Dmitry Mostovenko <trueberserker@gmail.com>
        Hiroki Tokunaga <tokusan441@gmail.com>
        Joe Richey <joerichey@google.com>
        John Schock <joschock@microsoft.com>
        Michael Kubacki <michael.kubacki@microsoft.com>
        Oliver Smith-Denny <osde@microsoft.com>
        Richard Wiedenhöft <richard@wiedenhoeft.xyz>
        Rob Bradford <robert.bradford@intel.com>, <rbradford@rivosinc.com>
        Tom Gundersen <teg@jklm.no>
        Trevor Gross <tmgross@umich.edu>
```

### B.11 适用：`r-efi 7.2.0` 的 `AUTHORS`

```text
LICENSE:
        This project is triple-licensed under the MIT License, the Apache
        License, Version 2.0, and the GNU Lesser General Public License,
        Version 2.1+.

AUTHORS-MIT:
        Permission is hereby granted, free of charge, to any person obtaining a
        copy of this software and associated documentation files (the
        "Software"), to deal in the Software without restriction, including
        without limitation the rights to use, copy, modify, merge, publish,
        distribute, sublicense, and/or sell copies of the Software, and to
        permit persons to whom the Software is furnished to do so, subject to
        the following conditions:

        The above copyright notice and this permission notice shall be included
        in all copies or substantial portions of the Software.

        THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
        OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
        MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
        IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
        CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT,
        TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
        SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

AUTHORS-ASL:
        Licensed under the Apache License, Version 2.0 (the "License");
        you may not use this file except in compliance with the License.
        You may obtain a copy of the License at

                http://www.apache.org/licenses/LICENSE-2.0

        Unless required by applicable law or agreed to in writing, software
        distributed under the License is distributed on an "AS IS" BASIS,
        WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
        See the License for the specific language governing permissions and
        limitations under the License.

AUTHORS-LGPL:
        This program is free software; you can redistribute it and/or modify it
        under the terms of the GNU Lesser General Public License as published
        by the Free Software Foundation; either version 2.1 of the License, or
        (at your option) any later version.

        This program is distributed in the hope that it will be useful, but
        WITHOUT ANY WARRANTY; without even the implied warranty of
        MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
        Lesser General Public License for more details.

        You should have received a copy of the GNU Lesser General Public License
        along with this program; If not, see <http://www.gnu.org/licenses/>.

COPYRIGHT: (ordered alphabetically)
        Copyright (C) 2017-2023 Red Hat, Inc.
        Copyright (C) 2019-2023 Microsoft Corporation
        Copyright (C) 2022-2023 David Rheinsberg

AUTHORS: (ordered alphabetically)
        Alan Egerton <eggyal@gmail.com>
        Alex James <theracermaster@gmail.com>
        Ayush Singh <ayushsingh1325@gmail.com>
        Boris-Chengbiao Zhou <bobo1239@web.de>
        Bret Barkelew <bret@corthon.com>
        Chris Fernald <chfernal@microsoft.com>
        Christopher Zurcher <christopher.zurcher@microsoft.com>
        David Rheinsberg <david@readahead.eu>
        Dmitry Mostovenko <trueberserker@gmail.com>
        Enric Balletbo i Serra <eballetb@redhat.com>
        Hiroki Tokunaga <tokusan441@gmail.com>
        Joe Richey <joerichey@google.com>
        John Schock <joschock@microsoft.com>
        Kat Perez <katperez@microsoft.com>
        Michael Kubacki <michael.kubacki@microsoft.com>
        Oliver Smith-Denny <osde@microsoft.com>
        Richard Wiedenhöft <richard@wiedenhoeft.xyz>
        Rob Bradford <robert.bradford@intel.com>, <rbradford@rivosinc.com>
        Tom Gundersen <teg@jklm.no>
        Trevor Gross <tmgross@umich.edu>
```

### B.12 适用：`rand 0.10.5` 的 `COPYRIGHT`

```text
Copyrights in the Rand project are retained by their contributors. No
copyright assignment is required to contribute to the Rand project.

For full authorship information, see the version control history.

Except as otherwise noted (below and/or in individual files), Rand is
licensed under the Apache License, Version 2.0 <LICENSE-APACHE> or
<https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
<LICENSE-MIT> or <https://opensource.org/license/mit>, at your option.

The Rand project includes code from the Rust project
published under these same licenses.
```

### B.13 适用：`rand 0.8.8` 的 `COPYRIGHT`；`rand 0.9.5` 的 `COPYRIGHT`；`rand_chacha 0.3.1` 的 `COPYRIGHT`；`rand_chacha 0.9.0` 的 `COPYRIGHT`；`rand_core 0.6.4` 的 `COPYRIGHT`；`rand_core 0.9.5` 的 `COPYRIGHT`

```text
Copyrights in the Rand project are retained by their contributors. No
copyright assignment is required to contribute to the Rand project.

For full authorship information, see the version control history.

Except as otherwise noted (below and/or in individual files), Rand is
licensed under the Apache License, Version 2.0 <LICENSE-APACHE> or
<http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
<LICENSE-MIT> or <http://opensource.org/licenses/MIT>, at your option.

The Rand project includes code from the Rust project
published under these same licenses.
```

### B.14 适用：`rand_core 0.10.1` 的 `COPYRIGHT`

```text
Copyrights in the Rand project are retained by their contributors. No
copyright assignment is required to contribute to the Rand project.

For full authorship information, see the version control history.

Except as otherwise noted (below and/or in individual files), Rand is
licensed under the Apache License, Version 2.0 <LICENSE-APACHE> or
<http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
<LICENSE-MIT> or <http://opensource.org/licenses/MIT>, at your option.
```

### B.15 适用：`rav1e 0.8.1` 的 `PATENTS`

```text
Alliance for Open Media Patent License 1.0

1. License Terms.

1.1. Patent License. Subject to the terms and conditions of this License, each
     Licensor, on behalf of itself and successors in interest and assigns,
     grants Licensee a non-sublicensable, perpetual, worldwide, non-exclusive,
     no-charge, royalty-free, irrevocable (except as expressly stated in this
     License) patent license to its Necessary Claims to make, use, sell, offer
     for sale, import or distribute any Implementation.

1.2. Conditions.

1.2.1. Availability. As a condition to the grant of rights to Licensee to make,
       sell, offer for sale, import or distribute an Implementation under
       Section 1.1, Licensee must make its Necessary Claims available under
       this License, and must reproduce this License with any Implementation
       as follows:

       a. For distribution in source code, by including this License in the
          root directory of the source code with its Implementation.

       b. For distribution in any other form (including binary, object form,
          and/or hardware description code (e.g., HDL, RTL, Gate Level Netlist,
          GDSII, etc.)), by including this License in the documentation, legal
          notices, and/or other written materials provided with the
          Implementation.

1.2.2. Additional Conditions. This license is directly from Licensor to
       Licensee.  Licensee acknowledges as a condition of benefiting from it
       that no rights from Licensor are received from suppliers, distributors,
       or otherwise in connection with this License.

1.3. Defensive Termination. If any Licensee, its Affiliates, or its agents
     initiates patent litigation or files, maintains, or voluntarily
     participates in a lawsuit against another entity or any person asserting
     that any Implementation infringes Necessary Claims, any patent licenses
     granted under this License directly to the Licensee are immediately
     terminated as of the date of the initiation of action unless 1) that suit
     was in response to a corresponding suit regarding an Implementation first
     brought against an initiating entity, or 2) that suit was brought to
     enforce the terms of this License (including intervention in a third-party
     action by a Licensee).

1.4. Disclaimers. The Reference Implementation and Specification are provided
     "AS IS" and without warranty. The entire risk as to implementing or
     otherwise using the Reference Implementation or Specification is assumed
     by the implementer and user. Licensor expressly disclaims any warranties
     (express, implied, or otherwise), including implied warranties of
     merchantability, non-infringement, fitness for a particular purpose, or
     title, related to the material. IN NO EVENT WILL LICENSOR BE LIABLE TO
     ANY OTHER PARTY FOR LOST PROFITS OR ANY FORM OF INDIRECT, SPECIAL,
     INCIDENTAL, OR CONSEQUENTIAL DAMAGES OF ANY CHARACTER FROM ANY CAUSES OF
     ACTION OF ANY KIND WITH RESPECT TO THIS LICENSE, WHETHER BASED ON BREACH
     OF CONTRACT, TORT (INCLUDING NEGLIGENCE), OR OTHERWISE, AND WHETHER OR
     NOT THE OTHER PARTRY HAS BEEN ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

2. Definitions.

2.1. Affiliate.  Affiliate means an entity that directly or indirectly
     Controls, is Controlled by, or is under common Control of that party.

2.2. Control. Control means direct or indirect control of more than 50% of
     the voting power to elect directors of that corporation, or for any other
     entity, the power to direct management of such entity.

2.3. Decoder.  "Decoder" means any decoder that conforms fully with all
     non-optional portions of the Specification.

2.4. Encoder.  "Encoder" means any encoder that produces a bitstream that can
     be decoded by a Decoder only to the extent it produces such a bitstream.

2.5. Final Deliverable.  Final Deliverable means the final version of a
     deliverable approved by the Alliance for Open Media as a Final
     Deliverable.

2.6. Implementation.  "Implementation" means any implementation, including the
     Reference Implementation, that is an Encoder and/or a Decoder. An
     Implementation also includes components of an Implementation only to the
     extent they are used as part of an Implementation.

2.7. License. License means this license.

2.8. Licensee. Licensee means any person or entity who exercises patent
     rights granted under this License.

2.9. Licensor.  "Licensor" means (i) any Licensee that makes, sells, offers
     for sale, imports or distributes any Implementation, or (ii) a person
     or entity that has a licensing obligation to the Implementation as a
     result of its membership and/or participation in the Alliance for Open
     Media working group that developed the Specification.

2.10. Necessary Claims.  "Necessary Claims" means all claims of patents or
      patent applications, (a) that currently or at any time in the future,
      are owned or controlled by the Licensor, and (b) (i) would be an
      Essential Claim as defined by the W3C Policy as of February 5, 2004
      (https://www.w3.org/Consortium/Patent-Policy-20040205/#def-essential)
      as if the Specification was a W3C Recommendation; or (ii) are infringed
      by the Reference Implementation.

2.11. Reference Implementation. Reference Implementation means an Encoder
      and/or Decoder released by the Alliance for Open Media as a Final
      Deliverable.

2.12. Specification. Specification means the specification designated by
      the Alliance for Open Media as a Final Deliverable for which this
      License was issued.
```

### B.16 适用：`ring 0.17.14` 的 `LICENSE`

```text
*ring* uses an "ISC" license, like BoringSSL used to use, for new code
files. See LICENSE-other-bits for the text of that license.

See LICENSE-BoringSSL for code that was sourced from BoringSSL under the
Apache 2.0 license. Some code that was sourced from BoringSSL under the ISC
license. In each case, the license info is at the top of the file.

See src/polyfill/once_cell/LICENSE-APACHE and src/polyfill/once_cell/LICENSE-MIT
for the license to code that was sourced from the once_cell project.
```

### B.17 适用：`ring 0.17.14` 的 `LICENSE-BoringSSL`

```text
                                 Apache License
                           Version 2.0, January 2004
                        http://www.apache.org/licenses/

   TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

   1. Definitions.

      "License" shall mean the terms and conditions for use, reproduction,
      and distribution as defined by Sections 1 through 9 of this document.

      "Licensor" shall mean the copyright owner or entity authorized by
      the copyright owner that is granting the License.

      "Legal Entity" shall mean the union of the acting entity and all
      other entities that control, are controlled by, or are under common
      control with that entity. For the purposes of this definition,
      "control" means (i) the power, direct or indirect, to cause the
      direction or management of such entity, whether by contract or
      otherwise, or (ii) ownership of fifty percent (50%) or more of the
      outstanding shares, or (iii) beneficial ownership of such entity.

      "You" (or "Your") shall mean an individual or Legal Entity
      exercising permissions granted by this License.

      "Source" form shall mean the preferred form for making modifications,
      including but not limited to software source code, documentation
      source, and configuration files.

      "Object" form shall mean any form resulting from mechanical
      transformation or translation of a Source form, including but
      not limited to compiled object code, generated documentation,
      and conversions to other media types.

      "Work" shall mean the work of authorship, whether in Source or
      Object form, made available under the License, as indicated by a
      copyright notice that is included in or attached to the work
      (an example is provided in the Appendix below).

      "Derivative Works" shall mean any work, whether in Source or Object
      form, that is based on (or derived from) the Work and for which the
      editorial revisions, annotations, elaborations, or other modifications
      represent, as a whole, an original work of authorship. For the purposes
      of this License, Derivative Works shall not include works that remain
      separable from, or merely link (or bind by name) to the interfaces of,
      the Work and Derivative Works thereof.

      "Contribution" shall mean any work of authorship, including
      the original version of the Work and any modifications or additions
      to that Work or Derivative Works thereof, that is intentionally
      submitted to Licensor for inclusion in the Work by the copyright owner
      or by an individual or Legal Entity authorized to submit on behalf of
      the copyright owner. For the purposes of this definition, "submitted"
      means any form of electronic, verbal, or written communication sent
      to the Licensor or its representatives, including but not limited to
      communication on electronic mailing lists, source code control systems,
      and issue tracking systems that are managed by, or on behalf of, the
      Licensor for the purpose of discussing and improving the Work, but
      excluding communication that is conspicuously marked or otherwise
      designated in writing by the copyright owner as "Not a Contribution."

      "Contributor" shall mean Licensor and any individual or Legal Entity
      on behalf of whom a Contribution has been received by Licensor and
      subsequently incorporated within the Work.

   2. Grant of Copyright License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      copyright license to reproduce, prepare Derivative Works of,
      publicly display, publicly perform, sublicense, and distribute the
      Work and such Derivative Works in Source or Object form.

   3. Grant of Patent License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      (except as stated in this section) patent license to make, have made,
      use, offer to sell, sell, import, and otherwise transfer the Work,
      where such license applies only to those patent claims licensable
      by such Contributor that are necessarily infringed by their
      Contribution(s) alone or by combination of their Contribution(s)
      with the Work to which such Contribution(s) was submitted. If You
      institute patent litigation against any entity (including a
      cross-claim or counterclaim in a lawsuit) alleging that the Work
      or a Contribution incorporated within the Work constitutes direct
      or contributory patent infringement, then any patent licenses
      granted to You under this License for that Work shall terminate
      as of the date such litigation is filed.

   4. Redistribution. You may reproduce and distribute copies of the
      Work or Derivative Works thereof in any medium, with or without
      modifications, and in Source or Object form, provided that You
      meet the following conditions:

      (a) You must give any other recipients of the Work or
          Derivative Works a copy of this License; and

      (b) You must cause any modified files to carry prominent notices
          stating that You changed the files; and

      (c) You must retain, in the Source form of any Derivative Works
          that You distribute, all copyright, patent, trademark, and
          attribution notices from the Source form of the Work,
          excluding those notices that do not pertain to any part of
          the Derivative Works; and

      (d) If the Work includes a "NOTICE" text file as part of its
          distribution, then any Derivative Works that You distribute must
          include a readable copy of the attribution notices contained
          within such NOTICE file, excluding those notices that do not
          pertain to any part of the Derivative Works, in at least one
          of the following places: within a NOTICE text file distributed
          as part of the Derivative Works; within the Source form or
          documentation, if provided along with the Derivative Works; or,
          within a display generated by the Derivative Works, if and
          wherever such third-party notices normally appear. The contents
          of the NOTICE file are for informational purposes only and
          do not modify the License. You may add Your own attribution
          notices within Derivative Works that You distribute, alongside
          or as an addendum to the NOTICE text from the Work, provided
          that such additional attribution notices cannot be construed
          as modifying the License.

      You may add Your own copyright statement to Your modifications and
      may provide additional or different license terms and conditions
      for use, reproduction, or distribution of Your modifications, or
      for any such Derivative Works as a whole, provided Your use,
      reproduction, and distribution of the Work otherwise complies with
      the conditions stated in this License.

   5. Submission of Contributions. Unless You explicitly state otherwise,
      any Contribution intentionally submitted for inclusion in the Work
      by You to the Licensor shall be under the terms and conditions of
      this License, without any additional terms or conditions.
      Notwithstanding the above, nothing herein shall supersede or modify
      the terms of any separate license agreement you may have executed
      with Licensor regarding such Contributions.

   6. Trademarks. This License does not grant permission to use the trade
      names, trademarks, service marks, or product names of the Licensor,
      except as required for reasonable and customary use in describing the
      origin of the Work and reproducing the content of the NOTICE file.

   7. Disclaimer of Warranty. Unless required by applicable law or
      agreed to in writing, Licensor provides the Work (and each
      Contributor provides its Contributions) on an "AS IS" BASIS,
      WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
      implied, including, without limitation, any warranties or conditions
      of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
      PARTICULAR PURPOSE. You are solely responsible for determining the
      appropriateness of using or redistributing the Work and assume any
      risks associated with Your exercise of permissions under this License.

   8. Limitation of Liability. In no event and under no legal theory,
      whether in tort (including negligence), contract, or otherwise,
      unless required by applicable law (such as deliberate and grossly
      negligent acts) or agreed to in writing, shall any Contributor be
      liable to You for damages, including any direct, indirect, special,
      incidental, or consequential damages of any character arising as a
      result of this License or out of the use or inability to use the
      Work (including but not limited to damages for loss of goodwill,
      work stoppage, computer failure or malfunction, or any and all
      other commercial damages or losses), even if such Contributor
      has been advised of the possibility of such damages.

   9. Accepting Warranty or Additional Liability. While redistributing
      the Work or Derivative Works thereof, You may choose to offer,
      and charge a fee for, acceptance of support, warranty, indemnity,
      or other liability obligations and/or rights consistent with this
      License. However, in accepting such obligations, You may act only
      on Your own behalf and on Your sole responsibility, not on behalf
      of any other Contributor, and only if You agree to indemnify,
      defend, and hold each Contributor harmless for any liability
      incurred by, or claims asserted against, such Contributor by reason
      of your accepting any such warranty or additional liability.

   END OF TERMS AND CONDITIONS

   APPENDIX: How to apply the Apache License to your work.

      To apply the Apache License to your work, attach the following
      boilerplate notice, with the fields enclosed by brackets "[]"
      replaced with your own identifying information. (Don't include
      the brackets!)  The text should be enclosed in the appropriate
      comment syntax for the file format. We also recommend that a
      file or class name and description of purpose be included on the
      same "printed page" as the copyright notice for easier
      identification within third-party archives.

   Copyright [yyyy] [name of copyright owner]

   Licensed under the Apache License, Version 2.0 (the "License");
   you may not use this file except in compliance with the License.
   You may obtain a copy of the License at

       http://www.apache.org/licenses/LICENSE-2.0

   Unless required by applicable law or agreed to in writing, software
   distributed under the License is distributed on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
   See the License for the specific language governing permissions and
   limitations under the License.


Licenses for support code
-------------------------

Parts of the TLS test suite are under the Go license. This code is not included
in BoringSSL (i.e. libcrypto and libssl) when compiled, however, so
distributing code linked against BoringSSL does not trigger this license:

Copyright (c) 2009 The Go Authors. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * Neither the name of Google Inc. nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.


BoringSSL uses the Chromium test infrastructure to run a continuous build,
trybots etc. The scripts which manage this, and the script for generating build
metadata, are under the Chromium license. Distributing code linked against
BoringSSL does not trigger this license.

Copyright 2015 The Chromium Authors. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * Neither the name of Google Inc. nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### B.18 适用：`ring 0.17.14` 的 `LICENSE-other-bits`

```text
Copyright 2015-2025 Brian Smith.

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY
SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION
OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN
CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
```

### B.19 适用：`ring 0.17.14` 的 `third_party/fiat/LICENSE`

```text
The Apache License, Version 2.0 (Apache-2.0)

Copyright 2015-2020 the fiat-crypto authors (see the AUTHORS file)

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

    http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.
```

### B.20 适用：`ring 0.17.14` 的 `src/polyfill/once_cell/LICENSE-APACHE`

```text
                              Apache License
                        Version 2.0, January 2004
                     http://www.apache.org/licenses/

TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

1. Definitions.

   "License" shall mean the terms and conditions for use, reproduction,
   and distribution as defined by Sections 1 through 9 of this document.

   "Licensor" shall mean the copyright owner or entity authorized by
   the copyright owner that is granting the License.

   "Legal Entity" shall mean the union of the acting entity and all
   other entities that control, are controlled by, or are under common
   control with that entity. For the purposes of this definition,
   "control" means (i) the power, direct or indirect, to cause the
   direction or management of such entity, whether by contract or
   otherwise, or (ii) ownership of fifty percent (50%) or more of the
   outstanding shares, or (iii) beneficial ownership of such entity.

   "You" (or "Your") shall mean an individual or Legal Entity
   exercising permissions granted by this License.

   "Source" form shall mean the preferred form for making modifications,
   including but not limited to software source code, documentation
   source, and configuration files.

   "Object" form shall mean any form resulting from mechanical
   transformation or translation of a Source form, including but
   not limited to compiled object code, generated documentation,
   and conversions to other media types.

   "Work" shall mean the work of authorship, whether in Source or
   Object form, made available under the License, as indicated by a
   copyright notice that is included in or attached to the work
   (an example is provided in the Appendix below).

   "Derivative Works" shall mean any work, whether in Source or Object
   form, that is based on (or derived from) the Work and for which the
   editorial revisions, annotations, elaborations, or other modifications
   represent, as a whole, an original work of authorship. For the purposes
   of this License, Derivative Works shall not include works that remain
   separable from, or merely link (or bind by name) to the interfaces of,
   the Work and Derivative Works thereof.

   "Contribution" shall mean any work of authorship, including
   the original version of the Work and any modifications or additions
   to that Work or Derivative Works thereof, that is intentionally
   submitted to Licensor for inclusion in the Work by the copyright owner
   or by an individual or Legal Entity authorized to submit on behalf of
   the copyright owner. For the purposes of this definition, "submitted"
   means any form of electronic, verbal, or written communication sent
   to the Licensor or its representatives, including but not limited to
   communication on electronic mailing lists, source code control systems,
   and issue tracking systems that are managed by, or on behalf of, the
   Licensor for the purpose of discussing and improving the Work, but
   excluding communication that is conspicuously marked or otherwise
   designated in writing by the copyright owner as "Not a Contribution."

   "Contributor" shall mean Licensor and any individual or Legal Entity
   on behalf of whom a Contribution has been received by Licensor and
   subsequently incorporated within the Work.

2. Grant of Copyright License. Subject to the terms and conditions of
   this License, each Contributor hereby grants to You a perpetual,
   worldwide, non-exclusive, no-charge, royalty-free, irrevocable
   copyright license to reproduce, prepare Derivative Works of,
   publicly display, publicly perform, sublicense, and distribute the
   Work and such Derivative Works in Source or Object form.

3. Grant of Patent License. Subject to the terms and conditions of
   this License, each Contributor hereby grants to You a perpetual,
   worldwide, non-exclusive, no-charge, royalty-free, irrevocable
   (except as stated in this section) patent license to make, have made,
   use, offer to sell, sell, import, and otherwise transfer the Work,
   where such license applies only to those patent claims licensable
   by such Contributor that are necessarily infringed by their
   Contribution(s) alone or by combination of their Contribution(s)
   with the Work to which such Contribution(s) was submitted. If You
   institute patent litigation against any entity (including a
   cross-claim or counterclaim in a lawsuit) alleging that the Work
   or a Contribution incorporated within the Work constitutes direct
   or contributory patent infringement, then any patent licenses
   granted to You under this License for that Work shall terminate
   as of the date such litigation is filed.

4. Redistribution. You may reproduce and distribute copies of the
   Work or Derivative Works thereof in any medium, with or without
   modifications, and in Source or Object form, provided that You
   meet the following conditions:

   (a) You must give any other recipients of the Work or
       Derivative Works a copy of this License; and

   (b) You must cause any modified files to carry prominent notices
       stating that You changed the files; and

   (c) You must retain, in the Source form of any Derivative Works
       that You distribute, all copyright, patent, trademark, and
       attribution notices from the Source form of the Work,
       excluding those notices that do not pertain to any part of
       the Derivative Works; and

   (d) If the Work includes a "NOTICE" text file as part of its
       distribution, then any Derivative Works that You distribute must
       include a readable copy of the attribution notices contained
       within such NOTICE file, excluding those notices that do not
       pertain to any part of the Derivative Works, in at least one
       of the following places: within a NOTICE text file distributed
       as part of the Derivative Works; within the Source form or
       documentation, if provided along with the Derivative Works; or,
       within a display generated by the Derivative Works, if and
       wherever such third-party notices normally appear. The contents
       of the NOTICE file are for informational purposes only and
       do not modify the License. You may add Your own attribution
       notices within Derivative Works that You distribute, alongside
       or as an addendum to the NOTICE text from the Work, provided
       that such additional attribution notices cannot be construed
       as modifying the License.

   You may add Your own copyright statement to Your modifications and
   may provide additional or different license terms and conditions
   for use, reproduction, or distribution of Your modifications, or
   for any such Derivative Works as a whole, provided Your use,
   reproduction, and distribution of the Work otherwise complies with
   the conditions stated in this License.

5. Submission of Contributions. Unless You explicitly state otherwise,
   any Contribution intentionally submitted for inclusion in the Work
   by You to the Licensor shall be under the terms and conditions of
   this License, without any additional terms or conditions.
   Notwithstanding the above, nothing herein shall supersede or modify
   the terms of any separate license agreement you may have executed
   with Licensor regarding such Contributions.

6. Trademarks. This License does not grant permission to use the trade
   names, trademarks, service marks, or product names of the Licensor,
   except as required for reasonable and customary use in describing the
   origin of the Work and reproducing the content of the NOTICE file.

7. Disclaimer of Warranty. Unless required by applicable law or
   agreed to in writing, Licensor provides the Work (and each
   Contributor provides its Contributions) on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
   implied, including, without limitation, any warranties or conditions
   of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
   PARTICULAR PURPOSE. You are solely responsible for determining the
   appropriateness of using or redistributing the Work and assume any
   risks associated with Your exercise of permissions under this License.

8. Limitation of Liability. In no event and under no legal theory,
   whether in tort (including negligence), contract, or otherwise,
   unless required by applicable law (such as deliberate and grossly
   negligent acts) or agreed to in writing, shall any Contributor be
   liable to You for damages, including any direct, indirect, special,
   incidental, or consequential damages of any character arising as a
   result of this License or out of the use or inability to use the
   Work (including but not limited to damages for loss of goodwill,
   work stoppage, computer failure or malfunction, or any and all
   other commercial damages or losses), even if such Contributor
   has been advised of the possibility of such damages.

9. Accepting Warranty or Additional Liability. While redistributing
   the Work or Derivative Works thereof, You may choose to offer,
   and charge a fee for, acceptance of support, warranty, indemnity,
   or other liability obligations and/or rights consistent with this
   License. However, in accepting such obligations, You may act only
   on Your own behalf and on Your sole responsibility, not on behalf
   of any other Contributor, and only if You agree to indemnify,
   defend, and hold each Contributor harmless for any liability
   incurred by, or claims asserted against, such Contributor by reason
   of your accepting any such warranty or additional liability.

END OF TERMS AND CONDITIONS

APPENDIX: How to apply the Apache License to your work.

   To apply the Apache License to your work, attach the following
   boilerplate notice, with the fields enclosed by brackets "[]"
   replaced with your own identifying information. (Don't include
   the brackets!)  The text should be enclosed in the appropriate
   comment syntax for the file format. We also recommend that a
   file or class name and description of purpose be included on the
   same "printed page" as the copyright notice for easier
   identification within third-party archives.

Copyright [yyyy] [name of copyright owner]

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

	http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.
```

### B.21 适用：`ring 0.17.14` 的 `src/polyfill/once_cell/LICENSE-MIT`

```text
Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHOR OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
```

### B.22 适用：`rustix 1.1.6` 的 `COPYRIGHT`

```text
Short version for non-lawyers:

`rustix` is triple-licensed under Apache 2.0 with the LLVM Exception,
Apache 2.0, and MIT terms.


Longer version:

Copyrights in the `rustix` project are retained by their contributors.
No copyright assignment is required to contribute to the `rustix`
project.

Some files include code derived from Rust's `libstd`; see the comments in
the code for details.

Except as otherwise noted (below and/or in individual files), `rustix`
is licensed under:

 - the Apache License, Version 2.0, with the LLVM Exception
   <LICENSE-Apache-2.0_WITH_LLVM-exception> or
   <http://llvm.org/foundation/relicensing/LICENSE.txt>
 - the Apache License, Version 2.0
   <LICENSE-APACHE> or
   <http://www.apache.org/licenses/LICENSE-2.0>,
 - or the MIT license
   <LICENSE-MIT> or
   <http://opensource.org/licenses/MIT>,

at your option.
```

### B.23 适用：`rustix-linux-procfs 0.1.1` 的 `COPYRIGHT`

```text
Short version for non-lawyers:

`rustix-linux-procfs` is triple-licensed under Apache 2.0 with the LLVM Exception,
Apache 2.0, and MIT terms.


Longer version:

Copyrights in the `rustix-linux-procfs` project are retained by their contributors.
No copyright assignment is required to contribute to the `rustix-linux-procfs`
project.

Some files include code derived from Rust's `libstd`; see the comments in
the code for details.

Except as otherwise noted (below and/or in individual files), `rustix-linux-procfs`
is licensed under:

 - the Apache License, Version 2.0, with the LLVM Exception
   <LICENSE-Apache-2.0_WITH_LLVM-exception> or
   <http://llvm.org/foundation/relicensing/LICENSE.txt>
 - the Apache License, Version 2.0
   <LICENSE-APACHE> or
   <http://www.apache.org/licenses/LICENSE-2.0>,
 - or the MIT license
   <LICENSE-MIT> or
   <http://opensource.org/licenses/MIT>,

at your option.
```

### B.24 适用：`security-framework 3.7.0` 的 `THIRD_PARTY`

```text
This project contains documentation adapted from Apple Inc.'s Security Framework
under the following license:

APPLE PUBLIC SOURCE LICENSE
Version 2.0 -  August 6, 2003

Please read this License carefully before downloading this software.  By downloading or using this software, you are agreeing to be bound by the terms of this License.  If you do not or cannot agree to the terms of this License, please do not download or use the software.

Apple Note:  In January 2007, Apple changed its corporate name from "Apple Computer, Inc." to "Apple Inc."  This change has been reflected below and copyright years updated, but no other changes have been made to the APSL 2.0.

1.  General; Definitions.  This License applies to any program or other work which Apple Inc. ("Apple") makes publicly available and which contains a notice placed by Apple identifying such program or work as "Original Code" and stating that it is subject to the terms of this Apple Public Source License version 2.0 ("License").  As used in this License:

1.1  "Applicable Patent Rights" mean:  (a) in the case where Apple is the grantor of rights, (i) claims of patents that are now or hereafter acquired, owned by or assigned to Apple and (ii) that cover subject matter contained in the Original Code, but only to the extent necessary to use, reproduce and/or distribute the Original Code without infringement; and (b) in the case where You are the grantor of rights, (i) claims of patents that are now or hereafter acquired, owned by or assigned to You and (ii) that cover subject matter in Your Modifications, taken alone or in combination with Original Code.

1.2 "Contributor" means any person or entity that creates or contributes to the creation of Modifications.

1.3  "Covered Code" means the Original Code, Modifications, the combination of Original Code and any Modifications, and/or any respective portions thereof.

1.4 "Externally Deploy" means: (a) to sublicense, distribute or otherwise make Covered Code available, directly or indirectly, to anyone other than You; and/or (b) to use Covered Code, alone or as part of a Larger Work, in any way to provide a service, including but not limited to delivery of content, through electronic communication with a client other than You.

1.5 "Larger Work" means a work which combines Covered Code or portions thereof with code not governed by the terms of this License.

1.6 "Modifications" mean any addition to, deletion from, and/or change to, the substance and/or structure of the Original Code, any previous Modifications, the combination of Original Code and any previous Modifications, and/or any respective portions thereof.  When code is released as a series of files, a Modification is:  (a) any addition to or deletion from the contents of a file containing Covered Code; and/or (b) any new file or other representation of computer program statements that contains any part of Covered Code. 

1.7 "Original Code" means (a) the Source Code of a program or other work as originally made available by Apple under this License, including the Source Code of any updates or upgrades to such programs or works made available by Apple under this License, and that has been expressly identified by Apple as such in the header file(s) of such work; and (b) the object code compiled from such Source Code and originally made available by Apple under this License

1.8 "Source Code" means the human readable form of a program or other work that is suitable for making modifications to it, including all modules it contains, plus any associated interface definition files, scripts used to control compilation and installation of an executable (object code).

1.9 "You" or "Your" means an individual or a legal entity exercising rights under this License.  For legal entities, "You" or "Your" includes any entity which controls, is controlled by, or is under common control with, You, where "control" means (a) the power, direct or indirect, to cause the direction or management of such entity, whether by contract or otherwise, or (b) ownership of fifty percent (50%) or more of the outstanding shares or beneficial ownership of such entity.

2.  Permitted Uses; Conditions & Restrictions.   Subject to the terms and conditions of this License, Apple hereby grants You, effective on the date You accept this License and download the Original Code, a world-wide, royalty-free, non-exclusive license, to the extent of Apple's Applicable Patent Rights and copyrights covering the Original Code, to do the following:

2.1 Unmodified Code.  You may use, reproduce, display, perform, internally distribute within Your organization, and Externally Deploy verbatim, unmodified copies of the Original Code, for commercial or non-commercial purposes, provided that in each instance:

(a) You must retain and reproduce in all copies of Original Code the copyright and other proprietary notices and disclaimers of Apple as they appear in the Original Code, and keep intact all notices in the Original Code that refer to this License; and

(b)     You must include a copy of this License with every copy of Source Code of Covered Code and documentation You distribute or Externally Deploy, and You may not offer or impose any terms on such Source Code that alter or restrict this License or the recipients' rights hereunder, except as permitted under Section 6.

2.2 Modified Code.  You may modify Covered Code and use, reproduce, display, perform, internally distribute within Your organization, and Externally Deploy Your Modifications and Covered Code, for commercial or non-commercial purposes, provided that in each instance You also meet all of these conditions:

(a) You must satisfy all the conditions of Section 2.1 with respect to the Source Code of the Covered Code; 

(b) You must duplicate, to the extent it does not already exist, the notice in Exhibit A in each file of the Source Code of all Your Modifications, and cause the modified files to carry prominent notices stating that You changed the files and the date of any change; and

(c) If You Externally Deploy Your Modifications, You must make Source Code of all Your Externally Deployed Modifications either available to those to whom You have Externally Deployed Your Modifications, or publicly available.  Source Code of Your Externally Deployed Modifications must be released under the terms set forth in this License, including the license grants set forth in Section 3 below, for as long as you Externally Deploy the Covered Code or twelve (12) months from the date of initial External Deployment, whichever is longer. You should preferably distribute the Source Code of Your Externally Deployed Modifications electronically (e.g. download from a web site).

2.3 Distribution of Executable Versions.  In addition, if You Externally Deploy Covered Code (Original Code and/or Modifications) in object code, executable form only, You must include a prominent notice, in the code itself as well as in related documentation, stating that Source Code of the Covered Code is available under the terms of this License with information on how and where to obtain such Source Code.  

2.4 Third Party Rights.  You expressly acknowledge and agree that although Apple and each Contributor grants the licenses to their respective portions of the Covered Code set forth herein, no assurances are provided by Apple or any Contributor that the Covered Code does not infringe the patent or other intellectual property rights of any other entity. Apple and each Contributor disclaim any liability to You for claims brought by any other entity based on infringement of intellectual property rights or otherwise. As a condition to exercising the rights and licenses granted hereunder, You hereby assume sole responsibility to secure any other intellectual property rights needed, if any. For example, if a third party patent license is required to allow You to distribute the Covered Code, it is Your responsibility to acquire that license before distributing the Covered Code.

3.  Your Grants.  In consideration of, and as a condition to, the licenses granted to You under this License, You hereby grant to any person or entity receiving or distributing Covered Code under this License a non-exclusive, royalty-free, perpetual, irrevocable license, under Your Applicable Patent Rights and other intellectual property rights (other than patent) owned or controlled by You, to use, reproduce, display, perform, modify, sublicense, distribute and Externally Deploy Your Modifications of the same scope and extent as Apple's licenses under Sections 2.1 and 2.2 above.  

4.  Larger Works.  You may create a Larger Work by combining Covered Code with other code not governed by the terms of this License and distribute the Larger Work as a single product.  In each such instance, You must make sure the requirements of this License are fulfilled for the Covered Code or any portion thereof. 

5.  Limitations on Patent License.   Except as expressly stated in Section 2, no other patent rights, express or implied, are granted by Apple herein.  Modifications and/or Larger Works may require additional patent licenses from Apple which Apple may grant in its sole discretion.  

6.  Additional Terms.  You may choose to offer, and to charge a fee for, warranty, support, indemnity or liability obligations and/or other rights consistent with the scope of the license granted herein ("Additional Terms") to one or more recipients of Covered Code. However, You may do so only on Your own behalf and as Your sole responsibility, and not on behalf of Apple or any Contributor. You must obtain the recipient's agreement that any such Additional Terms are offered by You alone, and You hereby agree to indemnify, defend and hold Apple and every Contributor harmless for any liability incurred by or claims asserted against Apple or such Contributor by reason of any such Additional Terms. 

7.  Versions of the License.  Apple may publish revised and/or new versions of this License from time to time.  Each version will be given a distinguishing version number.  Once Original Code has been published under a particular version of this License, You may continue to use it under the terms of that version. You may also choose to use such Original Code under the terms of any subsequent version of this License published by Apple.  No one other than Apple has the right to modify the terms applicable to Covered Code created under this License.  

8.  NO WARRANTY OR SUPPORT.  The Covered Code may contain in whole or in part pre-release, untested, or not fully tested works.  The Covered Code may contain errors that could cause failures or loss of data, and may be incomplete or contain inaccuracies.  You expressly acknowledge and agree that use of the Covered Code, or any portion thereof, is at Your sole and entire risk.  THE COVERED CODE IS PROVIDED "AS IS" AND WITHOUT WARRANTY, UPGRADES OR SUPPORT OF ANY KIND AND APPLE AND APPLE'S LICENSOR(S) (COLLECTIVELY REFERRED TO AS "APPLE" FOR THE PURPOSES OF SECTIONS 8 AND 9) AND ALL CONTRIBUTORS EXPRESSLY DISCLAIM ALL WARRANTIES AND/OR CONDITIONS, EXPRESS OR IMPLIED, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES AND/OR CONDITIONS OF MERCHANTABILITY, OF SATISFACTORY QUALITY, OF FITNESS FOR A PARTICULAR PURPOSE, OF ACCURACY, OF QUIET ENJOYMENT, AND NONINFRINGEMENT OF THIRD PARTY RIGHTS.  APPLE AND EACH CONTRIBUTOR DOES NOT WARRANT AGAINST INTERFERENCE WITH YOUR ENJOYMENT OF THE COVERED CODE, THAT THE FUNCTIONS CONTAINED IN THE COVERED CODE WILL MEET YOUR REQUIREMENTS, THAT THE OPERATION OF THE COVERED CODE WILL BE UNINTERRUPTED OR ERROR-FREE, OR THAT DEFECTS IN THE COVERED CODE WILL BE CORRECTED.  NO ORAL OR WRITTEN INFORMATION OR ADVICE GIVEN BY APPLE, AN APPLE AUTHORIZED REPRESENTATIVE OR ANY CONTRIBUTOR SHALL CREATE A WARRANTY.  You acknowledge that the Covered Code is not intended for use in the operation of nuclear facilities, aircraft navigation, communication systems, or air traffic control machines in which case the failure of the Covered Code could lead to death, personal injury, or severe physical or environmental damage.

9.  LIMITATION OF LIABILITY. TO THE EXTENT NOT PROHIBITED BY LAW, IN NO EVENT SHALL APPLE OR ANY CONTRIBUTOR BE LIABLE FOR ANY INCIDENTAL, SPECIAL, INDIRECT OR CONSEQUENTIAL DAMAGES ARISING OUT OF OR RELATING TO THIS LICENSE OR YOUR USE OR INABILITY TO USE THE COVERED CODE, OR ANY PORTION THEREOF, WHETHER UNDER A THEORY OF CONTRACT, WARRANTY, TORT (INCLUDING NEGLIGENCE), PRODUCTS LIABILITY OR OTHERWISE, EVEN IF APPLE OR SUCH CONTRIBUTOR HAS BEEN ADVISED OF THE POSSIBILITY OF SUCH DAMAGES AND NOTWITHSTANDING THE FAILURE OF ESSENTIAL PURPOSE OF ANY REMEDY. SOME JURISDICTIONS DO NOT ALLOW THE LIMITATION OF LIABILITY OF INCIDENTAL OR CONSEQUENTIAL DAMAGES, SO THIS LIMITATION MAY NOT APPLY TO YOU. In no event shall Apple's total liability to You for all damages (other than as may be required by applicable law) under this License exceed the amount of fifty dollars ($50.00).

10. Trademarks.  This License does not grant any rights to use the trademarks or trade names  "Apple", "Mac", "Mac OS", "QuickTime", "QuickTime Streaming Server" or any other trademarks, service marks, logos or trade names belonging to Apple (collectively "Apple Marks") or to any trademark, service mark, logo or trade name belonging to any Contributor.  You agree not to use any Apple Marks in or as part of the name of products derived from the Original Code or to endorse or promote products derived from the Original Code other than as expressly permitted by and in strict compliance at all times with Apple's third party trademark usage guidelines which are posted at http://www.apple.com/legal/guidelinesfor3rdparties.html.  

11. Ownership. Subject to the licenses granted under this License, each Contributor retains all rights, title and interest in and to any Modifications made by such Contributor.  Apple retains all rights, title and interest in and to the Original Code and any Modifications made by or on behalf of Apple ("Apple Modifications"), and such Apple Modifications will not be automatically subject to this License.  Apple may, at its sole discretion, choose to license such Apple Modifications under this License, or on different terms from those contained in this License or may choose not to license them at all.  

12. Termination.  

12.1    Termination.  This License and the rights granted hereunder will terminate:

(a) automatically without notice from Apple if You fail to comply with any term(s) of this License and fail to cure such breach within 30 days of becoming aware of such breach;
(b) immediately in the event of the circumstances described in Section 13.5(b); or
(c) automatically without notice from Apple if You, at any time during the term of this License, commence an action for patent infringement against Apple; provided that Apple did not first commence an action for patent infringement against You in that instance.

12.2    Effect of Termination.  Upon termination, You agree to immediately stop any further use, reproduction, modification, sublicensing and distribution of the Covered Code.  All sublicenses to the Covered Code which have been properly granted prior to termination shall survive any termination of this License.  Provisions which, by their nature, should remain in effect beyond the termination of this License shall survive, including but not limited to Sections 3, 5, 8, 9, 10, 11, 12.2 and 13.  No party will be liable to any other for compensation, indemnity or damages of any sort solely as a result of terminating this License in accordance with its terms, and termination of this License will be without prejudice to any other right or remedy of any party.

13.     Miscellaneous.

13.1    Government End Users.   The Covered Code is a "commercial item" as defined in FAR 2.101.  Government software and technical data rights in the Covered Code include only those rights customarily provided to the public as defined in this License. This customary commercial license in technical data and software is provided in accordance with FAR 12.211 (Technical Data) and 12.212 (Computer Software) and, for Department of Defense purchases, DFAR 252.227-7015 (Technical Data -- Commercial Items) and 227.7202-3 (Rights in Commercial Computer Software or Computer Software Documentation).  Accordingly, all U.S. Government End Users acquire Covered Code with only those rights set forth herein.

13.2    Relationship of Parties.  This License will not be construed as creating an agency, partnership, joint venture or any other form of legal association between or among You, Apple or any Contributor, and You will not represent to the contrary, whether expressly, by implication, appearance or otherwise.

13.3    Independent Development.   Nothing in this License will impair Apple's right to acquire, license, develop, have others develop for it, market and/or distribute technology or products that perform the same or similar functions as, or otherwise compete with, Modifications, Larger Works, technology or products that You may develop, produce, market or distribute.

13.4    Waiver; Construction.  Failure by Apple or any Contributor to enforce any provision of this License will not be deemed a waiver of future enforcement of that or any other provision.  Any law or regulation which provides that the language of a contract shall be construed against the drafter will not apply to this License.

13.5    Severability.  (a) If for any reason a court of competent jurisdiction finds any provision of this License, or portion thereof, to be unenforceable, that provision of the License will be enforced to the maximum extent permissible so as to effect the economic benefits and intent of the parties, and the remainder of this License will continue in full force and effect.  (b) Notwithstanding the foregoing, if applicable law prohibits or restricts You from fully and/or specifically complying with Sections 2 and/or 3 or prevents the enforceability of either of those Sections, this License will immediately terminate and You must immediately discontinue any use of the Covered Code and destroy all copies of it that are in your possession or control.

13.6    Dispute Resolution.  Any litigation or other dispute resolution between You and Apple relating to this License shall take place in the Northern District of California, and You and Apple hereby consent to the personal jurisdiction of, and venue in, the state and federal courts within that District with respect to this License. The application of the United Nations Convention on Contracts for the International Sale of Goods is expressly excluded.

13.7    Entire Agreement; Governing Law.  This License constitutes the entire agreement between the parties with respect to the subject matter hereof.  This License shall be governed by the laws of the United States and the State of California, except that body of California law concerning conflicts of law. 

Where You are located in the province of Quebec, Canada, the following clause applies:  The parties hereby confirm that they have requested that this License and all related documents be drafted in English.  Les parties ont exigé que le présent contrat et tous les documents connexes soient rédigés en anglais.

EXHIBIT A. 

"Portions Copyright (c) 1999-2007 Apple Inc.  All Rights Reserved.

This file contains Original Code and/or Modifications of Original Code as defined in and that are subject to the Apple Public Source License Version 2.0 (the 'License').  You may not use this file except in compliance with the License.  Please obtain a copy of the License at http://www.opensource.apple.com/apsl/ and read it before using this file.

The Original Code and all software distributed under the License are distributed on an 'AS IS' basis, WITHOUT WARRANTY OF ANY KIND, EITHER EXPRESS OR IMPLIED, AND APPLE HEREBY DISCLAIMS ALL SUCH WARRANTIES, INCLUDING WITHOUT LIMITATION, ANY WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE, QUIET ENJOYMENT OR NON-INFRINGEMENT.  Please see the License for the specific language governing rights and limitations under the License."
```

### B.25 适用：`sha1_smol 1.0.1` 的 `AUTHORS`

```text
- Armin Ronacher
- Koka El Kiwi
```

### B.26 适用：`simd_helpers 0.1.1` 的 `THIRD_PARTY_NOTICES.md`

```text
# Third-party notices

## All versions

No third-party code is copied into this crate or into the code emitted by its
procedural macros. Code generated by `simd_helpers` is licensed under the same
[MIT license](LICENSE) as the crate itself, with no additional terms.

## Version 0.1.1 and newer

The crate has no dependencies.

## Version 0.1.0

Version 0.1.0 declared a build-time dependency on:

- `quote` 1.0.2 — MIT OR Apache-2.0 — <https://github.com/dtolnay/quote>
- `proc-macro2` 1.0.5 — MIT OR Apache-2.0 — <https://github.com/dtolnay/proc-macro2>
- `unicode-xid` 0.2.0 — MIT OR Apache-2.0 — <https://github.com/unicode-rs/unicode-xid>

These were compile-time-only dependencies of the procedural macro. They were
not redistributed as part of the published archive, and none of their code is
emitted into or linked into downstream crates. Their licenses are reproduced in
their respective crates; no additional attribution is required for code
generated by `simd_helpers`.
```

### B.27 适用：`simplecss 0.2.2` 的 `AUTHORS`

```text
# This is the list of SimpleCSS's significant contributors.
#
# This does not necessarily list everyone who has contributed code,
# especially since many employees of one corporation may be contributing.
# To see the full list of contributors, see the revision history in
# source control.
Yevhenii Reizner
```

### B.28 适用：`svgtypes 0.16.2` 的 `AUTHORS`

```text
# This is the list of svgtypes' significant contributors.
#
# This does not necessarily list everyone who has contributed code,
# especially since many employees of one corporation may be contributing.
# To see the full list of contributors, see the revision history in
# source control.
Yevhenii Reizner
```

### B.29 适用：`uds_windows 1.2.1` 的 `THIRDPARTYNOTICES`

```text
Third Party Notices

***

rust
Copyright 2016 The Rust Project Developers
Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:
The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.
THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.

***

mio
Copyright (c) 2014 Carl Lerche and other MIO contributors
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:
The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.
THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.

***

miow
Copyright (c) 2014 Alex Crichton
Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:
The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.
THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
```

### B.30 适用：`unicode-bidi 0.3.18` 的 `AUTHORS`

```text
This software was written by the following people:

Matt Brubeck <mbrubeck@limpet.net>
Behnam Esfahbod <behnam@zwnj.org>
```

### B.31 适用：`unicode-bidi 0.3.18` 的 `COPYRIGHT`

```text
This project is copyright 2015, The Servo Project Developers (given in the
file AUTHORS).

Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
http://www.apache.org/licenses/LICENSE-2.0> or the MIT license <LICENSE-MIT or
http://opensource.org/licenses/MIT>, at your option. All files in the project
carrying such notice may not be copied, modified, or distributed except
according to those terms.
```

### B.32 适用：`unicode-properties 0.1.3` 的 `COPYRIGHT`；`unicode-segmentation 1.14.0` 的 `COPYRIGHT`；`unicode-width 0.2.3` 的 `COPYRIGHT`

```text
Licensed under the Apache License, Version 2.0
<LICENSE-APACHE or
http://www.apache.org/licenses/LICENSE-2.0> or the MIT
license <LICENSE-MIT or http://opensource.org/licenses/MIT>,
at your option. All files in the project carrying such
notice may not be copied, modified, or distributed except
according to those terms.
```

### B.33 适用：`utf8_iter 1.1.0` 的 `COPYRIGHT`

```text
Copyright Mozilla Foundation

Licensed under the Apache License (Version 2.0), or the MIT license,
(the "Licenses") at your option. You may not use this file except in
compliance with one of the Licenses. You may obtain copies of the
Licenses at:

   https://www.apache.org/licenses/LICENSE-2.0
   https://opensource.org/licenses/MIT

Unless required by applicable law or agreed to in writing, software
distributed under the Licenses is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the Licenses for the specific language governing permissions and
limitations under the Licenses.

--

Test code is dedicated to the Public Domain when so designated (see
the individual files for PD/CC0-dedicated sections).

--

The implementation for Utf8CharIndices was adapted from the
CharIndices implementation of the Rust standard library at revision
ab32548539ec38a939c1b58599249f3b54130026
(https://github.com/rust-lang/rust/blob/ab32548539ec38a939c1b58599249f3b54130026/library/core/src/str/iter.rs).

Excerpt from https://github.com/rust-lang/rust/blob/ab32548539ec38a939c1b58599249f3b54130026/COPYRIGHT ,
which refers to
https://github.com/rust-lang/rust/blob/ab32548539ec38a939c1b58599249f3b54130026/LICENSE-APACHE
and
https://github.com/rust-lang/rust/blob/ab32548539ec38a939c1b58599249f3b54130026/LICENSE-MIT
:

For full authorship information, see the version control history or
https://thanks.rust-lang.org

Except as otherwise noted (below and/or in individual files), Rust is
licensed under the Apache License, Version 2.0 <LICENSE-APACHE> or
<http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
<LICENSE-MIT> or <http://opensource.org/licenses/MIT>, at your option.
```

### B.34 适用：`utf_types 1.0.0` 的 `COPYRIGHT`

```text
Copyright Mozilla Foundation

Licensed under the Apache License (Version 2.0), or the MIT license,
(the "Licenses") at your option. You may not use this file except in
compliance with one of the Licenses. You may obtain copies of the
Licenses at:

   https://www.apache.org/licenses/LICENSE-2.0
   https://opensource.org/licenses/MIT

Unless required by applicable law or agreed to in writing, software
distributed under the Licenses is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the Licenses for the specific language governing permissions and
limitations under the Licenses.

--

Test code is dedicated to the Public Domain when so designated (see
the individual files for PD/CC0-dedicated sections).
```
