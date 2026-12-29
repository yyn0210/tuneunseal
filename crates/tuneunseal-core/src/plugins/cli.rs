//! Plugin CLI block validation, command resolution and output bridge.
//!
//! Plugins declare `cli.commands` in `plugin.json`; the host registers no
//! plugin commands until the plugin is installed, enabled and authorized.
//! Built-in commands and flags are reserved and can never be shadowed.

use crate::plugins::manifest::{is_plugin_method_name, PluginManifest, CAPABILITY_CLI};
use crate::plugins::runtime::PluginCallResponse;
use crate::CoreError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::time::Duration;

/// Maximum CLI subcommands declared by one plugin.
pub const MAX_CLI_COMMANDS: usize = 16;
/// Maximum arguments forwarded to one plugin CLI call.
pub const MAX_CLI_ARGS: usize = 64;
/// Maximum bytes of one CLI argument.
pub const MAX_CLI_ARG_BYTES: usize = 16 * 1024;
/// Maximum stdin bytes forwarded to one plugin CLI call.
pub const MAX_CLI_STDIN_BYTES: usize = 1024 * 1024;
/// Maximum stdout bytes accepted from a plugin CLI call.
pub const MAX_CLI_STDOUT_BYTES: usize = 4 * 1024 * 1024;
/// Maximum stderr bytes accepted from a plugin CLI call.
pub const MAX_CLI_STDERR_BYTES: usize = 1024 * 1024;

/// Built-in command names and top-level flags that plugins cannot claim.
pub const RESERVED_CLI_COMMANDS: &[&str] = &[
    "help",
    "version",
    "gui",
    "plugin",
    "plugins",
    "update",
    "install",
    "uninstall",
    "enable",
    "disable",
    "list",
    "config",
    "status",
    "-h",
    "--help",
    "-v",
    "--version",
];

/// `cli` block of `plugin.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginCli {
    #[serde(default)]
    pub commands: Vec<PluginCliCommand>,
}

/// One plugin-declared CLI subcommand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginCliCommand {
    pub name: String,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    /// Hidden commands are omitted from public `--help` output but remain
    /// callable when the plugin is enabled and authorized.
    #[serde(default)]
    pub hidden: bool,
}

impl PluginCliCommand {
    pub fn method_name(&self) -> String {
        self.method
            .clone()
            .unwrap_or_else(|| format!("cli.{}", self.name))
    }
}

fn invalid(message: impl Into<String>) -> CoreError {
    CoreError::InvalidInput(message.into())
}

pub fn is_reserved_cli_name(name: &str) -> bool {
    RESERVED_CLI_COMMANDS
        .iter()
        .any(|reserved| reserved.eq_ignore_ascii_case(name))
}

