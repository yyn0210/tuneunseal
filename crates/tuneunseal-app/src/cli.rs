//! Command-line parsing for the TuneUnseal desktop application.

use std::io::{IsTerminal, Read, Write};
use std::time::Duration;
use tuneunseal_core::plugins::cli::{plugin_management_hint, MAX_CLI_STDIN_BYTES};
use tuneunseal_core::plugins::{
    invoke_plugin_cli, resolve_cli_command, visible_cli_commands, PluginManager,
    PluginPermissionStore, PluginRuntime, ResolvedCliCommand,
};
use tuneunseal_core::store::Store;

pub const HELP_TEXT: &str = "TuneUnseal 0.7.1 — 跨平台桌面音乐播放器

用法:
  tuneunseal                              启动桌面应用
  tuneunseal --help | -h                  显示本帮助
  tuneunseal --version | -V               显示版本号

退出码:
  0  成功；2  参数错误

环境变量:
  TUNEUNSEAL_DATA_DIR                     覆盖数据目录（缓存位于其下 cache/）
  TUNEUNSEAL_UPDATE_URL                   覆盖自动更新清单地址
";

/// Per-call timeout used for plugin CLI commands.
const PLUGIN_CLI_TIMEOUT_SECS: u64 = 30;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CliAction {
    Gui,
    Help,
    Version,
}

/// Parse command-line arguments (excluding argv[0]).
pub fn parse_args(args: &[String]) -> Result<CliAction, String> {
    let Some(first) = args.first().map(String::as_str) else {
        return Ok(CliAction::Gui);
    };
    match first {
        "--help" | "-h" => Ok(CliAction::Help),
        "--version" | "-V" => Ok(CliAction::Version),
        other => Err(format!("未知参数：{other}")),
    }
}

/// Format `--help` output, appending visible plugin CLI commands when present.
/// Hidden commands are omitted even if the caller passes them in.
pub fn format_help_with_plugins(commands: &[ResolvedCliCommand]) -> String {
    let mut out = HELP_TEXT.to_string();
    let visible: Vec<&ResolvedCliCommand> = commands.iter().filter(|c| !c.hidden()).collect();
    if visible.is_empty() {
        return out;
    }
    out.push_str("\n插件命令:\n");
    for command in visible {
        out.push_str(&format!(
            "  tuneunseal {:<24} {}  （插件：{}）\n",
            command.command.name, command.command.description, command.plugin_name
        ));
    }
    out
}

/// Best-effort `--help` text including plugin commands from the user's data
/// directory. Errors loading plugins are ignored.
pub fn help_text() -> String {
    let commands = match Store::app_defaults() {
        Ok(store) => {
            let settings = store.load_settings();
            let manager = PluginManager::new(store.data_dir());
            let installed = manager.scan(&settings);
            visible_cli_commands(&installed)
        }
        Err(_) => Vec::new(),
    };
    format_help_with_plugins(&commands)
}

fn read_stdin_limited() -> Result<String, String> {
    // Interactive terminals have no piped input: never block waiting for EOF.
    if std::io::stdin().is_terminal() {
        return Ok(String::new());
    }
    let mut bytes = Vec::new();
    std::io::stdin()
        .lock()
        .take((MAX_CLI_STDIN_BYTES as u64) + 1)
        .read_to_end(&mut bytes)
        .map_err(|err| format!("读取标准输入失败：{err}"))?;
    if bytes.len() > MAX_CLI_STDIN_BYTES {
        return Err(format!(
            "标准输入超过大小上限（{} 字节）",
            MAX_CLI_STDIN_BYTES
        ));
    }
    String::from_utf8(bytes).map_err(|_| "标准输入不是有效的 UTF-8 文本".to_string())
}

