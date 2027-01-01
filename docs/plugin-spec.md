# TuneUnseal 插件规范（v2）

本文档定义 TuneUnseal 插件包（`.tupkg`）的格式与限制、`plugin.json` v2 清单、WASM 宿主 ABI v2、宿主函数契约、配置与密钥存储、权限模型（网络主机、文件读写范围）、声明式界面槽位、插件 CLI、审计日志以及 `online-search` v1 JSON 契约。实现位于 `crates/tuneunseal-core/src/plugins/`，界面入口为“设置 → 插件管理”。

> 插件不预置。宿主只负责沙箱执行、权限判定、文件/网络/密钥桥接与宿主渲染的界面；插件不能提供 HTML、JavaScript 或 WebView。在线搜索页面完全由已安装且启用的 `online-search` 插件驱动：宿主通过 `search` 聚合元数据并按需调用 `resolve` 补全直链/格式/大小；用户在线播放时宿主将校验后的音频缓存到 `<cache>/remote/<source_id>/<hash>.<ext>` 后交给播放引擎，下载时写入用户配置/默认下载目录（详见 §6.3）。

## 1. 插件包 `.tupkg`

`.tupkg` 是 ZIP 容器，只允许**根目录**文件，不接受子目录。

| 文件 | 必需 | 说明 |
| --- | --- | --- |
| `plugin.json` | 是 | UTF-8 JSON 清单，≤ 512 KB；安装时按规范化后的清单重写 |
| `plugin.wasm`（或清单 `entry` 指定的文件名） | 是 | 入口 WASM 模块，扩展名必须为 `.wasm`；安装时用 wasmtime 校验可解析 |
| `icon.png` | 否 | 插件图标 |
| `README.md` | 否 | 说明文档 |
| `LICENSE` | 否 | 许可证文本 |
| 清单 `icon` 声明的文件 | 否 | 若清单声明了 `icon`，包内必须存在同名根文件 |

限制与拒绝规则：