fn valid_command_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 32 {
        return false;
    }
    if !bytes[0].is_ascii_lowercase() && !bytes[0].is_ascii_digit() {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

/// Validate and normalize a `cli` block.
pub fn validate_cli_block(cli: &mut PluginCli) -> Result<(), CoreError> {
    if cli.commands.is_empty() {
        return Err(invalid("插件 cli.commands 不能为空"));
    }
    if cli.commands.len() > MAX_CLI_COMMANDS {
        return Err(invalid(format!(
            "插件 cli.commands 过多（最多 {MAX_CLI_COMMANDS} 项）"
        )));
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for command in &mut cli.commands {
        let name = command.name.trim().to_ascii_lowercase();
        if !valid_command_name(&name) {
            return Err(invalid(format!(
                "插件 cli 命令名无效：{}（需为小写字母/数字开头，仅含小写字母、数字、_、-，长度 1-32）",
                command.name
            )));
        }
        if is_reserved_cli_name(&name) {
            return Err(invalid(format!(
                "插件 cli 命令名 {name} 与应用内置命令/参数冲突，不允许使用"
            )));
        }
        if !seen.insert(name.clone()) {
            return Err(invalid(format!("插件 cli.commands 包含重复命令：{name}")));
        }
        command.name = name;
        let description = command.description.trim().to_string();
        if description.is_empty() || description.chars().count() > 120 {
            return Err(invalid(format!(
                "插件 cli 命令 {} 的 description 长度必须为 1-120 个字符",
                command.name
            )));
        }
        command.description = description;
        if let Some(method) = command.method.take() {
            let method = method.trim().to_string();
            if !is_plugin_method_name(&method) {
                return Err(invalid(format!(
                    "插件 cli 命令 {} 的 method 无效：{method}",
                    command.name
                )));
            }
            command.method = Some(method);
        }
    }
    Ok(())
}

/// One CLI command declared by an installed plugin, with its enabled state.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedCliCommand {
    pub plugin_id: String,
    pub plugin_name: String,
    pub command: PluginCliCommand,
    pub enabled: bool,
    pub manifest: PluginManifest,
}

impl ResolvedCliCommand {
    pub fn hidden(&self) -> bool {
        self.command.hidden
    }
}

/// Resolve a plugin CLI command across installed plugins.
///
/// Returns `Ok(None)` when no installed plugin declares `name`. Disabled
/// plugins still resolve, with `enabled == false`, so the caller can produce
/// an actionable "enable it in plugin management" error.
pub fn resolve_cli_command(
    installed: &[crate::plugins::package::InstalledPlugin],
    name: &str,
) -> Result<Option<ResolvedCliCommand>, CoreError> {
    let name = name.trim().to_ascii_lowercase();
    let mut found: Option<ResolvedCliCommand> = None;
    for entry in installed {
        let Some(manifest) = &entry.manifest else {
            continue;
        };
        if entry.error.is_some() || !manifest.has_capability(CAPABILITY_CLI) {
            continue;
        }
        let Some(cli) = &manifest.cli else {
            continue;
        };
        for command in &cli.commands {
            if command.name != name {
                continue;
            }
            if let Some(existing) = &found {
                if existing.plugin_id != manifest.id {
                    return Err(CoreError::InvalidInput(format!(
                        "CLI 命令名冲突：{name} 同时被插件 {} 与 {} 声明，请在插件管理中停用其中一个",
                        existing.plugin_id, manifest.id
                    )));
                }
            }
            found = Some(ResolvedCliCommand {
                plugin_id: manifest.id.clone(),
                plugin_name: manifest.name.clone(),
                command: command.clone(),
                enabled: entry.enabled,
                manifest: manifest.clone(),
            });
        }
    }
    Ok(found)
}

/// All commands declared by enabled valid plugins, used to render `--help`.
/// Hidden commands are excluded here; the caller can still dispatch them.
pub fn visible_cli_commands(installed: &[crate::plugins::package::InstalledPlugin]) -> Vec<ResolvedCliCommand> {
    let mut out = Vec::new();
    for entry in installed {
        let Some(manifest) = &entry.manifest else {
            continue;
        };
        if entry.error.is_some() || !entry.enabled || !manifest.has_capability(CAPABILITY_CLI) {
            continue;
        }
        let Some(cli) = &manifest.cli else {
            continue;
        };
        for command in &cli.commands {
            if command.hidden {
                continue;
            }
            out.push(ResolvedCliCommand {
                plugin_id: manifest.id.clone(),
                plugin_name: manifest.name.clone(),
                command: command.clone(),
                enabled: entry.enabled,
                manifest: manifest.clone(),
            });
        }
    }
    out.sort_by(|a, b| a.command.name.cmp(&b.command.name).then(a.plugin_id.cmp(&b.plugin_id)));
    out.dedup_by(|a, b| a.command.name == b.command.name);
    out
}

/// Validate CLI argument list forwarded to a plugin command.
pub fn validate_cli_args(args: &[String]) -> Result<(), CoreError> {
    if args.len() > MAX_CLI_ARGS {
        return Err(CoreError::InvalidInput(format!(
            "参数过多（最多 {MAX_CLI_ARGS} 个）"
        )));
    }
    for arg in args {
        if arg.len() > MAX_CLI_ARG_BYTES {
            return Err(CoreError::InvalidInput(format!(
                "单个参数过长（上限 {MAX_CLI_ARG_BYTES} 字节）"
            )));
        }
        if arg.contains('\0') {
            return Err(CoreError::InvalidInput("参数不能包含空字符".into()));
        }
    }
    if args.iter().any(|arg| arg == "--") {
        // `--` is a legitimate separator passed through to the plugin; no
        // extra restriction beyond size limits.
    }
    Ok(())
}

/// Build the JSON params passed to the plugin CLI method:
/// `{"args":[...],"stdin":"...","non_interactive":true}`.
pub fn build_cli_params(args: &[String], stdin: &str) -> Result<Value, CoreError> {
    validate_cli_args(args)?;
    if stdin.len() > MAX_CLI_STDIN_BYTES {
        return Err(CoreError::InvalidInput(format!(
            "标准输入超过大小上限（{} 字节）",
            MAX_CLI_STDIN_BYTES
        )));
    }
    Ok(json!({
        "args": args,
        "stdin": stdin,
        "non_interactive": true,
    }))
}

/// Output returned by a plugin CLI method to the host stdout/stderr/exit code.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PluginCliOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
}

