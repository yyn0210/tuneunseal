# TuneUnseal v0.6.0 发布说明

| 项目 | 内容 |
| --- | --- |
| 版本 | `0.6.0` |
| 发布日期 | 2026-12-30 |
| 运营主体 | `janeluo` |
| 项目域名 | `tuneunseal.janeluo.com`（当前未部署网站或域名邮箱） |
| 发布渠道 | GitHub Releases（`yyn0210/tuneunseal`），经 `workflow_dispatch` + `publish=true` + 人工审批发布 |
| 许可证 | NCL-1.0（`LicenseRef-NCL-1.0`，自定义非 OSI/SPDX 许可证；详见 `LICENSE`、`NOTICE`） |
| 支持平台 | Windows x86_64、Linux x86_64（`.deb` / `.tar.gz`）、macOS（universal 或 arm64+x64，以本次 Release 实际资产为准） |

## 重要提示

- **未签名 / 未公证**：本版本 Windows 安装包未做 Authenticode 代码签名，macOS 应用仅做 ad-hoc 签名、未做 Apple Developer ID 签名与公证（`SIGNING_STATUS: blocked`）。请下载后先按 `SHA256SUMS.txt` 核对摘要；Windows SmartScreen 或 macOS Gatekeeper 可能提示，按系统提示手动放行。
- **自动安装更新已禁用（过渡策略）**：`AUTO_INSTALL_ENABLED = false`。应用不内置默认更新地址、默认关闭自动检查；即使用户自行配置 HTTPS 更新清单并下载更新包，当前版本也不会自动启动安装，仅允许打开下载目录后手动校验和安装。本版本不发布自动更新清单，也不执行在线更新部署。
- **无音源插件**：公开仓库与发布包不含任何音源插件、`.tupkg` 或 `.wasm` 插件；应用仅提供通用插件宿主。用户自行安装的第三方插件及其访问的第三方服务由用户与插件提供者自行负责。
- **与音乐平台无关联**：TuneUnseal 与各音乐平台无任何关联，未获其授权或认可。本应用为本地曲库播放器与通用插件宿主，不提供音乐内容，不内置账号登录或内容接口。
- **法律文本**：`PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md` 已按运营者确认信息完成更新（运营主体 `janeluo`、项目域名 `tuneunseal.janeluo.com`、公开联系与投诉渠道为 GitHub Issues、安全漏洞使用 GitHub 私有漏洞报告、适用中国大陆法律）。上述文本为项目合规文本，不构成执业律师出具的正式法律意见。

## 相比 v0.5.0 的主要变更

### 1. 移除高风险功能，聚焦本地播放器 + 通用插件宿主

- 删除加密音乐文件解析、解密、导出模块与 CLI 命令、测试向量及相关文档；
- 移除内置第三方平台音源适配、第三方协议常量、固定设备标识、代理域名与模拟客户端请求头；
- 移除自定义 JSON 音源、特定音乐宿主适配、整曲下载、封面嵌入下载、`remote/` 在线缓存与下载目录设置；
- 移除未核实许可证的依赖（`unlock-music/cli`、`@jixun/kugou-crypto`、`ncm2mp3-core` 等不再出现在依赖、源码、SBOM 或安装包中）；
- 保留本地曲库扫描与播放、标签/歌词/歌单/M3U、均衡器/DSP、频谱、托盘与媒体键、可选插件驱动的在线元数据搜索。

### 2. 插件宿主 v2

- `.tupkg` 插件运行在 wasmtime `wasm32-wasip1` 沙箱中：无预打开目录、无环境变量/参数、无网络套接字；
- 插件不可提供 HTML/JavaScript/WebView；界面由宿主按固定槽位与声明式配置表单渲染；
- 安装向导逐项确认网络主机与文件读写权限（允许 / 每次询问 / 拒绝；文件可限定目录），默认拒绝；权限可随时修改或撤销并立即生效；
- 受控 `http_request` 与 `file_request`：逐跳校验主机白名单、阻断私网/回环/链路本地/组播/CGNAT/文档地址、限制请求与响应大小、阻止路径穿越与符号链接逃逸；跨主机重定向时剥离 `Authorization`/`Cookie`/`Proxy-Authorization`；
- 插件配置中的 secret 使用 AES-256-GCM 本地密钥库存放，界面只写不读；密钥文件与密文位于同一用户数据目录，安全边界依赖操作系统账户权限；
- 审计日志记录权限与调用（不记录 secret 值与文件内容），2 MiB 轮转；
- **限制**：`.tupkg` 当前无发布者数字签名或来源验签，`author` 字段可被伪造；本版本不公开分发插件。

### 3. 自动更新安全加固

- 移除默认更新地址（`DEFAULT_UPDATE_URL` 为空），默认关闭自动检查；旧配置中的历史地址在加载/保存时清除；
- 清单 schema 升级为 `tuneunseal.update.v2`，强制 HTTPS；重定向逐跳校验，拒绝跳转到 HTTP/FTP 等非 HTTPS 目标；
- Ed25519 离线签名验签（内置发布公钥），拒绝未知 `key_id`、篡改、缺失签名与版本降级；
- 限制清单/安装包大小，下载写入 `.part` 并在校验实际大小与 SHA-256 后原子重命名；
- 安装前重新校验大小/SHA-256，要求用户显式确认，并执行平台签名验证（Windows Authenticode / macOS `codesign` + `spctl`，其他平台 fail-closed）；
- 过渡策略 `AUTO_INSTALL_ENABLED = false`：签名证书未配置期间不自动启动安装包。

