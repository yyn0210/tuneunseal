# TuneUnseal 安全说明（SECURITY）

版本：0.6.2  
更新日期：2026-12-31

> 说明：本文件由运营者 `janeluo` 发布，说明 TuneUnseal 公开版本的安全模型、发布签名现状与漏洞报告渠道。本文件不构成执业律师出具的法律意见，也不构成对任何法域产品安全合规性的保证。

## 1. 支持的版本

| 版本 | 支持状态 |
| --- | --- |
| 0.6.x | 接收安全报告并发布修复 |
| 更早版本 | 不再维护，请升级至最新版本 |

## 2. 自动更新安全模型

TuneUnseal 的更新流程遵循“默认不联网、HTTPS、签名清单、下载校验、安装前双重校验、用户显式确认”的原则：

1. **无内置更新地址**：应用不再内置任何更新服务器域名，`DEFAULT_UPDATE_URL` 为空；`updates.tuneunseal.app` 等历史默认地址会在设置加载时被清除。
2. **默认关闭自动检查**：`auto_check_updates` 默认 `false`，未配置地址时不会发起任何更新请求。
3. **仅允许 HTTPS**：更新清单地址与更新包 `url` 必须是 HTTPS；明文 HTTP、FTP 等一律拒绝。
4. **Ed25519 清单签名**：每个 `tuneunseal.update.v2` 清单必须携带 `signature` 与 `key_id`，由应用内置公钥使用 Ed25519 验签。签名覆盖 `schema`、`version`、`url`、`sha256`、`size`、`key_id`；任何字段被篡改、缺失签名、未知密钥或错误签名都会被拒绝。`notes` 仅用于展示，不在签名范围内。
5. **拒绝降级**：清单版本必须严格高于当前版本；低于当前版本会以“已拒绝降级”失败，等于当前版本视为已是最新。
6. **下载后校验**：严格按清单声明的 `size` 限制下载并校验实际字节数等于声明值，同时校验 SHA-256；任一失败都会删除 `.part` 临时文件，成功后才原子重命名为最终文件。
7. **安装前校验与显式确认**：安装前重新校验更新包大小与 SHA-256，再次要求调用方传入 `user_confirmed = true`，并调用系统级安装包签名校验：
   - Windows：`Get-AuthenticodeSignature` 要求状态为 `Valid` 且存在签名者证书（Authenticode）；
   - macOS：`codesign --verify --deep --strict` 通过，并通过 `spctl --assess`（Developer ID 签名 + 公证/Gatekeeper 评估）；
   - 其他平台：没有受支持的安装包签名机制，直接失败关闭。
8. **过渡策略（当前生效）**：由于发布签名证书尚未配置，`AUTO_INSTALL_ENABLED = false`，`install_update` 会返回“过渡策略”错误，应用不自动启动下载的安装包。更新界面在下载校验完成后展示来源、版本、SHA-256、清单签名状态与安装包签名状态说明，并引导用户手动核验和运行安装包。只有签名流水线（见第 6 节）落地后才能将 `AUTO_INSTALL_ENABLED` 改为 `true`。

## 3. 更新签名密钥

| 项目 | 值 |
| --- | --- |
| `key_id` | `tuneunseal-release-2026` |
| 算法 | Ed25519（`ring`） |
| 公钥（hex，内置） | `cf5e5666ea678b0e977d091eec503dbb32a789152cedb45bd8a604f09127c938` |
| 私钥存储 | 仓库外受控密钥库/发布密钥（**不提交到仓库，不写入 CI 明文变量**） |
| 签名工具 | `tools/sign-update-manifest.py` |
| 规范签名载荷 | `tuneunseal.update.v2\nversion=...\nurl=...\nsha256=...\nsize=...\nkey_id=...\n` |

**密钥管理要求：**

- 私钥仅由发布负责人保管于受控密钥库（如 HSM、KMS 或加密密钥库），访问须双人审批并留存审计记录。
- 不得将私钥写入仓库、`docs/`、CI 日志、发布包或环境变量明文；签名在受控发布环境离线或受控执行。
- 签名前须核对 `version`、`url`（HTTPS）与安装包 `sha256`/`size` 来自同一构建产物。
- **轮换与吊销**：如怀疑泄露，立即停止分发并使用新密钥对生成新 `key_id` 与公钥，通过已签名的新版本应用替换内置公钥并公告；旧密钥签名的清单在轮换后不再被新版本接受。轮换时须同步更新 `docs/examples/update-manifest.example.json` 与 `SECURITY.md`。
- 当前公钥对应的私钥生成于 2026-12-29。**截至 0.6.0 发布，该私钥的正式密钥库托管位置、指纹核验与双人审批记录尚未由发布负责人完成核验**；因此当前不签发在线更新清单，也不启用自动安装更新。启用前须完成托管核验、轮换（如需要）并同步更新示例清单与本表。

## 4. 发布与安装包签名

- Windows 安装包应使用受信任代码签名证书（EV/OV 代码签名）通过 `signtool` 签名并带时间戳。
- macOS 安装包应使用 Developer ID Application 证书签名（Hardened Runtime）并通过 `notarytool` 公证与 `stapler` 装订。
- 用于签名的证书文件、密码只存放在 CI Secret（发布环境受保护变量）中，不进入仓库。
- 当前 0.6.2 发布构建**未配置 Windows Authenticode 证书，macOS 使用 ad-hoc 签名且未公证**；发布流水线输出 `SIGNING_STATUS: blocked`，Release 说明中如实披露。应用保持过渡策略、禁用自动安装更新，用户需自行核验 SHA-256 后手动安装。