fn run_resolved_command(
    manager: &PluginManager,
    store: &Store,
    resolved: ResolvedCliCommand,
    args_tail: &[String],
) -> i32 {
    if !resolved.enabled {
        eprintln!(
            "错误：{}",
            plugin_management_hint(&resolved.plugin_id, &resolved.command.name)
        );
        return 1;
    }
    let stdin = match read_stdin_limited() {
        Ok(text) => text,
        Err(err) => {
            eprintln!("错误：{err}");
            return 1;
        }
    };
    let (manifest, wasm) = match manager.load_wasm(&resolved.plugin_id) {
        Ok(loaded) => loaded,
        Err(err) => {
            eprintln!("错误：加载插件失败：{err}");
            return 1;
        }
    };
    let grants = PluginPermissionStore::new(store.data_dir()).load(&manifest);
    let runtime = match PluginRuntime::new(manifest, &wasm) {
        Ok(runtime) => runtime
            .with_data_dir(store.data_dir())
            .with_grants(grants),
        Err(err) => {
            eprintln!("错误：初始化插件运行时失败：{err}");
            return 1;
        }
    };
    let timeout = Some(Duration::from_secs(PLUGIN_CLI_TIMEOUT_SECS));
    match invoke_plugin_cli(&runtime, &resolved.command, args_tail, &stdin, timeout) {
        Ok(output) => {
            if !output.stdout.is_empty() {
                let mut stdout = std::io::stdout().lock();
                if let Err(err) = stdout.write_all(output.stdout.as_bytes()) {
                    eprintln!("错误：写入标准输出失败：{err}");
                    return 1;
                }
                let _ = stdout.flush();
            }
            if !output.stderr.is_empty() {
                let mut stderr = std::io::stderr().lock();
                let _ = stderr.write_all(output.stderr.as_bytes());
                let _ = stderr.flush();
            }
            output.exit_code
        }
        Err(err) => {
            eprintln!("错误：{err}");
            1
        }
    }
}

/// Try to dispatch `args[0]` as an installed plugin CLI command. Returns the
/// process exit code when a plugin declares the command; `None` when no plugin
/// matches (the caller then reports an unknown argument).
pub fn try_run_plugin_command(args: &[String]) -> Option<i32> {
    let first = args.first()?;
    if first.starts_with('-') {
        return None;
    }
    let store = match Store::app_defaults() {
        Ok(store) => store,
        Err(err) => {
            eprintln!("错误：无法读取应用数据目录：{err}");
            return Some(1);
        }
    };
    let settings = store.load_settings();
    let manager = PluginManager::new(store.data_dir());
    let installed = manager.scan(&settings);
    match resolve_cli_command(&installed, first) {
        Ok(Some(resolved)) => Some(run_resolved_command(
            &manager,
            &store,
            resolved,
            &args[1..],
        )),
        Ok(None) => None,
        Err(err) => {
            eprintln!("错误：{err}");
            Some(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tuneunseal_core::plugins::{parse_manifest, PluginCliCommand};

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_gui_help_version() {
        assert_eq!(parse_args(&[]), Ok(CliAction::Gui));
        assert_eq!(parse_args(&v(&["--help"])), Ok(CliAction::Help));
        assert_eq!(parse_args(&v(&["-h"])), Ok(CliAction::Help));
        assert_eq!(parse_args(&v(&["--version"])), Ok(CliAction::Version));
        assert_eq!(parse_args(&v(&["-V"])), Ok(CliAction::Version));
    }

    #[test]
    fn rejects_unknown_args() {
        assert!(parse_args(&v(&["--bogus"])).is_err());
        assert!(parse_args(&v(&["decrypt", "a.ncm"])).is_err());
        assert!(parse_args(&v(&["decrypt"])).is_err());
    }

    #[test]
    fn format_help_with_plugins_hides_hidden_and_shows_visible() {
        let manifest = parse_manifest(
            r#"{
                "schema": "tuneunseal.plugin.v2",
                "id": "demo.plugin",
                "name": "示例插件",
                "version": "1.0.0",
                "api_version": 2,
                "min_app_version": "0.6.0"
            }"#,
        )
        .unwrap();
        let visible = ResolvedCliCommand {
            plugin_id: manifest.id.clone(),
            plugin_name: manifest.name.clone(),
            command: PluginCliCommand {
                name: "convert".into(),
                description: "转换文件".into(),
                method: None,
                hidden: false,
            },
            enabled: true,
            manifest: manifest.clone(),
        };
        let hidden = ResolvedCliCommand {
            plugin_id: manifest.id.clone(),
            plugin_name: manifest.name.clone(),
            command: PluginCliCommand {
                name: "vault".into(),
                description: "隐藏命令".into(),
                method: None,
                hidden: true,
            },
            enabled: true,
            manifest,
        };
        let help = format_help_with_plugins(&[visible, hidden]);
        assert!(help.contains("tuneunseal --help | -h"), "{help}");
        assert!(help.contains("convert"), "{help}");
        assert!(help.contains("转换文件"), "{help}");
        assert!(help.contains("示例插件"), "{help}");
        assert!(!help.contains("vault"), "{help}");
        assert!(!help.contains("隐藏命令"), "{help}");
        assert!(!help.contains("decrypt"), "{help}");
        assert!(!help.contains("解密"), "{help}");
        assert_eq!(format_help_with_plugins(&[]), HELP_TEXT);
    }
}