### 4. 合规文件、应用内告知与许可证治理

- 更新 8 份合规文件：`LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md`、`PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md`；
- 应用首次启动展示法律告知（不同意则退出）；设置页提供“法律与隐私”“网络与数据说明”、本地数据目录查看与清空、举报/投诉模板复制与说明；
- 第三方许可清单由 `tools/generate_third_party_notices.py` 生成并经 `--check` 校验；保留 MPL-2.0 组件源码获取说明与许可证全文；
- 新增 CycloneDX 1.5 SBOM 生成与校验，随发布资产分发；
- 发布资产合规校验在五份法律文件仍含发布前占位内容时阻断发布。

### 5. 发布工程与文档

- `Package` 工作流：`workflow_dispatch` + `publish=true` + 匹配 `v<version>` tag + `release` environment 人工审批才发布；推送 tag 仅执行构建与校验；
- macOS Bundle ID 更新为 `com.janeluo.tuneunseal`（对应项目域名 `tuneunseal.janeluo.com`）；
- 本地发布脚本回归套件 `packaging/test-release-scripts.sh`、`actionlint`、`shellcheck` 通过；`docs/release-checklist.md` 提供发布前逐项核对清单；
- 公开文档移除平台品牌对齐表述，统一为通用桌面音乐播放器定位。

## 安装包与校验

本次 GitHub Release 包含以下类别资产（具体文件名与校验值以 Release 页面及 `SHA256SUMS.txt` 为准）：

| 类别 | 文件 |
| --- | --- |
| Windows | `TuneUnseal-0.6.0-Setup.exe`（x64） |
| Linux | `TuneUnseal-0.6.0-linux-x86_64.deb`、`TuneUnseal-0.6.0-linux-x86_64.tar.gz` |
| macOS | `TuneUnseal-0.6.0-macos-universal.dmg`（或 arm64 + x64 两个 dmg，按本次构建实际为准） |
| 校验和 | `SHA256SUMS.txt` 及各平台 `SHA256SUMS-*.txt` |
| SBOM | `tuneunseal-sbom-0.6.0.cdx.json`（CycloneDX 1.5） |
| 合规文件 | `LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md`、`PRIVACY.md`、`TERMS.md`、`COPYRIGHT.md`、`TAKEDOWN.md`、`SECURITY.md` |
| 签名状态 | `SIGNING_STATUS-windows.txt`、`SIGNING_STATUS-macos.txt`（如实记录 `blocked`） |

请将 Release 全部资产与 `SHA256SUMS.txt` 下载到同一目录后校验：

```bash
sha256sum -c SHA256SUMS.txt        # Linux
shasum -a 256 -c SHA256SUMS.txt    # macOS
```

Windows PowerShell 可执行 `Get-FileHash .\TuneUnseal-0.6.0-Setup.exe -Algorithm SHA256`（或 `certutil -hashfile TuneUnseal-0.6.0-Setup.exe SHA256`），与 `SHA256SUMS.txt` 中对应摘要比对。

## 已知限制

1. 未取得执业律师就 v0.6.0 出具的签章书面意见；本版本依据运营者确认及项目内部复审计结果发布，相关法律文本不替代执业律师意见。
2. 商标与项目域名未完成官方检索、注册或权属确认；本版本不宣称任何注册商标，不使用域名邮箱或未验证邮箱作为联系方式。
3. Git 历史、旧 tag 与旧版本 Release 的清理及凭据轮换按运营者授权执行；第三方服务侧凭据（如历史网关/设备标识）无法由本项目单方轮换，需原服务方处理；GitHub 服务端缓存对象清理可能仍需平台支持。
4. Windows Authenticode 与 macOS Developer ID/公证凭证未配置，安装包未签名/未公证；自动安装更新关闭。
5. 更新签名私钥的正式密钥库托管位置、指纹与双人审批记录未完成核验；本版本不部署在线更新清单。
6. 三平台安装包由 GitHub Actions 构建；本地仅在 Windows 完成构建与测试验证，Linux/macOS 构建结果以实际工作流日志与验证脚本为准。
7. 插件包 `.tupkg` 无发布者签名，仅限自用场景；不随公开版本分发。

## 相关文档

- `README.md` — 功能、构建、插件宿主、自动更新、法律与版权说明
- `docs/release-checklist.md` — 发布前逐项检查清单
- `PRIVACY.md` / `TERMS.md` / `COPYRIGHT.md` / `TAKEDOWN.md` / `SECURITY.md` — 合规文件
- `THIRD_PARTY_NOTICES.md` / `NOTICE` / `LICENSE`
- `docs/plugin-spec.md` — 插件清单/ABI/权限规范
- `docs/packaging.md` — 三平台打包、签名与校验说明