/// Parse and validate the `data` payload returned by a plugin CLI method.
/// Accepted shapes: a plain string (stdout, exit code 0) or an object with
/// optional `stdout`, `stderr` and integer `exit_code` (0-255).
pub fn parse_cli_output(data: &Value) -> Result<PluginCliOutput, CoreError> {
    let (stdout, stderr, exit_code) = match data {
        Value::String(s) => (s.clone(), String::new(), 0),
        Value::Object(obj) => {
            let stdout = match obj.get("stdout") {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(s)) => s.clone(),
                Some(_) => return Err(CoreError::InvalidInput("CLI 输出的 stdout 必须是字符串".into())),
            };
            let stderr = match obj.get("stderr") {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(s)) => s.clone(),
                Some(_) => return Err(CoreError::InvalidInput("CLI 输出的 stderr 必须是字符串".into())),
            };
            let exit_code = match obj.get("exit_code") {
                None | Some(Value::Null) => 0,
                Some(v) => v
                    .as_i64()
                    .filter(|n| (0..=255).contains(n))
                    .ok_or_else(|| {
                        CoreError::InvalidInput("CLI 输出的 exit_code 必须是 0-255 的整数".into())
                    })? as i32,
            };
            (stdout, stderr, exit_code)
        }
        _ => {
            return Err(CoreError::InvalidInput(
                "插件 CLI 返回值必须是字符串或包含 stdout/stderr/exit_code 的对象".into(),
            ))
        }
    };
    if stdout.len() > MAX_CLI_STDOUT_BYTES {
        return Err(CoreError::InvalidInput(format!(
            "CLI 输出 stdout 过大（上限 {MAX_CLI_STDOUT_BYTES} 字节）"
        )));
    }
    if stderr.len() > MAX_CLI_STDERR_BYTES {
        return Err(CoreError::InvalidInput(format!(
            "CLI 错误输出 stderr 过大（上限 {MAX_CLI_STDERR_BYTES} 字节）"
        )));
    }
    Ok(PluginCliOutput {
        stdout,
        stderr,
        exit_code,
    })
}

/// Error message shown when a plugin command needs authorization or the
/// plugin is disabled: always points to the GUI plugin management page.
pub fn plugin_management_hint(plugin_id: &str, command: &str) -> String {
    format!(
        "插件命令 `{command}`（插件 {plugin_id}）当前不可用：插件可能已禁用或缺少权限。请在 TuneUnseal 的「设置 → 插件管理」中启用该插件并授权后重试。"
    )
}

