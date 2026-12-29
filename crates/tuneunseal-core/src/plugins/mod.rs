//! Plugin runtime, `.tupkg` package management, host-rendered UI/config,
//! permissions, file/secret host APIs, CLI bridge and `online-search` v1.
//!
//! See `docs/plugin-spec.md` for the v2 package layout, WASM ABI, host
//! imports, permission model, UI/config declarations, CLI commands and JSON
//! contracts.

pub mod audit;
pub mod cli;
pub mod config;
pub mod files;
pub mod http;
pub mod manifest;
pub mod online_search;
pub mod package;
pub mod permissions;
pub mod runtime;

pub use audit::{AuditEntry, AuditLog};
pub use cli::{
    build_cli_params, invoke_plugin_cli, parse_cli_output, resolve_cli_command,
    validate_cli_block, visible_cli_commands, PluginCli, PluginCliCommand, PluginCliOutput,
    ResolvedCliCommand, RESERVED_CLI_COMMANDS,
};
pub use config::{
    effective_config_values, validate_config_schema, validate_config_values,
    validate_field_value, ConfigFieldKind, PathKind, PluginConfigStore, UiConfigField,
    UiConfigSchema,
};
pub use files::{execute_file_request, file_request_envelope};
pub use http::{
    effective_network_mode, execute_http_request, execute_http_request_authorized, HttpPolicy,
    HttpResponseData, is_blocked_ip,
};
pub use manifest::{
    host_allowed, host_matches, parse_manifest, validate_host_pattern, validate_manifest,
    validate_plugin_id, PluginManifest, PluginPermissions, PluginUi, UiPage, UiPageAction,
    UiPlacement, CAPABILITY_CLI, CAPABILITY_ONLINE_SEARCH, CAPABILITY_UI, PLUGIN_API_VERSION,
    PLUGIN_SCHEMA,
};
pub use online_search::{
    build_resolve_params, build_search_params, parse_resolve_params, parse_resolve_response,
    parse_search_params, parse_search_response, PluginTrack, ResolveResult,
};
pub use package::{InstalledPlugin, PluginManager, PACKAGE_EXTENSION};
pub use permissions::{
    validate_grant_directory, FileGrant, GrantMode, PermissionPrompter, PermissionRequest,
    PluginGrants, PluginPermissionStore,
};
pub use runtime::{PluginCallResponse, PluginRuntime, RuntimeLimits};

use serde::{Deserialize, Serialize};

/// Error object used by plugin envelopes: `{"code":"...","message":"..."}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginErrorInfo {
    pub code: String,
    pub message: String,
}

/// Canonicalize persisted plugin IDs (valid plugin IDs, sorted and deduplicated).
pub fn canonical_plugin_ids(ids: &[String]) -> Vec<String> {
    manifest::canonical_disabled_plugin_ids(ids)
}

#[cfg(test)]
mod tests;