- 压缩后的包文件 ≤ 64 MB。
- 包内条目数量（含目录条目）≤ 64。
- 单个文件解压后 ≤ 64 MB，解压后总大小 ≤ 64 MB（按条目声明大小与实际读出大小双重检查）。
- 只接受扩展名 `.tupkg`（大小写不敏感）；非 `.tupkg`、文件头不是 `PK`、或 ZIP 无法解析时返回中文错误。
- 拒绝绝对路径、`..` 路径穿越、`\`、`:`、`/`（只允许根目录文件）、隐藏文件、控制字符及 Windows 保留设备名。
- 拒绝目录条目、符号链接（按 ZIP 属性和 Unix 模式 `0o120000` 判断）以及大小写不敏感的重复条目。
- 拒绝未列出的根目录文件；允许文件集合为：`plugin.json`、入口 WASM、`icon.png`、`README.md`、`LICENSE`，以及清单 `icon` 声明的文件名。
- 安装前校验清单（schema、ID、版本兼容性、UI/CLI 声明、能力与权限匹配）与入口 WASM 是否可被解析；同 ID 覆盖安装默认拒绝，需显式确认。
- 跨插件 CLI 命令名冲突在安装时直接拒绝，错误信息列出冲突插件。

安装流程：

1. 解压到 `<data_dir>/plugins/` 下的隐藏临时目录 `.tmp-<pid>-<时间戳>-<序号>`。
2. 全部校验通过后，将临时目录重命名为 `<data_dir>/plugins/<id>/`。
3. 目标已存在时默认拒绝；只有界面/调用方明确确认（`allow_overwrite = true`）才覆盖：先将旧目录重命名为隐藏备份目录，成功后删除备份；重命名失败时回滚恢复旧目录。
4. 任何失败路径都删除临时目录与备份，不破坏已有安装。
5. 扫描 `<data_dir>/plugins/*` 时跳过 `.` 开头的内部目录；缺失或损坏的 `plugin.json`、缺失入口、目录名与清单 `id` 不一致、重复 ID、非目录/符号链接等均作为“无效”条目返回可读中文错误，不静默忽略。
6. 安装前界面先读取清单打开**安装向导**，展示声明的网络主机与文件读写权限，由用户逐项选择“允许 / 每次询问 / 拒绝”及文件读写授权目录；确认安装后写入权限授权（`<data_dir>/plugin-permissions/<id>.json`）并记录审计。

已安装目录结构：

```text
<data_dir>/plugins/<plugin_id>/
├─ plugin.json      # 规范化后的清单
├─ plugin.wasm      # 清单 entry 指定的入口
└─ (可选 icon.png / README.md / LICENSE / 清单 icon 指定的文件)
```

启用/停用状态持久化在 `settings.json` 的 `disabled_plugins` 数组（保存被停用的插件 ID，默认空数组）。卸载插件会删除其目录、配置/密钥、权限授权并清理停用记录，同时记录审计。

## 2. 清单 `plugin.json`

示例：

```json
{
  "schema": "tuneunseal.plugin.v2",
  "id": "example.tools",
  "name": "示例工具",
  "version": "1.0.0",
  "api_version": 2,
  "min_app_version": "0.6.0",
  "description": "示例插件：演示声明式界面、配置表单与 CLI。",
  "author": "TuneUnseal",
  "homepage": "https://example.com/plugin",
  "license": "MIT",
  "icon": "icon.png",
  "capabilities": ["ui", "cli"],
  "entry": "plugin.wasm",
  "permissions": {
    "network_hosts": ["api.example.com", "*.cdn.example.com"],
    "file_read": true,
    "file_write": true
  },
  "ui": {
    "placement": "tools.page",
    "title": "示例工具",
    "page": {
      "actions": [
        {
          "id": "greet",
          "label": "生成问候",
          "method": "greet",
          "description": "根据配置生成一条问候语",
          "confirm": "确定生成问候语吗？"
        }
      ]
    },
    "config": {
      "title": "示例设置",
      "properties": {
        "greeting": { "type": "string", "title": "问候语", "default": "你好" },
        "repeat": { "type": "number", "title": "重复次数", "default": 1, "minimum": 1, "maximum": 5 },
        "loud": { "type": "boolean", "title": "大写输出", "default": false },
        "style": { "type": "enum", "title": "样式", "enum": ["plain", "bracket"], "default": "plain" },
        "output_dir": { "type": "path", "title": "输出目录", "path_type": "directory" },
        "api_token": { "type": "secret", "title": "接口令牌", "description": "仅保存在加密密钥库中" }
      },
      "required": ["greeting"]
    }
  },
  "cli": {
    "commands": [
      { "name": "example", "description": "运行示例插件命令", "method": "cli.example" }
    ]
  }
}
```

| 字段 | 类型 | 约束 |
| --- | --- | --- |
| `schema` | string | 必须为 `tuneunseal.plugin.v2` |
| `id` | string | 2–40 个 ASCII 字符；以小写字母或数字开头，后续仅允许小写字母、数字、`.`、`_`、`-`；禁止连续 `..` |
| `name` | string | 去除首尾空白后 1–100 个字符 |
| `version` | string | semver（如 `1.0.0`、`1.2.3-beta.1+build`），1–64 个字符，不允许前导零 |
| `api_version` | integer | 必须为 `2`；其他值安装/扫描时拒绝 |
| `min_app_version` | string | semver，且必须 ≤ 当前应用版本（当前为 `0.7.1`） |
| `description` | string | 可选，默认 `""`，≤ 2000 个字符 |
| `author` | string | 可选，默认 `""`，≤ 200 个字符 |
| `homepage` | string | 可选，仅允许 `http://` / `https://`，≤ 500 个字符 |
| `license` | string | 可选，≤ 64 个字符 |
| `icon` | string | 可选，纯文件名（不含路径/穿越），≤ 64 个字符；声明后包内必须存在该文件 |
| `capabilities` | string[] | 可选，默认 `[]`；支持 `"online-search"`、`"ui"`、`"cli"`，重复项去重，≤ 16 项；声明 `ui`/`cli` 时必须同时提供对应区块 |
| `entry` | string | 可选，默认 `plugin.wasm`；纯文件名且扩展名为 `.wasm` |
| `permissions.network_hosts` | string[] | 可选，默认 `[]`，≤ 64 项；每项为主机名或 `*.example.com` 通配，保存时小写化并去重 |
| `permissions.file_read` | boolean | 可选，默认 `false`；声明后插件才可通过宿主 API 请求读取/列目录 |
| `permissions.file_write` | boolean | 可选，默认 `false`；声明后插件才可通过宿主 API 请求写入文件 |
| `ui` | object | 可选，需 `capabilities` 含 `"ui"`；见 2.1 |
| `cli` | object | 可选，需 `capabilities` 含 `"cli"`；见 2.2 |

版本兼容策略：

- 清单 `schema` 必须完全匹配 `tuneunseal.plugin.v2`。
- `api_version` 为宿主/插件 ABI 版本：当前宿主只接受 `2`。
- `min_app_version` 与宿主 `APP_VERSION` 按 semver 比较（含预发布标识比较，忽略 build 元数据）；高于当前应用版本时安装/扫描报出可读中文错误。
- 主机匹配规则：精确主机（如 `api.example.com`、`127.0.0.1`）只匹配自身；`*.example.com` 只匹配其子域名（`a.example.com`、`a.b.example.com`），**不匹配**裸域 `example.com`，也不匹配 `evil-example.com`、`example.com.evil.com`。模式中不允许 scheme、端口、路径或中间通配符。主机与模式比较前统一小写并去除 IPv6 方括号与尾部点。

### 2.1 `ui` 声明式界面

插件不提供 HTML/JS/WebView；宿主按以下声明在固定槽位渲染界面、配置表单和操作按钮，并校验所有字段：

| 字段 | 类型 | 约束 |
| --- | --- | --- |
| `placement` | string | 必填，固定槽位之一：`sidebar`、`toolbar`、`settings.section`、`tools.page` |
| `title` | string | 可选，≤ 100 字符；缺省显示插件 `name` |
| `page.actions` | array | 可选，≤ 16 项；每项 `{id, label, method?, description?, confirm?}` |
| `page.actions[].id` | string | 2–32 位，小写字母/数字开头，仅小写字母、数字、`.`、`_`、`-`，页内唯一 |
| `page.actions[].label` | string | 1–40 字符 |
| `page.actions[].method` | string | 可选，≤ 64 位字母/数字/`.`/`_`/`-`，缺省等于 `id` |
| `page.actions[].description` | string | 可选，≤ 200 字符 |
| `page.actions[].confirm` | string | 可选，≤ 200 字符；点击前宿主显示二次确认 |
| `config` | object | 可选，宿主渲染的配置表单（JSON Schema 子集），见 2.1.1 |

固定槽位语义：

- `sidebar`：侧边栏主导航增加入口，点击打开该插件的宿主渲染页面。
- `toolbar`：顶部工具栏增加按钮，点击打开插件页面。
- `settings.section`：在“设置”页中渲染独立分区（含配置表单与操作按钮）。
- `tools.page`：在侧边栏“工具”分组中增加入口，点击打开插件页面。

页面操作按钮点击后宿主调用插件方法：方法名取 `method`（缺省 `id`），参数为
`{"action": "<id>", "config": <当前生效的非 secret 配置>}`。返回信封的 `data` 作为结果显示在宿主界面（串或对象由宿主格式化展示）。

#### 2.1.1 `ui.config`（JSON Schema 子集）

`config` 是 `{title?, properties: {key: field}, required?: string[]}`。属性名需以字母或 `_` 开头，仅含字母、数字、`_`、`.`、`-`，≤ 48 字符，最多 64 项。支持的字段 `type`：

| type | 说明 | 特有字段 |
| --- | --- | --- |
| `string` | 单行文本，≤ 8192 字节 | `default`、`placeholder` |
| `number` | 数字（有限 f64） | `default`、`minimum`、`maximum` |
| `boolean` | 开关 | `default` |
| `enum` | 从固定选项中选择（字符串/数字/布尔） | `enum`（非空、无重复、≤ 64 项）、`default` 必须在选项内 |
| `path` | 绝对路径文本（可配合系统文件/目录选择器） | `path_type`: `file` / `directory` / `any`、`placeholder`；值须为绝对路径、不含 `..`/控制字符/空字符、≤ 1024 字符 |
| `secret` | 敏感字段，由宿主加密存储，宿主配置表单不回显 | 不允许 `default` 或 `enum`；值 ≤ 8192 字节 |

通用字段：`title`（≤ 60 字符，缺省为属性名）、`description`（≤ 200 字符）。`required` 只能引用已声明属性且不能重复；secret 字段不要求出现在非 secret 配置文件中。

存储与读取：

- 非 secret 配置保存在 `<data_dir>/plugin-config/<plugin_id>.json`（原子写入；损坏时备份为 `<name>.corrupt` 并回退默认值）。
- secret 值保存在 `<data_dir>/plugin-config/<plugin_id>.secrets.json`，使用 AES-256-GCM 加密，256 位主密钥保存在同目录 `.vault.key`（限制为仅当前用户可读）；secret 明文不会出现在任何 JSON 文件或日志/审计中。
- 宿主通过 `config_get` 向插件返回生效配置（schema 默认值叠加通过校验的已保存值，**不含 secret 值**）与已配置的 secret 键名列表；插件通过 `secret_get` 按声明键读取对应 secret 明文。

### 2.2 `cli` 声明

| 字段 | 类型 | 约束 |
| --- | --- | --- |
| `commands` | array | 必填，1–16 项 |
| `commands[].name` | string | 小写字母/数字开头，仅小写字母、数字、`_`、`-`，1–32 字符；同一清单内唯一；不能是内置保留名（`help`、`version`、`gui`、`plugin`、`plugins`、`update`、`install`、`uninstall`、`enable`、`disable`、`list`、`config`、`status`、`-h`、`--help`、`-v`、`--version`） |
| `commands[].description` | string | 1–120 字符 |
| `commands[].method` | string | 可选，≤ 64 位字母/数字/`.`/`_`/`-`，缺省为 `cli.<name>` |
| `commands[].hidden` | boolean | 可选，默认 `false`；隐藏命令不出现在公开 `--help` 输出中，但仍可在插件启用且授权后调用 |

- 宿主动态注册已安装且启用的插件的 CLI 命令；与内置命令冲突或跨插件重名时拒绝安装或解析报错。
- 调用参数（去掉命令名后的全部参数）通过 `tuneunseal_call(method, params)` 传给插件：

```json
{"args": ["子命令参数"], "stdin": "标准输入（上限 1 MiB）", "non_interactive": true}
```

- 插件返回 `data` 可以是字符串（作为标准输出，退出码 0）或对象 `{stdout?, stderr?, exit_code?}`（`exit_code` 为 0–255 整数；`stdout` ≤ 4 MiB，`stderr` ≤ 1 MiB）。
- CLI 为非交互执行：不弹出权限询问。插件缺少授权或被停用时，错误信息指向“设置 → 插件管理”，提示用户启用插件并调整授权。

## 3. WASM 运行时与 ABI

### 3.1 运行环境

- 运行时：wasmtime，支持 `wasm32-wasip1` 模块。
- WASI：提供 wasmtime-wasi p1 接口，但**不提供任何预打开目录、环境变量、命令行参数或网络套接字**；stdin 关闭，stdout/stderr 丢弃。插件不能直接读写文件系统或访问网络，所有网络与文件访问必须通过宿主函数。
- 隔离：宿主只复用编译后的 `Module`/`Engine`，每次 `tuneunseal_call` 都创建全新的 `Store` 与 `Instance`。trap、越界访问、panic/异常、内存超限或超时只影响本次调用，不会污染后续调用或导致宿主崩溃。
- 每次调用默认限制：

| 限制 | 默认值 |
| --- | --- |
| 调用总超时（epoch 中断） | 30 秒；超时返回“插件调用超时（N 毫秒）” |
| 线性内存上限 | 64 MB（`trap_on_grow_failure`，超限触发 trap 并转为可读错误） |
| 方法名 + 参数 JSON 大小 | 4 MB |
| 返回结果 JSON 大小 | 8 MB |
| 日志条数 / 总字节 / 单条字节 | 200 条 / 32 KB / 4096 字节 |
| 宿主 `http_request` 请求 JSON | 256 KB + 请求体上限 |
| 宿主 `config_get` 数据 | 16 KB |
| 宿主 `secret_get` 请求/值 | 8 KB |
| 宿主 `file_request` 请求 JSON | 24 MB（含 Base64 内容） |

### 3.2 导出与导入

Guest 必须导出：

| 导出名 | 签名 | 说明 |
| --- | --- | --- |
| `memory` | WebAssembly memory | 线性内存，用于传递字符串与结果缓冲 |
| `alloc` | `(size: i32) -> i32` | 分配 `size` 字节，返回非零指针；失败返回 0 |
| `free` | `(ptr: i32, len: i32)` | 释放 `alloc` 分配的缓冲区（尽力调用） |
| `tuneunseal_call` | `(method_ptr: i32, method_len: i32, params_ptr: i32, params_len: i32) -> i32` | 调用入口，返回结果缓冲区指针 |

Guest 可导入（模块名 `tuneunseal`）：

| 导入名 | 签名 | 说明 |
| --- | --- | --- |
| `http_request` | `(req_ptr: i32, req_len: i32) -> i32` | 发起受限 HTTP 请求，返回响应信封缓冲区指针 |
| `log` | `(level: i32, ptr: i32, len: i32)` | 写一条日志；等级 0=debug、1=info、2=warn、3=error，其他值记录为 `log` |
| `config_get` | `(_ptr: i32, _len: i32) -> i32` | 读取生效非 secret 配置与已配置 secret 键名，返回信封缓冲区指针 |
| `secret_get` | `(req_ptr: i32, req_len: i32) -> i32` | 读取一个已声明的 secret，返回信封缓冲区指针 |
| `file_request` | `(req_ptr: i32, req_len: i32) -> i32` | 读/写/列目录请求，返回信封缓冲区指针 |

所有字符串均为 UTF-8。

### 3.3 结果缓冲区格式

`tuneunseal_call` 的返回值与各宿主函数返回值都指向一个**长度前缀缓冲区**：

```text
偏移 0..4   u32 little-endian 长度 L
偏移 4..    L 字节 UTF-8 JSON
```

- 宿主通过 guest `alloc` 分配输入缓冲区并写入方法名/请求，调用后通过 guest `free` 释放输入缓冲区。
- 宿主读取 guest 返回的缓冲区（校验指针非零、长度 ≤ 上限、范围不越界、UTF-8 合法），随后通过 guest `free(ret_ptr, 4 + L)` 释放。
- 宿主函数内部通过 guest `alloc` 分配响应缓冲区并写入长度前缀信封，返回其指针；guest 应使用自己的 `free` 释放。
- 指针为空/负数、越界、长度超限、缺少必需导出、签名不符、结果不是合法 UTF-8 或 JSON 时，调用返回可读中文错误。

### 3.4 调用协议与信封

宿主调用 `tuneunseal_call(method, params_json)`：

- `method`：非空字符串，长度 ≤ 128 字节；`online-search` 使用 `search` 与 `resolve`，UI 操作为声明的 `method`/`id`，CLI 为 `cli.<name>` 或声明的 `method`。
- `params_json`：合法 JSON 文本，表示方法参数（通常为对象；`null` 表示无参数）。
- 返回值为 JSON 信封：

成功：

```json
{"ok": true, "data": { "...": "方法返回值" }}
```

失败：

```json
{"ok": false, "error": {"code": "not_found", "message": "未找到结果"}}
```

约束：`ok` 必须为布尔值；成功信封必须含 `data`；错误信封必须含 `error.code`（非空，≤ 64 字节）与 `error.message`（非空，≤ 500 个字符）。

一次在线搜索调用示例：

```json
// 宿主 -> 插件 tuneunseal_call(method = "search")
{"query": "示例歌曲", "limit": 20}

// 插件访问网络：导入 tuneunseal::http_request
{"method": "GET", "url": "https://api.example.com/search?q=%E7%A4%BA%E4%BE%8B%E6%AD%8C%E6%9B%B2", "headers": {"Accept": "application/json"}}

// 宿主 -> 插件 http_request 返回（信封）
{"ok": true, "data": {"status": 200, "headers": {"content-type": "application/json"}, "body": "{\"tracks\":[]}", "final_url": "https://api.example.com/search?q=..."}}

// 插件 -> 宿主 tuneunseal_call 返回（信封）
{"ok": true, "data": {"tracks": [{"id": "track-123", "title": "示例歌曲", "artist": "示例歌手", "album": "示例专辑", "duration_ms": 269000, "format": "mp3", "size_bytes": 4194304, "stream_url": "https://cdn.example.com/123.mp3", "playable": true, "plugin_data": {"rid": 123}}]}}
```

## 4. 宿主函数

### 4.1 `tuneunseal.http_request(req_ptr, req_len) -> i32`

请求 JSON：

```json
{
  "method": "GET",
  "url": "https://api.example.com/search",
  "headers": {"Accept": "application/json"},
  "body": null
}
```

- `url` 必填；仅允许 `http://` / `https://` 绝对地址，其他协议返回 `unsupported_scheme`，格式无效返回 `invalid_request`。
- `method` 可选，默认 `GET`；仅支持 `GET`、`POST`、`HEAD`（大小写不敏感）。
- `headers` 可选，对象，最多 32 项；请求头名 1–64 字节（合法 HTTP token），值 ≤ 4096 字节且不能包含 `\r`、`\n`、`\0`；禁止设置 `host`、`content-length`、`connection`、`transfer-encoding`、`upgrade`、`proxy-connection`、`keep-alive`、`te`、`trailer`。
- `body` 可选，仅 `POST` 允许；`GET`/`HEAD` 带请求体返回 `invalid_request`；默认请求体上限 1 MB。
- **主机授权**：目标主机必须匹配清单 `permissions.network_hosts` 中某一模式，且该模式在持久化授权中不是 `deny`（`ask` 需要交互确认；CLI 等非交互场景返回 `permission_required` 并提示前往「设置 → 插件管理」）。多个匹配模式同时存在时取最严格的结果；未匹配返回 `host_not_allowed`。
- **私有/回环网络阻断**：默认策略拒绝解析到回环、私有、链路本地、未指定、多播、广播或 CGNAT 地址的主机（含 `localhost` 与常见本地域名），返回 `blocked_address`；该策略在请求与每次重定向前都会执行。
- 默认限制（运行时可收紧，不可放宽）：连接超时 5 秒、单次请求总超时 15 秒、响应体 ≤ 4 MB、重定向 ≤ 5 次、请求体 ≤ 1 MB。重定向由宿主逐跳处理：每一跳都重新校验协议、主机白名单与主机授权；301/302 将 POST 转为 GET 并去掉请求体与 `Content-Type`，303 非 HEAD 转 GET，307/308 保持方法与请求体；超过次数返回 `too_many_redirects`。响应声明的 `Content-Length` 超过上限或流式读取超过上限返回 `response_too_large`。
- 响应信封（写入 guest 分配的缓冲区并返回指针）：

```json
{
  "ok": true,
  "data": {
    "status": 200,
    "headers": {"content-type": "application/json", "x-server": "mock"},
    "body": "响应正文（按 UTF-8 有损解码；HEAD 请求为空字符串）",
    "final_url": "https://api.example.com/search"
  }
}
```

- 失败信封：`{"ok": false, "error": {"code": "...", "message": "中文可读错误"}}`。可能错误码：

| code | 含义 |
| --- | --- |
| `invalid_request` | 请求 JSON/字段/方法/请求头/请求体无效或超限 |
| `unsupported_scheme` | URL 协议不是 http/https |
| `host_not_allowed` | 目标主机（或重定向目标）不在 `network_hosts` 白名单 |
| `blocked_address` | 目标解析到回环/私有/保留网络地址 |
| `permission_required` | 授权模式为“每次询问”且当前无交互确认（提示到插件管理调整） |
| `permission_denied` | 授权模式为“拒绝”或用户拒绝 |
| `timeout` | 连接或请求超时 |
| `response_too_large` | 响应体超过大小上限 |
| `too_many_redirects` | 重定向次数超过上限 |
| `invalid_response` | 重定向 `Location` 或其他响应信息无效 |
| `http_error` | 网络/传输/客户端创建失败等 |

### 4.2 `tuneunseal.log(level, ptr, len)`

- `level`：0=debug、1=info、2=warn、3=error，其他值记为 `log`。
- `ptr`/`len` 指向 UTF-8 文本（非法 UTF-8 按有损解码），单条 ≤ 4096 字节；越界或超长会使本次调用出错。
- 每次调用的日志被收集到宿主响应 `logs`（格式 `[level] text`），用于界面/调试；超过 200 条或总计 32 KB 时停止收集并追加一条 `(日志过多，已截断)`。

### 4.3 `tuneunseal.config_get(_ptr, _len) -> i32`

忽略传入指针与长度，返回信封：

```json
{
  "ok": true,
  "data": {
    "config": {"greeting": "你好", "repeat": 2},
    "secret_keys": ["api_token"]
  }
}
```

- `config` 是 schema 默认值叠加通过校验的已保存非 secret 值；未知键、失效值被忽略；永不包含 secret 值。
- `secret_keys` 是当前已配置的 secret 字段名列表（只返回键名，不返回值）。
- 每次调用记录审计事件 `config_get`。

### 4.4 `tuneunseal.secret_get(req_ptr, req_len) -> i32`

请求 JSON：`{"key": "api_token"}`。

- `key` 必须是清单 `ui.config.properties` 中声明为 `secret` 类型的属性；否则返回 `permission_denied` 并记录 `deny` 审计。
- 成功响应：

```json
{"ok": true, "data": {"value": "明文密钥或 null"}}
```

未配置时 `value` 为 `null`。源文件损坏或认证失败时宿主将密钥文件备份为 `.corrupt` 并按未配置处理。审计记录键名与是否命中，不记录明文。

### 4.5 `tuneunseal.file_request(req_ptr, req_len) -> i32`

请求 JSON：

```json
{"op": "read", "path": "C:\\Users\\me\\Music\\a.mp3"}
{"op": "write", "path": "C:\\Users\\me\\Out\\b.mp3", "content_base64": "..."}
{"op": "list", "path": "C:\\Users\\me\\Music"}
```

- `op`：`read`（需 `permissions.file_read`）、`list`（需 `permissions.file_read`）、`write`（需 `permissions.file_write`）；其他值返回 `invalid_request`。
- `path`：必须是绝对路径，≤ 1024 字符，不含控制字符/空字符与 `..` 分量。
- 权限判定（每次调用从磁盘重新加载持久化授权，管理页修改立即生效）：
  - `deny`：返回 `permission_denied` 并审计。
  - `ask`：交互场景弹出“插件 X 请求读取/写入文件 Y”确认；非交互场景返回 `permission_required`，提示前往「设置 → 插件管理」。
  - `allow`：仅当解析后的真实路径位于已授权目录（canonical 根）之内才允许；授权目录必须已存在且为绝对路径，最多 32 个。写入时检查最近存在的祖先目录并阻止符号链接叶节点；不在范围内返回 `path_not_allowed`。`allow` 模式下写入可在授权目录内创建缺失的父目录，并再次校验父目录仍在范围内。
- 实时限制：单次读/写原始字节 ≤ 16 MiB；`list` 最多返回 500 项并按名称排序。
- 成功响应：
  - `read`：`{"ok": true, "data": {"content_base64": "...", "size": 123}}`
  - `write`：`{"ok": true, "data": {"size": 123}}`（宿主先写临时文件再原子重命名覆盖）
  - `list`：`{"ok": true, "data": {"entries": [{"name": "a.mp3", "kind": "file", "size": 123}]}}`（`kind` 为 `file`/`dir`/`symlink`/`unknown`）
- 每次请求（含拒绝、路径越界、未声明权限）均写入审计日志，记录操作、目标路径与决策 `allow` / `deny` / `ask_allowed`。

## 5. 权限模型、即时生效与审计

### 5.1 授权存储

授权保存在 `<data_dir>/plugin-permissions/<plugin_id>.json`：

```json
{
  "network": {"api.example.com": "allow", "*.cdn.example.com": "ask"},
  "file_read": {"mode": "allow", "directories": ["C:\\Users\\me\\Music"]},
  "file_write": {"mode": "ask", "directories": []}
}
```

- 模式：`allow`（允许；文件权限必须至少有一个授权目录）、`ask`（每次询问）、`deny`（拒绝）。
- 默认值：清单声明的网络主机默认 `allow`；声明了 `file_read`/`file_write` 时默认 `ask` 且无目录；未声明的文件权限固定 `deny`。
- 保存时校验并规范化：未知网络主机拒绝授权；未声明文件权限不能设为 `allow`；`allow` 且目录为空或目录不存在/不是目录/相对路径/含 `..` 时拒绝保存；目录去重并 canonical 化。
- 每次插件调用（HTTP/文件请求）都从磁盘重新读取授权，管理页修改或“撤销全部权限”对运行中的插件请求立即生效，无需重装或重启。
- 清单覆盖安装后，未声明的旧授权被丢弃；损坏的授权文件备份为 `.corrupt` 并回退默认值。

### 5.2 管理页面

- 安装向导与插件卡片展示清单声明的网络主机、文件读写声明，支持逐项切换 `允许 / 每次询问 / 拒绝`。
- 文件权限为 `允许` 时显示已授权目录列表，可“添加目录…”（系统目录选择器）与移除目录；可一键“撤销全部权限”（网络全部 `deny`、文件全部 `deny` 并清空目录）。
- 配置表单按 `ui.config` 渲染：`string`/`number`/`path` 文本输入，`path` 附带浏览按钮，`boolean` 开关，`enum` 选项，`secret` 只写不读（显示“已设置/未设置”，保存写入加密密钥库）。
- 管理页底部可查看最近审计记录（时间、插件、事件、目标、决策、详情）。

### 5.3 审计日志

- 位置：`<data_dir>/plugin-audit.log`，每行一个 JSON 对象：`{ts_ms, plugin_id, event, target, decision, detail?}`。
- 事件包括 `http`、`file_read`、`file_write`、`file_list`、`config_get`、`secret_get`、`grants`、`install`、`uninstall`；决策包括 `allow`、`deny`、`ask_allowed`、`ok` 等。
- 日志超过 2 MiB 时轮转（保留一个备份）；读取最近记录时跳过损坏行；不记录 secret 明文、完整请求体或文件内容。

## 6. `online-search` 能力 v1 契约

插件必须在清单 `capabilities` 中声明 `"online-search"`。宿主通过 `tuneunseal_call` 调用以下方法。

### 6.1 `search`

参数（宿主校验 `parse_search_params` / `build_search_params`）：

```json
{"query": "示例歌曲", "limit": 20}
```

- `query`：必填字符串，去除首尾空白后 1–200 个字符。
- `limit`：可选整数，1–50；缺省/`null` 为 20；宿主传入值会被限制在 1–50。

`data` 返回：

```json
{
  "tracks": [
    {
      "id": "track-123",
      "title": "示例歌曲",
      "artist": "示例歌手",
      "album": "示例专辑",
      "duration_ms": 269000,
      "format": "mp3",
      "size_bytes": 4194304,
      "cover_url": "https://img.example.com/cover.jpg",
      "stream_url": "https://cdn.example.com/123.mp3",
      "playable": true,
      "hidden_reason": null,
      "plugin_data": {"rid": 123, "quality": "standard"}
    }
  ]
}
```

Track 字段与宿主校验：

| 字段 | 类型 | 约束 / 默认 |
| --- | --- | --- |
| `id` | string | 必填，非空白，≤ 128 个字符，不含控制字符 |
| `title` | string | 必填，非空白，≤ 256 个字符，不含控制字符（`\n`/`\t` 除外） |
| `artist` | string | 可选，默认 `""`，≤ 256 个字符 |
| `album` | string | 可选，默认 `""`，≤ 256 个字符 |
| `duration_ms` | u64 | 可选，默认 0 |
| `format` | string | 必填，1–16 个字符，仅 ASCII 字母、数字、`-`、`_`（如 `mp3`、`flac`、`m4a`） |
| `size_bytes` | u64 | 可选，默认 0 |
| `cover_url` | string \| null | 可选；仅允许 http/https，1–2048 字符，不能含空白/控制字符 |
| `stream_url` | string \| null | 可选；同上 |
| `playable` | bool | 可选，默认 `true`；不可播放条目应为 `false` 并给出 `hidden_reason` |
| `hidden_reason` | string \| null | 可选，非空白，≤ 64 个字符；约定值 `no_link`（未找到直链）、`trial_clip`（仅试听片段） |
| `plugin_data` | JSON 任意值 | 可选不透明数据；序列化后 ≤ 64 KB；`resolve` 时原样回传 |
| `source_id` | string | 由宿主按插件 `id` 填充并覆盖插件给出的任何值，插件无需填写 |

宿主校验：

- `data` 必须是对象且包含 `tracks` 数组。
- `tracks` 数量 ≤ `min(limit, 50)`（`limit` 缺省/0 时按 20）；超限返回可读错误。
- 逐条按上表校验；任一条目违规，整个响应返回可读中文错误（指明第几条曲目及原因）。
- 所有 URL 仅允许 http/https；`file://`、`javascript:`、`ftp:`、相对地址、空串、含空白/控制字符或超长均拒绝。

### 6.2 `resolve`

参数：

```json
{
  "track": {
    "id": "track-123",
    "title": "示例歌曲",
    "artist": "示例歌手",
    "format": "mp3",
    "stream_url": "https://cdn.example.com/123.mp3",
    "plugin_data": {"rid": 123, "quality": "standard"}
  }
}
```

- `track` 必填对象，字段与上表 Track 相同并同样校验（包含可选 `plugin_data`，宿主原样回传 `search` 时的值；`source_id` 会被宿主覆盖为插件 id）。
- `data` 返回（所有字段可缺省或为 `null`）：

```json
{
  "stream_url": "https://cdn.example.com/123.flac",
  "format": "flac",
  "size_bytes": 20480000,
  "cover_url": null
}
```

- `stream_url`/`cover_url`：可选字符串或 `null`；若非 `null`，必须为 1–2048 字符的 http/https 绝对地址且不含空白/控制字符。
- `format`：可选字符串或 `null`；非 `null` 时 1–16 个字符，仅 ASCII 字母、数字、`-`、`_`。
- `size_bytes`：可选非负整数或 `null`。
- 响应必须是对象；类型不符或字段违规返回可读中文错误。

### 6.3 宿主接入（在线搜索）

- 音源列表 = `<data_dir>/plugins/` 中清单有效、未被 `settings.json` 的 `disabled_plugins` 停用且声明 `capabilities: ["online-search"]` 的插件；显示名为清单 `name`，`source_id` 为清单 `id`；按 `id`/`name` 确定性排序。
- 在线搜索是插件驱动能力：宿主通过 `search` 聚合结果并可按需调用 `resolve` 补全直链/格式/大小；用户点击播放时宿主校验直链并缓存到 `<cache>/remote/<source_id>/<hash>.<ext>`（单曲上限 100 MiB、过短音频拒绝并清理临时文件）后交给播放引擎，下载时写入用户配置/默认下载目录（`.part` 临时文件校验完整后原子发布，不覆盖已有文件，并尽力嵌入封面，失败仅提示）。
- 搜索阶段对每个选中插件调用 `search`（`build_search_params` 构造参数、`parse_search_response` 校验），返回曲目转换为宿主 `OnlineTrack`；`plugin_data` 原样保留。插件明确返回 `playable=false` 或 `hidden_reason` 的行保持隐藏且不再探测；缺少格式/大小/直链的行由宿主并行调用 `resolve`（`build_resolve_params` / `parse_resolve_response`）补全，受共享总时间预算（默认配置见 `OnlineTimeouts`）约束。
- 插件调用每次独立实例，单插件失败、超时或返回非法数据只影响该音源并显示可读中文错误；停用或卸载插件后该音源从在线搜索页与设置中失效。
- 未安装任何可用 `online-search` 插件时，在线搜索页显示空状态并引导前往“插件管理”，不发起任何请求。

### 6.4 `online-search` 错误码

- 插件在错误信封中返回 `{"ok": false, "error": {"code": "...", "message": "..."}}`；`code` 非空且 ≤ 64 字节，`message` 非空且 ≤ 500 个字符。
- 建议错误码：`invalid_request`（参数无效）、`not_found`（未找到）、`upstream_error`（上游接口失败）、`parse_error`（上游响应无法解析）、`unsupported`（不支持的操作）。
- 宿主自身在调用插件时可能返回的可读错误（非插件信封）包括：缺少能力声明、WASM 导出缺失/签名无效、执行 trap、超时、内存/请求/结果超限、信封格式无效、返回曲目数量/字段/URL 校验失败等。
- 宿主 `http_request` 信封中的错误码见 4.1 表格。

## 7. 示例与参考实现

- 最小无害示例插件源码见 [`docs/examples/plugins/hello-plugin/`](examples/plugins/hello-plugin/)：声明 `ui`（`tools.page` + 配置表单）与 `cli`（`hello` 命令），不访问网络、不读写文件、不包含任何敏感能力；仅演示清单格式、WASM ABI 与 CLI 输出信封。
- 构建示例：使用 `wasm32-wasip1` 目标编译后按第 1 节打包为仅含 `plugin.json` 与 `plugin.wasm` 的 `.tupkg`（不要把插件包提交到本仓库）。

```text
docs/examples/plugins/hello-plugin/
├─ Cargo.toml
├─ plugin.json
├─ src/lib.rs
├─ src/alloc.rs
└─ README.md
```

## 8. 插件管理页面与持久化

- 左侧栏底部提供“插件管理”入口（`plugin` 图标）；页面展示每个插件的名称、ID、版本、作者、描述、能力、允许访问的网络主机、文件权限与“已启用/已停用/无效”状态。
- `无效` 状态显示可读中文错误（如清单损坏、缺少入口、目录名不一致、重复 ID），仍可卸载。
- 每个有效插件提供启用/停用开关（写入 `settings.json` 的 `disabled_plugins` 并立即持久化）与“卸载”按钮（页面内二次确认“确认卸载？”后才删除目录、配置/密钥、权限授权并清理停用记录）。
- “安装插件包…”按钮在后台线程用系统文件对话框选择 `.tupkg`，先读取清单进入安装向导确认权限与目录授权，再在后台线程安装；成功后刷新列表，失败显示可读中文错误并保留已有插件；同 ID 已安装时默认拒绝，界面弹出覆盖确认后才以 `allow_overwrite = true` 原子替换。
- 重启后插件启用/停用状态、权限授权与配置从各自 JSON 文件恢复，已安装插件由 `<data_dir>/plugins/` 扫描得到。
