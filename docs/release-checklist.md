# 发布前检查清单（M2 合规与安全发布）

发布 TuneUnseal 版本前按本清单逐项核对并在发布记录中保留证据。涉及具体运营主体、联系方式、适用法域、签名证书或公证账号的条目，必须在法务/运营/发布负责人确认后填写，不得自行编造。

## 1. 版本与源码

- [ ] 版本号同时更新 4 处并保持一致：根 `Cargo.toml` 的 `[workspace.package].version`、`crates/tuneunseal-core/src/model.rs` 的 `APP_VERSION` 与 `APP_USER_AGENT`、`crates/tuneunseal-app/src/cli.rs` 的 `HELP_TEXT`、`crates/tuneunseal-app/tests/cli_tests.rs` 的版本断言。
- [ ] 运行 `cargo update --workspace --offline` 同步 `Cargo.lock`，`packaging/check-version.sh --root . --print-version-only` 输出目标版本。
- [ ] 无未提交改动；分支/提交已同步到发布所用提交，且公开仓库镜像不包含 `.comet/`、`docs/comet/`、`.agents/`、`AGENTS.md`、私有插件仓库内容或签名私钥。
- [ ] `node tools/scan-sensitive.mjs source` 通过（无平台品牌、已移除能力、私有仓库名、历史依赖或敏感值）。

## 2. 合规文件与法律信息

- [ ] `LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md` 与五份 M2 合规文件（`PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md`）均存在且非空。
- [ ] `PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md` 中的运营主体、联系渠道、适用法域、责任限制、响应时限与投诉流程已由运营方确认并替换发布前占位内容（v0.6.0 已按产品负责人 2026-12-30 决定完成：运营主体 `janeluo`、项目域名 `tuneunseal.janeluo.com`、GitHub Issues/私有漏洞报告渠道、中国大陆法律）；`tools/check_compliance_artifacts.py --release-assets` 不得再出现占位内容。
- [ ] 三份主要法律文档（隐私/条款/版权）保留显著声明：**与各音乐平台无任何关联、未获授权或认可**。
- [ ] 如涉及第三方许可（含 MPL-2.0 等文件级 copyleft 组件），`THIRD_PARTY_NOTICES.md` 已同步并保留源码获取方式；`unlock-music/cli`、`@jixun/kugou-crypto`、`ncm2mp3-core` 等已移除依赖未回流。
- [ ] 法律文件/合规文本如有实质修改，已按需由执业律师复核；本清单与仓库内合规审查文档不替代正式法律意见。

## 3. 自动检查（本地可复现）

- [ ] `python tools/generate_third_party_notices.py --check` 通过。
- [ ] `python tools/check_compliance_artifacts.py --repo-only` 通过。
- [ ] `python tools/generate_sbom.py --version <version> --output dist/tuneunseal-sbom-<version>.cdx.json` 生成成功，且 `--check` 检查同一路径通过；SBOM 中无已移除依赖。
- [ ] `cargo test --workspace` 与 `cargo build -p tuneunseal-app` 通过。
- [ ] `bash -n packaging/*.sh`、PowerShell 语法解析、`actionlint`、`shellcheck -S warning packaging/*.sh`、`bash packaging/test-release-scripts.sh`（当前 188 项断言）通过。
- [ ] `cargo deny check licenses bans sources` 通过（CI `license-policy` job；本地未安装时以 CI 结果为准并记录）。

## 4. 签名、公证与过渡策略

- [ ] 确认 Windows Authenticode 与 macOS Developer ID/公证凭证是否已配置到仓库 secrets：
  - Windows：`TUNEUNSEAL_WIN_SIGN_CERT_B64`、`TUNEUNSEAL_WIN_SIGN_CERT_PASSWORD`（可选 `TUNEUNSEAL_SIGN_TIMESTAMP_URL`）。
  - macOS：`TUNEUNSEAL_MACOS_CERT_P12_B64`、`TUNEUNSEAL_MACOS_CERT_PASSWORD`、`TUNEUNSEAL_MACOS_SIGN_IDENTITY`、`TUNEUNSEAL_MACOS_NOTARY_APPLE_ID`、`TUNEUNSEAL_MACOS_NOTARY_TEAM_ID`、`TUNEUNSEAL_MACOS_NOTARY_PASSWORD`。
