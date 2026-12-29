# Hello 示例插件（插件宿主 v2）

一个**无害**的示例插件，用来演示 TuneUnseal 插件宿主 v2 的打包、声明式界面、配置表单与插件 CLI。它：

- 不声明任何网络主机、不请求文件读写权限，也不调用 `http_request` / `file_request`；
- 不包含任何解密、下载、音源、平台协议或私有仓库相关内容；
- 只读取宿主 `config_get` 返回的非 secret 配置，并将其格式化为问候语。

## 文件

- `plugin.json`：v2 清单（`tuneunseal.plugin.v2`，`api_version: 2`），声明 `ui`（`tools.page` + `ui.config`）与 `cli`（`hello` 命令）。
- `src/lib.rs`：最小 WASM 模块，导出 `memory`、`alloc`、`tuneunseal_call`，并导入宿主 `tuneunseal::config_get`。
- `src/alloc.rs`：极简 bump 分配器与 C 分配入口，提供宿主 ABI 所需的双参数 `free(ptr, len)` 导出。
- `Cargo.toml`：仅依赖 Rust 标准库，`crate-type = ["cdylib"]`。

## 构建为 `.tupkg`

1. 安装 wasm 目标并编译：

   ```powershell
   rustup target add wasm32-wasip1
   cargo build --release --target wasm32-wasip1
   ```

   链接时可能看到 wasi-libc 单参数 `free` 与 ABI 双参数 `free` 的 `function signature mismatch` linker warning，这是预期提示，不影响导出与运行。

2. 将产物与清单放在 ZIP **根目录**（不要子目录），命名为 `Hello-Example-1.0.0.tupkg`：

   ```powershell
   Copy-Item target\wasm32-wasip1\release\tuneunseal_hello_plugin.wasm plugin.wasm
   Compress-Archive -Path plugin.json,plugin.wasm -DestinationPath Hello-Example-1.0.0.tupkg -Force
   ```

   也可使用任意 ZIP 工具，只要压缩包根目录只包含 `plugin.json` 和 `plugin.wasm`。

3. 在 TuneUnseal 的“插件管理”中点击“安装插件包…”，选择生成的 `.tupkg`。安装向导会展示能力与权限（本示例网络主机为空、无文件权限），确认后即可在“工具”分组或通过 `tuneunseal hello` 调用。

## 行为

- 在“工具 → Hello 示例”页面调整问候语、重复次数、大写/括号样式后点击“生成问候”，宿主会调用插件 `greet` 方法并展示结果。
- 命令行 `tuneunseal hello` 调用 `cli.hello` 方法，输出同一条问候语。
- 未授权/停用插件的 CLI 调用会返回可读错误并提示前往「设置 → 插件管理」。

完整格式与 ABI 契约见 [`docs/plugin-spec.md`](../../../plugin-spec.md)。