/// Convert a failed `PluginCallResponse` into an actionable `CoreError`.
/// `permission_required` / `permission_denied` errors are rewritten to point
/// the user at plugin management, since CLI runs non-interactively.
pub fn map_cli_call_failure(
    plugin_id: &str,
    command: &str,
    response: &PluginCallResponse,
) -> CoreError {
    if let Some(error) = &response.error {
        if error.code == "permission_required" || error.code == "permission_denied" {
            return CoreError::Other(format!(
                "{}（{}）",
                plugin_management_hint(plugin_id, command),
                error.message
            ));
        }
        return CoreError::Other(format!(
            "插件返回错误（{}）：{}",
            error.code, error.message
        ));
    }
    CoreError::Other(format!("插件命令 `{command}` 执行失败"))
}

/// Run one plugin CLI command against an already loaded runtime.
pub fn invoke_plugin_cli(
    runtime: &crate::plugins::runtime::PluginRuntime,
    command: &PluginCliCommand,
    args: &[String],
    stdin: &str,
    timeout: Option<Duration>,
) -> Result<PluginCliOutput, CoreError> {
    let params = build_cli_params(args, stdin)?;
    let method = command.method_name();
    let response = match timeout {
        Some(timeout) => runtime.call_with_timeout(&method, &params, timeout)?,
        None => runtime.call(&method, &params)?,
    };
    if !response.ok {
        return Err(map_cli_call_failure(
            &runtime.manifest().id,
            &command.name,
            &response,
        ));
    }
    let data = response
        .data
        .as_ref()
        .ok_or_else(|| CoreError::Other("插件 CLI 调用缺少 data 字段".into()))?;
    parse_cli_output(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cli_with(commands: Value) -> PluginCli {
        serde_json::from_value(json!({ "commands": commands })).unwrap()
    }

    #[test]
    fn cli_validation_accepts_valid_and_rejects_reserved_or_duplicates() {
        let mut cli = cli_with(json!([
            { "name": "convert", "description": "Convert files" },
            { "name": "vault", "description": "Vault tools", "method": "cli.vault", "hidden": true }
        ]));
        validate_cli_block(&mut cli).unwrap();
        assert_eq!(cli.commands[0].method_name(), "cli.convert");
        assert_eq!(cli.commands[1].method_name(), "cli.vault");

        for reserved in ["help", "version", "gui", "plugin", "plugins", "update"] {
            let mut cli = cli_with(json!([{ "name": reserved, "description": "Bad" }]));
            assert!(validate_cli_block(&mut cli).is_err(), "reserved {reserved}");
        }
        let mut cli = cli_with(json!([
            { "name": "same", "description": "One" },
            { "name": "same", "description": "Two" }
        ]));
        assert!(validate_cli_block(&mut cli).is_err());
        let mut cli = cli_with(json!([]));
        assert!(validate_cli_block(&mut cli).is_err());
        let mut cli = cli_with(json!([{ "name": "Bad Name", "description": "Bad" }]));
        assert!(validate_cli_block(&mut cli).is_err());
        let mut cli = cli_with(json!([{ "name": "ok", "description": "" }]));
        assert!(validate_cli_block(&mut cli).is_err());
    }

    #[test]
    fn cli_output_parsing_and_params() {
        let params = build_cli_params(&["a".into(), "b".into()], "input").unwrap();
        assert_eq!(params["args"], json!(["a", "b"]));
        assert_eq!(params["stdin"], json!("input"));
        assert_eq!(params["non_interactive"], json!(true));

        let out = parse_cli_output(&json!({"stdout":"hi","stderr":"warn","exit_code":3})).unwrap();
        assert_eq!(out.stdout, "hi");
        assert_eq!(out.stderr, "warn");
        assert_eq!(out.exit_code, 3);
        let out = parse_cli_output(&json!("hello")).unwrap();
        assert_eq!(out.stdout, "hello");
        assert_eq!(out.exit_code, 0);
        assert!(parse_cli_output(&json!({"exit_code": 999})).is_err());
        assert!(parse_cli_output(&json!(123)).is_err());
    }
}