- [ ] 若凭证已配置：确认构建日志与 `dist/SIGNING_STATUS-windows.txt` / `dist/SIGNING_STATUS-macos.txt` 均为 `SIGNING_STATUS: signed`，`verify-windows.ps1 -RequireSigned`/`TUNEUNSEAL_REQUIRE_SIGNING=1` 与 `verify-macos.sh` 的签名/公证校验通过。
- [ ] 若凭证未配置：确认构建产物附带 `SIGNING_STATUS: blocked` 阻塞说明，Release 正文如实说明**未签名/未公证**，且应用保持过渡策略 `AUTO_INSTALL_ENABLED = false`（安装确认弹层仅允许打开下载目录并手动校验，不执行自动安装）。
- [ ] 发布说明不宣称已完成未实际执行的签名、公证或上架。

## 5. 打包与 CI 发布

- [ ] `Package` 工作流 `preflight` 通过，目标 tag 等于 `v<version>`。
- [ ] `windows`、`linux`、`macos`、`sbom` 全部成功；各平台 artifact 包含安装包、`SHA256SUMS-*.txt`、SBOM 与 8 份合规文件，Windows/macOS 另含 `SIGNING_STATUS-*.txt`。
- [ ] `compliance` 通过：`node tools/scan-sensitive.mjs artifacts release-assets` 与 `python tools/check_compliance_artifacts.py --release-assets release-assets --version <version>` 无错误。
- [ ] 仓库 Settings → Environments 中 `release` 已配置 required reviewers；`publish` job 仅在 `workflow_dispatch` + `publish=true` + 匹配 tag + `yyn0210/tuneunseal` 时运行。**禁止通过推送 tag 自动发布**；推送 tag 只做构建与校验。
- [ ] `publish` 等待并完成人工审批后，确认 Release 资产包含三平台安装包（macOS universal 或 dual 成对）、统一 `SHA256SUMS.txt`（覆盖安装包、SBOM 与 8 份合规文件）、SBOM 与 8 份合规文件；发布前按需检查 draft/Release 说明与资产清单。
- [ ] 抽查 `SHA256SUMS.txt` 与 GitHub Release digest 一致；Release 正文包含合规文件/SBOM 列表、签名状态与过渡策略提示、`tuneunseal.update.v2` 说明及文档链接。

## 6. 自动更新清单（如本次另行部署）

- [ ] 清单 schema 为 `tuneunseal.update.v2`，仅使用 HTTPS 更新地址，客户端无默认更新地址且默认关闭自动检查。
- [ ] 使用离线保存的发布私钥通过 `python tools/sign-update-manifest.py` 签名；私钥不进入仓库、CI 日志或 Release 资产，公钥指纹与 `SECURITY.md` 记录一致。
- [ ] 清单包含 `version`、`url`、`sha256`、`size`、`key_id`、`signature`；版本号高于当前版本（降级会被客户端拒绝），安装包大小与 SHA-256 与已发布资产一致。
- [ ] 在 Windows/macOS 上按安装包签名校验要求验证通过；凭证未就绪时保持自动安装关闭，由用户手动校验安装。

## 7. 发布后

- [ ] 记录发布 tag、工作流运行链接、Release 链接、签名状态、SBOM 校验结果与已知遗留项（例如未配置的签名凭证、更新签名私钥托管核验、历史镜像缓存清理与第三方凭据轮换状态）。
- [ ] 若需要撤回发布，不直接删除 Release 资产；按内部发布管理流程处理并通知用户。

## 8. 发布记录：v0.6.0（2026-12-30）

| 项目 | 记录 |
| --- | --- |
| 版本 / Tag | `0.6.0` / `v0.6.0`（annotated tag 对象 `69f549c0a0919e42c3d5137ee4057b3518b7a340`） |
| 公开快照 commit | `c1a13743243f8fd0df6c2a8ebdfc8fccdf84f34d`（`origin/master` 与 tag 指向同一提交） |
| 工作流 | `Package` 运行 `52586760386`（`workflow_dispatch` on `v0.6.0`，`macos_mode=universal`，`publish=true`，`release` environment 人工审批；全部 job 成功）：`https://github.com/yyn0210/tuneunseal/actions/runs/52586760386` |
| Lint | `52586751687`（tag）与 `52586741693`（master）均 `completed/success`（`cargo-deny`、notices、SBOM、`actionlint`/`shellcheck`、发布脚本回归 188 项） |
| Release | `https://github.com/yyn0210/tuneunseal/releases/tag/v0.6.0`（非 draft、非 prerelease） |
| 发布资产（16） | `TuneUnseal-0.6.0-Setup.exe`、`TuneUnseal-0.6.0-linux-x86_64.deb`、`TuneUnseal-0.6.0-linux-x86_64.tar.gz`、`TuneUnseal-0.6.0-macos-universal.dmg`、`tuneunseal-sbom-0.6.0.cdx.json`、`SHA256SUMS.txt`、`LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md`、`PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md`、`SIGNING_STATUS-windows.txt`、`SIGNING_STATUS-macos.txt`；`SHA256SUMS.txt` 覆盖其余 15 个资产且摘要与 GitHub digest 全部一致，合规文件 UTF-8 LF 与仓库一致 |
| 签名状态 | `SIGNING_STATUS: blocked`（Windows 未 Authenticode 签名；macOS 仅 ad-hoc、未 Developer ID 签名/公证）；`AUTO_INSTALL_ENABLED = false`；Release 正文与 README 已如实披露；未部署在线更新清单 |
| SBOM | `tuneunseal-sbom-0.6.0.cdx.json`（CycloneDX，784 组件，确定性校验通过，337,634 bytes） |
| 已知遗留项 | 未署名/未公证（所有者接受）；私有 Gitea 历史重写、第三方上游凭据轮换、Gitea 令牌/传输切换未执行；更新签名私钥托管核验未完成；GitHub 旧对象在平台 GC 前可能仍可按 SHA 访问；Linux/macOS 仅在 GitHub Actions 构建验证，未做交互式启动/原生 arm64 运行；商业化/上架/规模化分发前需律师复核跨境与国内资质 |