**所需 CI Secrets（在发布环境配置后生效）：**

- Windows：`TUNEUNSEAL_WIN_SIGN_CERT_B64`（Base64 编码的 PFX）、`TUNEUNSEAL_WIN_SIGN_CERT_PASSWORD`、可选 `TUNEUNSEAL_SIGN_TIMESTAMP_URL`；
- macOS：`TUNEUNSEAL_MACOS_CERT_P12_B64`、`TUNEUNSEAL_MACOS_CERT_PASSWORD`、`TUNEUNSEAL_MACOS_SIGN_IDENTITY`、`TUNEUNSEAL_MACOS_NOTARY_APPLE_ID`、`TUNEUNSEAL_MACOS_NOTARY_TEAM_ID`、`TUNEUNSEAL_MACOS_NOTARY_PASSWORD`（签名 keychain 密码由流水线每次随机生成，不需要单独配置 secret）。

## 5. 安全设计与限制

- 旧版内置高风险能力（加密音频转换、内置在线曲库抓取、用户自定义外部音源清单等）已从 0.6.0 源码与依赖中移除；0.6.1 起恢复由已安装插件按授权提供的在线搜索/播放/下载、通用封面嵌入与下载目录设置，0.6.2 保持同一合规边界，公开源码仍不内置任何音源、平台品牌或协议密钥，`node tools/scan-sensitive.mjs source` 与 `artifacts` 会在 CI 中失败关闭扫描旧版实现回流。
- 插件在 WASM 沙箱中运行，需用户授权目录/网络/配置等权限；插件审计记录保存在本地。`.tupkg` 当前没有发布者数字签名或来源验签，插件 `author` 字段可被伪造；只应从可信来源安装插件。
- 应用不收集遥测，不内置更新地址，不请求管理员权限。
- 本地数据以普通文件保存，安全边界依赖操作系统账户权限；没有本地数据加密承诺（插件密钥库密钥文件与密文位于同一用户数据目录）。
- 过渡策略期间更新安装需要用户手动执行，因此请从可信官方渠道获取安装包并核对发布页公布的 SHA-256。

## 6. 发布签名流水线与启用条件

1. 在发布环境配置上述 Secrets 并保护发布环境（人工审批）。
2. 运行发布工作流，依次执行：构建 → 签名（Windows `signtool` / macOS `codesign + notarytool + stapler`）→ 验证签名 → 生成 SBOM（CycloneDX）→ 合规文件与敏感内容扫描 → 等待人工审批 → 发布。
3. 验证签名成功且公证通过后，将 `AUTO_INSTALL_ENABLED` 改为 `true`，同步更新本文档“过渡策略”描述，再发布启用自动安装的版本。
4. 使用 `tools/sign-update-manifest.py` 为每个发布产物签署 `latest.json` 清单，并随发布资产一并分发；在私钥托管核验完成前不执行此步骤。

## 7. 漏洞报告与披露

- **报告渠道**：GitHub 私有漏洞报告（`https://github.com/yyn0210/tuneunseal/security/advisories/new`）。请勿在公开 issue 中披露未修复漏洞细节；如无法使用私有报告，可先在 GitHub Issues 联系维护者请求私下沟通。
- **请在报告中提供**：受影响版本、复现步骤、影响说明与概念验证（如适用），并留下可用的联系方式。
- **响应目标**：运营者在 3 个工作日内确认收到报告，在 10 个工作日内给出初步评估；对高严重性漏洞，目标在 30 日内提供修复或缓解方案，其余按评估结果安排。上述为善意目标，受复现条件、上游依赖、维护者可用性及适用法律强制要求影响，不构成对特定时限的保证。
- 我们承诺在修复发布前不公开未修复漏洞细节，并在修复后视情况致谢报告者（除非报告者要求匿名）。
- 运营者当前未公布专用安全邮箱，不通过未验证邮箱接收报告；任何声称代表 TuneUnseal 的邮箱或私人账号均不代表运营者，除非其在本仓库或应用内明确公示。

## 8. 当前限制与持续改进事项

- **发布签名**：尚未配置 Windows Authenticode 证书与 macOS Developer ID/公证账号；在完成采购、保管、签名验证与轮换流程前，继续维持 `AUTO_INSTALL_ENABLED=false` 并在 Release 中如实披露。
- **更新签名密钥**：正式私钥的密钥库托管位置、指纹与双人审批记录尚未完成核验；核验前不发布在线更新清单。
- **依赖与漏洞扫描**：仓库配置了 `cargo-deny` 许可证/依赖策略与敏感内容扫描；生产发布前应在 CI 中实际通过，并逐步建立定期依赖漏洞数据库扫描。
- **插件包签名**：未来如公开分发插件或允许应用内直接获取插件，应先实现发布者签名、来源验证、撤回与下架机制，并重新进行风险评估。
- **跨境与合规**：项目通过 GitHub 向不同法域分发，未对每个法域的消费者保护、产品安全或网络安全要求作出保证；在特定地区上架、收费或新增在线服务前，应寻求当地专业意见。