## 9. 发布记录：v0.6.1（2026-12-30）

| 项目 | 记录 |
| --- | --- |
| 版本 / Tag | `0.6.1` / `v0.6.1`（annotated tag 对象 `170c88dc301a326c6c6871f1108a8a56101a16a9`） |
| 变更内容 | 合并 PRODUCT-115（恢复插件驱动在线搜索/播放/下载，`6c5b395`）、PRODUCT-116（文档对齐，`9459e86`）、PRODUCT-117（错误前缀、下载回退与 URL `net_guard` 加固，`ed8532b`），版本升级与扫描规则/文档对齐提交 `eeaf306`；`docs/design/ui-design.md` 两处冲突按 PRODUCT-116 文案解决（“播放 28px”与空表头“播放”列）；`docs/plugin-spec.md` 自动合并 |
| 公开快照 commit | `c615a2d8b7b0ea99c45356955fd0940248977341`（`origin/master` 与 tag 指向同一提交；完整仓库 `private/master` 为 `eeaf306` 加本次发布记录提交） |
| 工作流 | `Package` 运行 `52684975120`（`workflow_dispatch` on `v0.6.1`，`macos_mode=universal`，`publish=true`，`release` environment 人工审批；全部 7 个 job 成功）：`https://github.com/yyn0210/tuneunseal/actions/runs/52684975120`；tag push 触发的 `Package` 运行 `52683379600` 仅构建校验、不发布，已取消 |
| Lint | `52682718255`（master）与 `52683379689`（tag）均 `completed/success`（`cargo-deny`、notices、SBOM、合规检查、敏感扫描、`actionlint`/`shellcheck`、发布脚本回归测试） |
| 本地验证 | 最终 `master` `eeaf306` 上 `cargo test --workspace --no-fail-fast` 通过（252 passed / 0 failed / 2 ignored，ignored 为 `real_device`）；`packaging/check-version.sh --root .` 输出 `0.6.1`；`generate_third_party_notices.py --check`、`check_compliance_artifacts.py --repo-only`、SBOM 生成（784 组件、版本 `0.6.1`）、`bash -n packaging/*.sh`、`bash packaging/test-release-scripts.sh`（188 项，0 失败）、`node tools/scan-sensitive.mjs source`（227 文件，0 禁止项）通过 |
| Release | `https://github.com/yyn0210/tuneunseal/releases/tag/v0.6.1`（非 draft、非 prerelease，public 页面 HTTP 200 可访问） |
| 发布资产（16） | `TuneUnseal-0.6.1-Setup.exe`（12,249,718 bytes）、`TuneUnseal-0.6.1-linux-x86_64.deb`（17,812,260）、`TuneUnseal-0.6.1-linux-x86_64.tar.gz`（24,140,927）、`TuneUnseal-0.6.1-macos-universal.dmg`（34,285,214）、`tuneunseal-sbom-0.6.1.cdx.json`（337,634）、`SHA256SUMS.txt`（1,303）、`LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md`、`PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md`、`SIGNING_STATUS-windows.txt`、`SIGNING_STATUS-macos.txt`；`SHA256SUMS.txt` 覆盖其余 15 个资产，15 条摘要与 GitHub API 资产 digest 全部一致（0 不一致），`SHA256SUMS.txt` 自身 SHA-256 与 GitHub digest 一致；合规文件与 SBOM 实际下载内容校验为有效 UTF-8 LF、与 tag `c615a2d` 仓库内容一致且无“待核实” |
| 发布说明 | Release 正文已更新并在顶部突出「**修复在线搜索插件安装后无法在线播放/下载**」、共享 `net_guard` 安全加固（私网/回环/链路本地/CGNAT 拦截、DNS 重绑定固定、逐跳重定向复检）与合规边界不变；保留安装表、合规文件/SBOM 清单、校验方法、签名/公证披露与 `tuneunseal.update.v2` 说明，无“待核实” |
| 签名状态 | `SIGNING_STATUS: blocked`（Windows 未 Authenticode 签名；macOS 仅 ad-hoc、未 Developer ID 签名/公证）；`AUTO_INSTALL_ENABLED = false`；Release 正文与 `SECURITY.md` 已如实披露；未部署在线更新清单 |
| SBOM | `tuneunseal-sbom-0.6.1.cdx.json`（CycloneDX 1.5，784 组件，组件版本 `0.6.1`，确定性校验通过，337,634 bytes） |
| `v0.6.0` 处置 | 保留 `v0.6.0` Release 及其全部已发布资产与 tag，不删除、不覆盖、不移动 tag |
| 已知遗留项 | 未签名/未公证（所有者接受）；私有 Gitea 历史重写、第三方上游凭据轮换、Gitea 令牌/传输切换未执行；更新签名私钥托管核验未完成；GitHub 旧对象在平台 GC 前可能仍可按 SHA 访问；Linux/macOS 仅在 GitHub Actions 构建验证，未做交互式启动/原生 arm64 运行；商业化/上架/规模化分发前需律师复核跨境与国内资质；本次恢复通用插件驱动在线播放/下载不改变其余合规边界 |

## 10. 发布记录：v0.6.2（2026-12-31）

| 项目 | 记录 |
| --- | --- |
| 版本 / Tag | `0.6.2` / `v0.6.2`（annotated tag 对象 `0e50faf9ba19bd623486c5c3605a718ddabb05ec`，指向公开快照 `72b98881a07077fc2b3645322cbf8128c64bcd40`） |
| 变更内容 | 合并 PRODUCT-121（在线搜索页面 UI/UE 全面优化，`d6848e2`，合并 `bf385ad`）、PRODUCT-124（搜索设置默认收起、统一状态面板、7/6 列结果表、错误处理与键盘/无障碍细节完善及单测补强，`dc57122`，合并 `eef069f`）；发布准备提交 `36d5e4b`；产物敏感扫描修复提交 `6f91987`（`scan-sensitive.mjs artifacts` 跳过压缩容器原始字节匹配，解压后载荷仍由平台 job 与合规 job 扫描） |
| 公开快照 commit | `72b98881a07077fc2b3645322cbf8128c64bcd40`（`origin/master` 与 tag 指向同一提交；完整仓库 `private/master` 为 `6f91987` 加本次发布记录提交） |
| 工作流 | 首次 `Package` 运行 `52915663177` 因 Linux 产物扫描将压缩容器高熵字节误报为敏感项（57 处）而失败，取消后以 `6f91987` 修复；未发布的 `v0.6.2` tag 由 `127cc076a88db54d84da2511a08cb8f7574c2317` 更新至修复后快照 `72b9888`，随后 tag push 触发的 `Package` 运行 `52917431309` 在切换到手动发布运行后取消；最终 `Package` 运行 `52917460559`（`workflow_dispatch` on `v0.6.2`，`macos_mode=universal`，`publish=true`，`release` environment 审批；全部 7 个 job 成功）：`https://github.com/yyn0210/tuneunseal/actions/runs/52917460559`。GitHub approvals API 显示 `release` 审批记录为 `yyn0210` 的 `approved`（comment 为空）；审批后发布 job 于 `2026-12-31T07:15:41Z` 启动，Release 于 `2026-12-31T07:16:19Z` 发布，本次代理未执行审批操作 |
| Lint | `52917431304`（tag）与 `52917393442`（master）均 `completed/success`（`cargo-deny`、notices、SBOM、合规检查、敏感扫描、`actionlint`/`shellcheck`、发布脚本回归测试） |
| 本地验证 | 最终待发布树（`6f91987`）上 `cargo build -p tuneunseal-app` 通过；`cargo test --workspace --no-fail-fast` 通过（263 passed / 0 failed / 2 ignored，ignored 为 `real_device`）；`packaging/check-version.sh --root .` 输出 `0.6.2`；`generate_third_party_notices.py --check`、`check_compliance_artifacts.py --repo-only`、SBOM 生成与 `--check`（784 组件、版本 `0.6.2`）、`bash -n packaging/*.sh`、`bash packaging/test-release-scripts.sh`（188 项，0 失败）、`node tools/scan-sensitive.mjs source`（229 文件，0 禁止项）通过；本地未安装 `cargo-deny`，以 CI `Lint` 结果为准 |
| Release | `https://github.com/yyn0210/tuneunseal/releases/tag/v0.6.2`（非 draft、非 prerelease，`publishedAt=2026-12-31T07:16:19Z`） |
| 发布资产（16） | `TuneUnseal-0.6.2-Setup.exe`（12,281,043 bytes）、`TuneUnseal-0.6.2-linux-x86_64.deb`（17,864,784）、`TuneUnseal-0.6.2-linux-x86_64.tar.gz`（24,212,662）、`TuneUnseal-0.6.2-macos-universal.dmg`（34,417,893）、`tuneunseal-sbom-0.6.2.cdx.json`（337,634）、`SHA256SUMS.txt`（1,303）、`LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md`（322,730）、`PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md`、`SIGNING_STATUS-windows.txt`、`SIGNING_STATUS-macos.txt`；`SHA256SUMS.txt` 覆盖其余 15 个资产，15 条摘要与 GitHub API 资产 digest 全部一致（0 不一致），`SHA256SUMS.txt` 自身 SHA-256 `5e5a9c6d1a30064498b84e81023b9f08c2b6f12c03f4af8b3f852aebcb7d1678` 与 GitHub digest 一致；8 份合规文件实际下载内容均为有效 UTF-8 LF、与 tag `72b9888` 仓库内容一致且无“待核实”；SBOM 重新生成内容 SHA-256 与 Release 资产 digest `54c4346f…` 一致（CycloneDX 1.5，784 组件，版本 `0.6.2`） |
| 发布说明 | Release 正文已更新，顶部突出 PRODUCT-121（在线搜索页面 UI/UE 全面优化）与 PRODUCT-124（搜索设置默认收起、统一状态面板、7/6 列结果表、错误处理与键盘/无障碍细节完善及单测补强）；保留合规边界不变、安装表、合规文件/SBOM 清单、校验方法、签名/公证披露、`tuneunseal.update.v2` 说明，无“待核实” |
| 签名状态 | `SIGNING_STATUS: blocked`（Windows 未 Authenticode 签名；macOS 仅 ad-hoc、未 Developer ID 签名/公证）；`AUTO_INSTALL_ENABLED = false`；Release 正文与 `SECURITY.md` 已如实披露；未部署或上传自动更新清单 |
| SBOM | `tuneunseal-sbom-0.6.2.cdx.json`（CycloneDX 1.5，784 组件，组件版本 `0.6.2`，确定性校验通过，337,634 bytes） |
| 既有版本处置 | 保留 `v0.6.0`、`v0.6.1` 的 Release、全部已发布资产与 tag，不删除、不覆盖、不移动其 tag；`v0.6.2` 标签在首次发布前仅用于未发布的修复前快照，发布后未再移动 |
| 已知遗留项 | 未签名/未公证（所有者接受）；私有 Gitea 历史重写、第三方上游凭据轮换、Gitea 令牌/传输切换未执行；更新签名私钥托管核验未完成；GitHub 旧对象在平台 GC 前可能仍可按 SHA 访问；Linux/macOS 仅在 GitHub Actions 构建验证，未做交互式启动/原生 arm64 运行；商业化/上架/规模化分发前需律师复核跨境与国内资质；本次仅调整在线搜索页面 UI/UE 与审查观察项，不改变其余合规边界 |

## 11. 发布记录：v0.7.0（2027-01-01）

| 项目 | 记录 |
| --- | --- |
| 版本 / Tag | `0.7.0` / `v0.7.0`（annotated tag 对象 `699c153ce3861f892ebfab4eab2b204e2d520b41`，指向公开快照 `268ec7ebe5682f4e38a569c697f2e4afb981ffe1`） |
| 变更内容 | 合并 PRODUCT-154（重新初始化根目录 `AGENTS.md`，`7b4deaf`）、PRODUCT-155（归档 `docs/comet/specs/` 已移除能力历史规格并对齐 `v0.6.2` 口径，`e9fe65e`）、PRODUCT-156（页面滚动与固定区域优化设计基线，`2b8d3fe`，基线提交 `b673dbf`）、PRODUCT-157（页面滚动与固定区域优化：虚拟化在线搜索结果、焦点行固定挂载、滚动位置恢复、吸顶表头对齐、覆盖式滚动条命中与拖拽滚轮抑制等，`f83bf5a`）、PRODUCT-164（在线搜索键盘可访问性：可聚焦控件 Enter/Space 激活、离屏控件焦点自动揭示与可见 1px `accent_border` 焦点环，`2505f08`）；发布准备提交 `b5d9790`（版本升至 `0.7.0`，同步文档、合规文本与 `THIRD_PARTY_NOTICES.md`） |
| 公开快照 commit | `268ec7ebe5682f4e38a569c697f2e4afb981ffe1`（`origin/master` 与 tag 指向同一提交；完整仓库 `private/master` 为 `b5d9790` 加本次发布记录提交） |
| 工作流 | `Package` 运行 `53112405853`（`workflow_dispatch` on `v0.7.0`，`macos_mode=universal`，`publish=true`，`release` environment 人工审批通过；全部 7 个 job 成功：`preflight`、`windows`、`linux`、`macos`、`sbom`、`compliance`、`publish`；`publish` job 于 `2027-01-01T09:13:54Z` 启动、`2027-01-01T09:14:45Z` 完成）：`https://github.com/yyn0210/tuneunseal/actions/runs/53112405853`；tag push 触发的 `Package` 运行 `53112376489` 仅构建校验、不发布，已取消 |
| Lint | `53112351943`（master，`268ec7e`）与 `53112376571`（tag，`268ec7e`）均 `completed/success`（`cargo-deny`、notices、SBOM、合规检查、敏感扫描、`actionlint`/`shellcheck`、发布脚本回归测试） |
| 本地验证 | 最终待发布提交 `b5d9790` 上 `cargo build -p tuneunseal-app` 通过；`cargo test --workspace --no-fail-fast` 通过（285 passed / 0 failed / 2 ignored，ignored 为需真实音频设备的 `real_device`）；`packaging/check-version.sh --root .` 输出 `0.7.0`；`generate_third_party_notices.py --check`、`check_compliance_artifacts.py --repo-only`、SBOM 生成与 `--check`（784 组件、版本 `0.7.0`）、`bash -n packaging/*.sh`、`bash packaging/test-release-scripts.sh`（188 项，0 失败）、`node tools/scan-sensitive.mjs source`（231 文件，0 禁止项）通过；本地未安装 `cargo-deny`，以 CI `Lint` 结果为准 |
| Release | `https://github.com/yyn0210/tuneunseal/releases/tag/v0.7.0`（非 draft、非 prerelease，`publishedAt=2027-01-01T09:14:42Z`） |
| 发布资产（16） | `TuneUnseal-0.7.0-Setup.exe`（12,370,655 bytes）、`TuneUnseal-0.7.0-linux-x86_64.deb`（17,957,750）、`TuneUnseal-0.7.0-linux-x86_64.tar.gz`（24,323,901）、`TuneUnseal-0.7.0-macos-universal.dmg`（34,651,348）、`tuneunseal-sbom-0.7.0.cdx.json`（337,634）、`SHA256SUMS.txt`（1,303）、`LICENSE`（22,305）、`NOTICE`（507）、`THIRD_PARTY_NOTICES.md`（322,730）、`PRIVACY.md`（7,988）、`TERMS.md`（6,557）、`COPYRIGHT.md`（3,191）、`TAKEDOWN.md`（7,063）、`SECURITY.md`（9,840）、`SIGNING_STATUS-windows.txt`（130）、`SIGNING_STATUS-macos.txt`（178）；`SHA256SUMS.txt` 覆盖其余 15 个资产，15 条摘要与 GitHub API 资产 digest 全部一致（0 不一致），`SHA256SUMS.txt` 自身 SHA-256 `d47b1df460d3073dda4f69cddfc1624226e178e0f2648f2b330617611adf188c` 与 GitHub digest 一致；8 份合规文件实际下载内容均为有效 UTF-8 LF、与 tag `268ec7e` 仓库内容字节一致且无“待核实”；SBOM 为有效 UTF-8 LF、CycloneDX 1.5、784 组件、组件版本 `0.7.0`，与本地确定性生成内容字节一致（SHA-256 `5d016f647871fbdeb0046beba75f905bd46f4f105245902b139eb3fe7a19df84`，与 GitHub digest 一致）；`SIGNING_STATUS-windows.txt` 与 `SIGNING_STATUS-macos.txt` 均为 `SIGNING_STATUS: blocked`；大型安装包未在本机完整下载，以 GitHub 资产 digest 与 `SHA256SUMS.txt` 双向核对为准 |
| 发布说明 | Release 正文已更新，顶部突出 PRODUCT-157（页面滚动与固定区域优化）与 PRODUCT-164（在线搜索键盘可访问性修复：Enter/Space 激活、离屏焦点自动揭示、1px `accent_border` 焦点环），并说明 PRODUCT-154/155/156 文档、规格与设计基线更新；保留合规边界不变、安装表、合规文件/SBOM 清单、校验方法、签名/公证披露、`AUTO_INSTALL_ENABLED = false` 与 `tuneunseal.update.v2` 说明，无“待核实” |
| 签名状态 | `SIGNING_STATUS: blocked`（Windows 未 Authenticode 签名；macOS 仅 ad-hoc、未 Developer ID 签名/公证）；`AUTO_INSTALL_ENABLED = false`；Release 正文与 `SECURITY.md` 已如实披露；未部署或上传自动更新清单 |
| SBOM | `tuneunseal-sbom-0.7.0.cdx.json`（CycloneDX 1.5，784 组件，组件版本 `0.7.0`，确定性校验通过，337,634 bytes，SHA-256 `5d016f647871fbdeb0046beba75f905bd46f4f105245902b139eb3fe7a19df84`） |
| 既有版本处置 | 保留 `v0.6.0`、`v0.6.1`、`v0.6.2` 的 Release、全部已发布资产与 tag，不删除、不覆盖、不移动其 tag；本次 `v0.7.0` tag 与已发布快照在发布后未再移动 |
| 已知遗留项 | 未签名/未公证（所有者接受）；私有 Gitea 历史重写、第三方上游凭据轮换、Gitea 令牌/传输切换未执行；更新签名私钥托管核验未完成；GitHub 旧对象在平台 GC 前可能仍可按 SHA 访问；Linux/macOS 仅在 GitHub Actions 构建验证，未做交互式启动/原生 arm64 运行；商业化/上架/规模化分发前需律师复核跨境与国内资质；本次仅包含页面滚动/固定区域优化、在线搜索键盘可访问性修复及文档规格清理，不改变其余合规边界 |

## 12. 发布记录：v0.7.1（2027-01-02）

| 项目 | 记录 |
| --- | --- |
| 版本 / Tag | `0.7.1` / `v0.7.1`（annotated tag 对象 `255912fc1aed541f6c97a26cd7863ec51b21e991`，指向公开快照 `49b86d618105fc2c676d1b35267e63ad202b3614`） |
| 变更内容 | 合并 PRODUCT-173（修复在线搜索歌曲行下载状态徽标位置错误：状态徽标紧跟歌名显示，长标题单行截断且不与「时长」列重叠，同步更新 `docs/design/ui-design.md` §6.5.5；实现提交 `397abef2d07d76007574c6568c68395bed97748e`，合并提交 `4509a7cc9346ff818df97ca0c1f9f782bfc39727`）、`v0.7.0` 发布记录提交 `3c925b3788cf05564f7dcb04de87616335f6b067`；发布准备提交 `4aa69ab`（版本升至 `0.7.1`，同步文档、合规文本与 `THIRD_PARTY_NOTICES.md`） |
| 公开快照 commit | `49b86d618105fc2c676d1b35267e63ad202b3614`（`origin/master` 与 tag 指向同一提交；完整仓库 `private/master` 为 `4aa69ab` 加本次发布记录提交） |
| 工作流 | `Package` 运行 `53167618192`（`workflow_dispatch` on `v0.7.1`，`macos_mode=universal`，`publish=true`，`release` environment 人工审批由 `yyn0210` 批准；全部 7 个 job 成功：`preflight`、`windows`、`linux`、`macos`、`sbom`、`compliance`、`publish`；`publish` job 于 `2027-01-01T17:18:59Z` 启动、`2027-01-01T17:19:37Z` 完成）：`https://github.com/yyn0210/tuneunseal/actions/runs/53167618192`；tag push 触发的 `Package` 运行 `53167602575` 仅构建校验、不发布，已取消 |
| Lint | `53167472020`（master，`49b86d6`）与 `53167602569`（tag，`49b86d6`）均 `completed/success`（`cargo-deny`、notices、SBOM、合规检查、敏感扫描、`actionlint`/`shellcheck`、发布脚本回归测试） |
| 本地验证 | 最终待发布提交 `4aa69ab` 上 `cargo build -p tuneunseal-app` 通过；`cargo test --workspace --no-fail-fast` 通过（285 passed / 0 failed / 2 ignored，ignored 为需真实音频设备的 `real_device`）；`packaging/check-version.sh --root .` 输出 `0.7.1`；`generate_third_party_notices.py --check`、`check_compliance_artifacts.py --repo-only`、SBOM 生成与 `--check`（784 组件、版本 `0.7.1`）、`bash -n packaging/*.sh`、`bash packaging/test-release-scripts.sh`（188 项，0 失败）、`node tools/scan-sensitive.mjs source`（231 文件，0 禁止项）通过；本地未安装 `cargo-deny`，以 CI `Lint` 结果为准 |
| Release | `https://github.com/yyn0210/tuneunseal/releases/tag/v0.7.1`（非 draft、非 prerelease，`publishedAt=2027-01-01T17:19:34Z`） |
| 发布资产（16） | `TuneUnseal-0.7.1-Setup.exe`（12,367,979 bytes）、`TuneUnseal-0.7.1-linux-x86_64.deb`（17,963,026）、`TuneUnseal-0.7.1-linux-x86_64.tar.gz`（24,329,748）、`TuneUnseal-0.7.1-macos-universal.dmg`（34,652,550）、`tuneunseal-sbom-0.7.1.cdx.json`（337,634）、`SHA256SUMS.txt`（1,303）、`LICENSE`（22,305）、`NOTICE`（507）、`THIRD_PARTY_NOTICES.md`（322,730）、`PRIVACY.md`（7,988）、`TERMS.md`（6,557）、`COPYRIGHT.md`（3,191）、`TAKEDOWN.md`（7,063）、`SECURITY.md`（9,840）、`SIGNING_STATUS-windows.txt`（130）、`SIGNING_STATUS-macos.txt`（178）；全部 16 个资产实际下载完成，15 条 `SHA256SUMS.txt` 摘要与 GitHub API 资产 digest 及实际文件 SHA-256 全部一致（0 不一致），`SHA256SUMS.txt` 自身 SHA-256 `a86ea2ce4a4f41307fbd5e0cc6b03e8a3e6e57a5e52e5b68ab5f5ee9433d98cd` 与 GitHub digest 一致；8 份合规文件实际下载内容均为有效 UTF-8 LF、与 tag `49b86d6` 仓库内容字节一致且无“待核实”；SBOM 为有效 UTF-8 LF、CycloneDX 1.5、784 组件、组件版本 `0.7.1`，与本地确定性生成内容字节一致（SHA-256 `6e67d33ac54f43481bfe7b88bfe872f70b1873056ae4ca0880a2bbe663240f62`，与 GitHub digest 一致）；`SIGNING_STATUS-windows.txt` 与 `SIGNING_STATUS-macos.txt` 均为 `SIGNING_STATUS: blocked` |
| 发布说明 | Release 正文已更新，顶部突出 PRODUCT-173（修复在线搜索歌曲行下载状态徽标位置错误：状态徽标紧跟歌名显示、长标题单行截断且不与「时长」列重叠，同步更新 `docs/design/ui-design.md` §6.5.5），并保留合规边界不变、安装表、合规文件/SBOM 清单、校验方法、签名/公证披露、`AUTO_INSTALL_ENABLED = false` 与 `tuneunseal.update.v2` 说明，无“待核实” |
| 签名状态 | `SIGNING_STATUS: blocked`（Windows 未 Authenticode 签名；macOS 仅 ad-hoc、未 Developer ID 签名/公证）；`AUTO_INSTALL_ENABLED = false`；Release 正文与 `SECURITY.md` 已如实披露；未部署或上传自动更新清单 |
| SBOM | `tuneunseal-sbom-0.7.1.cdx.json`（CycloneDX 1.5，784 组件，组件版本 `0.7.1`，确定性校验通过，337,634 bytes，SHA-256 `6e67d33ac54f43481bfe7b88bfe872f70b1873056ae4ca0880a2bbe663240f62`） |
| 既有版本处置 | 保留 `v0.6.0`、`v0.6.1`、`v0.6.2`、`v0.7.0` 的 Release、全部已发布资产与 tag，不删除、不覆盖、不移动其 tag；本次 `v0.7.1` tag 与已发布快照在发布后未再移动 |
| 已知遗留项 | 未签名/未公证（所有者接受）；私有 Gitea 历史重写、第三方上游凭据轮换、Gitea 令牌/传输切换未执行；更新签名私钥托管核验未完成；GitHub 旧对象在平台 GC 前可能仍可按 SHA 访问；Linux/macOS 仅在 GitHub Actions 构建验证，未做交互式启动/原生 arm64 运行；商业化/上架/规模化分发前需律师复核跨境与国内资质；本次仅修复在线搜索歌曲行下载状态徽标位置错误，不改变其余合规边界 |
