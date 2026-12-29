//! Plugin UI config schema (JSON Schema subset) and config/secret storage.
//!
//! Non-secret config values live in `<data_dir>/plugin-config/<plugin_id>.json`.
//! Secret fields are stored separately in an encrypted vault
//! (`<data_dir>/plugin-config/<plugin_id>.secrets.json`) whose 256-bit key is
//! kept in `<data_dir>/plugin-config/.vault.key`; plugins read secrets only
//! through the host `secret_get` import.

use crate::plugins::manifest::PluginManifest;
use crate::CoreError;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_CONFIG_PROPERTIES: usize = 64;
pub const MAX_CONFIG_JSON_BYTES: usize = 512 * 1024;
pub const MAX_STRING_VALUE_BYTES: usize = 8192;
pub const MAX_PATH_VALUE_CHARS: usize = 1024;
pub const MAX_ENUM_OPTIONS: usize = 64;
pub const MAX_SECRET_VALUE_BYTES: usize = 8192;

/// Field types supported by the host-rendered config form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigFieldKind {
    String,
    Number,
    Boolean,
    Enum,
    Path,
    Secret,
}

/// How a `path` field is used by the form (file picker, directory picker or both).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathKind {
    File,
    Directory,
    Any,
}

impl Default for PathKind {
    fn default() -> Self {
        PathKind::Any
    }
}

/// One config property in the supported JSON Schema subset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UiConfigField {
    #[serde(rename = "type")]
    pub kind: ConfigFieldKind,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
    /// Allowed values for `enum` fields (strings, numbers or booleans).
    #[serde(rename = "enum", default, skip_serializing_if = "Vec::is_empty")]
    pub enum_values: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximum: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path_type: Option<PathKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
}

/// `ui.config`: an object schema with the supported field subset.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UiConfigSchema {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default)]
    pub properties: BTreeMap<String, UiConfigField>,
    #[serde(default)]
    pub required: Vec<String>,
}

fn invalid(message: impl Into<String>) -> CoreError {
    CoreError::InvalidInput(message.into())
}

fn valid_property_key(key: &str) -> bool {
    let bytes = key.as_bytes();
    if bytes.is_empty() || bytes.len() > 48 {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

fn is_primitive(value: &Value) -> bool {
    matches!(value, Value::String(_) | Value::Number(_) | Value::Bool(_))
}

/// Validate and normalize `ui.config`.
pub fn validate_config_schema(schema: &mut UiConfigSchema) -> Result<(), CoreError> {
    if let Some(title) = schema.title.take() {
        let title = title.trim().to_string();
        if title.chars().count() > 80 {
            return Err(invalid("插件 ui.config.title 过长（最多 80 个字符）"));
        }
        schema.title = if title.is_empty() { None } else { Some(title) };
    }
    if schema.properties.len() > MAX_CONFIG_PROPERTIES {
        return Err(invalid(format!(
            "插件 ui.config.properties 过多（最多 {MAX_CONFIG_PROPERTIES} 项）"
        )));
    }
    for (key, field) in &mut schema.properties {
        if !valid_property_key(key) {
            return Err(invalid(format!(
                "插件 ui.config 属性名无效：{key}（仅允许字母、数字、_、.、-，且以字母或 _ 开头）"
            )));
        }
        let title = field.title.trim().to_string();
        if title.chars().count() > 60 {
            return Err(invalid(format!(
                "插件 ui.config.{key}.title 过长（最多 60 个字符）"
            )));
        }
        field.title = if title.is_empty() {
            key.clone()
        } else {
            title
        };
        let description = field.description.trim().to_string();
        if description.chars().count() > 200 {
            return Err(invalid(format!(
                "插件 ui.config.{key}.description 过长（最多 200 个字符）"
            )));
        }
        field.description = description;
        if let Some(placeholder) = field.placeholder.take() {
            let placeholder = placeholder.trim().to_string();
            if placeholder.chars().count() > 80 {
                return Err(invalid(format!(
                    "插件 ui.config.{key}.placeholder 过长（最多 80 个字符）"
                )));
            }
            field.placeholder = if placeholder.is_empty() {
                None
            } else {
                Some(placeholder)
            };
        }
        match field.kind {
            ConfigFieldKind::Enum => {
                if field.enum_values.is_empty() {
                    return Err(invalid(format!(
                        "插件 ui.config.{key} 为 enum 类型，必须提供非空 enum 选项"
                    )));
                }
                if field.enum_values.len() > MAX_ENUM_OPTIONS {
                    return Err(invalid(format!(
                        "插件 ui.config.{key}.enum 选项过多（最多 {MAX_ENUM_OPTIONS} 项）"
                    )));
                }
                if !field.enum_values.iter().all(is_primitive) {
                    return Err(invalid(format!(
                        "插件 ui.config.{key}.enum 只能包含字符串、数字或布尔值"
                    )));
                }
                let mut seen: Vec<&Value> = Vec::new();
                for value in &field.enum_values {
                    if seen.contains(&value) {
                        return Err(invalid(format!(
                            "插件 ui.config.{key}.enum 包含重复选项"
                        )));
                    }
                    seen.push(value);
                }
                if field.default.is_some() {
                    let default = field.default.as_ref().unwrap();
                    if !field.enum_values.contains(default) {
                        return Err(invalid(format!(
                            "插件 ui.config.{key}.default 不在 enum 选项内"
                        )));
                    }
                }
            }
            ConfigFieldKind::Secret => {
                if field.default.is_some() {
                    return Err(invalid(format!(
                        "插件 ui.config.{key} 为 secret 类型，不允许在清单中提供默认值"
                    )));
                }
                if !field.enum_values.is_empty() {
                    return Err(invalid(format!(
                        "插件 ui.config.{key} 为 secret 类型，不能同时声明 enum"
                    )));
                }
            }
            ConfigFieldKind::Number => {
                if !field.enum_values.is_empty() {
                    return Err(invalid(format!(
                        "插件 ui.config.{key} 为 number 类型，不能同时声明 enum"
                    )));
                }
                if let (Some(min), Some(max)) = (field.minimum, field.maximum) {
                    if min > max {
                        return Err(invalid(format!(
                            "插件 ui.config.{key} 的 minimum 不能大于 maximum"
                        )));
                    }
                }
            }
            _ => {
                if !field.enum_values.is_empty() {
                    return Err(invalid(format!(
                        "插件 ui.config.{key} 不是 enum 类型，不能声明 enum"
                    )));
                }
            }
        }
        if let Some(default) = &field.default {
            validate_field_value(key, field, default)
                .map_err(|msg| invalid(format!("插件 ui.config.{key}.default 无效：{msg}")))?;
        }
    }
    let mut required: Vec<String> = Vec::new();
    for key in &schema.required {
        if !schema.properties.contains_key(key) {
            return Err(invalid(format!(
                "插件 ui.config.required 引用了不存在的属性：{key}"
            )));
        }
        if required.iter().any(|k| k == key) {
            return Err(invalid(format!(
                "插件 ui.config.required 包含重复属性：{key}"
            )));
        }
        required.push(key.clone());
    }
    schema.required = required;
    Ok(())
}

/// Validate one value against a field definition. Returns a readable Chinese
/// message without the field key prefix.
pub fn validate_field_value(key: &str, field: &UiConfigField, value: &Value) -> Result<(), String> {
    match field.kind {
        ConfigFieldKind::String => {
            let Some(s) = value.as_str() else {
                return Err("必须是字符串".into());
            };
            if s.len() > MAX_STRING_VALUE_BYTES {
                return Err(format!("长度超过 {MAX_STRING_VALUE_BYTES} 字节"));
            }
            Ok(())
        }
        ConfigFieldKind::Number => {
            let Some(n) = value.as_f64() else {
                return Err("必须是数字".into());
            };
            if !n.is_finite() {
                return Err("必须是有限数字".into());
            }
            if let Some(min) = field.minimum {
                if n < min {
                    return Err(format!("不能小于 {min}"));
                }
            }
            if let Some(max) = field.maximum {
                if n > max {
                    return Err(format!("不能大于 {max}"));
                }
            }
            Ok(())
        }
        ConfigFieldKind::Boolean => {
            if value.is_boolean() {
                Ok(())
            } else {
                Err("必须是布尔值".into())
            }
        }
        ConfigFieldKind::Enum => {
            if field.enum_values.contains(value) {
                Ok(())
            } else {
                Err(format!("必须是允许的选项之一（{key}）"))
            }
        }
        ConfigFieldKind::Path => {
            let Some(s) = value.as_str() else {
                return Err("必须是路径字符串".into());
            };
            if s.chars().count() > MAX_PATH_VALUE_CHARS {
                return Err(format!("路径过长（最多 {MAX_PATH_VALUE_CHARS} 个字符）"));
            }
            if s.is_empty() {
                return Ok(());
            }
            if s.chars().any(|c| c.is_control() || c == '\0') {
                return Err("路径不能包含控制字符或空字符".into());
            }
            let path = Path::new(s);
            if !path.is_absolute() {
                return Err("路径必须是绝对路径".into());
            }
            if path
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
            {
                return Err("路径不能包含 ..".into());
            }
            Ok(())
        }
        ConfigFieldKind::Secret => Err("secret 字段不能写入配置文件，请使用加密密钥存储".into()),
    }
}

/// Validate and normalize a complete config value map against the schema.
/// Secret fields must not be present in `values`; reject unknown keys.
pub fn validate_config_values(
    schema: &UiConfigSchema,
    values: &BTreeMap<String, Value>,
) -> Result<BTreeMap<String, Value>, CoreError> {
    let mut out = BTreeMap::new();
    for (key, value) in values {
        let Some(field) = schema.properties.get(key) else {
            return Err(invalid(format!("未知的配置项：{key}")));
        };
        validate_field_value(key, field, value)
            .map_err(|msg| invalid(format!("配置项 {key} 无效：{msg}")))?;
        out.insert(key.clone(), value.clone());
    }
    for key in &schema.required {
        let has_value = out.get(key).is_some_and(|v| !v.is_null());
        let has_default = schema
            .properties
            .get(key)
            .and_then(|f| f.default.as_ref())
            .is_some();
        let is_secret = schema
            .properties
            .get(key)
            .is_some_and(|f| f.kind == ConfigFieldKind::Secret);
        if !has_value && !has_default && !is_secret {
            return Err(invalid(format!("缺少必填配置项：{key}")));
        }
    }
    Ok(out)
}

/// Effective non-secret config values: schema defaults overlaid with saved
/// values that still validate. Invalid or unknown saved keys are ignored.
pub fn effective_config_values(
    schema: &UiConfigSchema,
    saved: &BTreeMap<String, Value>,
) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    for (key, field) in &schema.properties {
        if field.kind == ConfigFieldKind::Secret {
            continue;
        }
        if let Some(default) = &field.default {
            if validate_field_value(key, field, default).is_ok() {
                out.insert(key.clone(), default.clone());
            }
        }
    }
    for (key, value) in saved {
        let Some(field) = schema.properties.get(key) else {
            continue;
        };
        if field.kind == ConfigFieldKind::Secret {
            continue;
        }
        if validate_field_value(key, field, value).is_ok() {
            out.insert(key.clone(), value.clone());
        }
    }
    out
}

/// File-backed plugin config and encrypted secret store rooted at `<data_dir>`.
#[derive(Clone, Debug)]
pub struct PluginConfigStore {
    data_dir: PathBuf,
}

impl PluginConfigStore {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
        }
    }

    pub fn config_dir(&self) -> PathBuf {
        self.data_dir.join("plugin-config")
    }

    pub fn config_path(&self, plugin_id: &str) -> PathBuf {
        self.config_dir().join(format!("{plugin_id}.json"))
    }

    pub fn secrets_path(&self, plugin_id: &str) -> PathBuf {
        self.config_dir().join(format!("{plugin_id}.secrets.json"))
    }

    fn vault_key_path(&self) -> PathBuf {
        self.config_dir().join(".vault.key")
    }

    /// Load the saved non-secret config map. Missing or corrupt files return
    /// an empty map; corrupt JSON is moved aside to `<name>.corrupt`.
    pub fn load_values(&self, plugin_id: &str) -> BTreeMap<String, Value> {
        let path = self.config_path(plugin_id);
        match fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<BTreeMap<String, Value>>(&text) {
                Ok(values) => values,
                Err(_) => {
                    backup_corrupt(&path);
                    BTreeMap::new()
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
            Err(_) => {
                backup_corrupt(&path);
                BTreeMap::new()
            }
        }
    }

    /// Validate and persist non-secret config values atomically.
    pub fn save_values(
        &self,
        plugin_id: &str,
        schema: &UiConfigSchema,
        values: &BTreeMap<String, Value>,
    ) -> Result<BTreeMap<String, Value>, CoreError> {
        let validated = validate_config_values(schema, values)?;
        let json = serde_json::to_vec_pretty(&validated)?;
        if json.len() > MAX_CONFIG_JSON_BYTES {
            return Err(invalid(format!(
                "插件配置过大（上限 {} KB）",
                MAX_CONFIG_JSON_BYTES / 1024
            )));
        }
        fs::create_dir_all(self.config_dir())?;
        crate::write_file_atomic(&self.config_path(plugin_id), &json)?;
        Ok(validated)
    }

    /// Effective config values returned by the host `config_get` import.
    pub fn effective_values(
        &self,
        manifest: &PluginManifest,
    ) -> BTreeMap<String, Value> {
        let saved = self.load_values(&manifest.id);
        match manifest.ui.as_ref().and_then(|ui| ui.config.as_ref()) {
            Some(schema) => effective_config_values(schema, &saved),
            None => saved,
        }
    }

    /// Validate and persist a secret field value for `plugin_id`.
    pub fn set_secret(
        &self,
        manifest: &PluginManifest,
        key: &str,
        value: &str,
    ) -> Result<(), CoreError> {
        let field = manifest
            .ui
            .as_ref()
            .and_then(|ui| ui.config.as_ref())
            .and_then(|schema| schema.properties.get(key))
            .ok_or_else(|| invalid(format!("未知的配置项：{key}")))?;
        if field.kind != ConfigFieldKind::Secret {
            return Err(invalid(format!("配置项 {key} 不是 secret 字段")));
        }
        if value.len() > MAX_SECRET_VALUE_BYTES {
            return Err(invalid(format!(
                "密钥 {key} 过长（最多 {MAX_SECRET_VALUE_BYTES} 字节）"
            )));
        }
        if value.is_empty() {
            return self.remove_secret(&manifest.id, key);
        }
        let mut secrets = self.load_secrets(&manifest.id);
        secrets.insert(key.to_string(), value.to_string());
        self.save_secrets(&manifest.id, &secrets)
    }

    /// Read a stored secret value (used by the host `secret_get` import).
    pub fn get_secret(&self, plugin_id: &str, key: &str) -> Option<String> {
        self.load_secrets(plugin_id).remove(key)
    }

    /// Remove one stored secret. Removing a missing key succeeds.
    pub fn remove_secret(&self, plugin_id: &str, key: &str) -> Result<(), CoreError> {
        let mut secrets = self.load_secrets(plugin_id);
        if secrets.remove(key).is_some() {
            self.save_secrets(plugin_id, &secrets)?;
        }
        Ok(())
    }

    /// Names of secrets currently configured for a plugin (values never returned).
    pub fn secret_keys(&self, plugin_id: &str) -> Vec<String> {
        self.load_secrets(plugin_id).keys().cloned().collect()
    }

    /// Delete config and secret files for a plugin (used on uninstall).
    pub fn remove_plugin_data(&self, plugin_id: &str) {
        for path in [self.config_path(plugin_id), self.secrets_path(plugin_id)] {
            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => {}
            }
        }
    }

    fn load_vault_key(&self, create: bool) -> Result<Option<[u8; 32]>, CoreError> {
        let path = self.vault_key_path();
        match fs::read(&path) {
            Ok(bytes) if bytes.len() == 32 => {
                let mut key = [0u8; 32];
                key.copy_from_slice(&bytes);
                return Ok(Some(key));
            }
            Ok(_) => {
                backup_corrupt(&path);
                if !create {
                    return Ok(None);
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                if !create {
                    return Ok(None);
                }
            }
            Err(err) => return Err(err.into()),
        }
        let rng = SystemRandom::new();
        let mut key = [0u8; 32];
        rng.fill(&mut key)
            .map_err(|_| CoreError::Other("生成密钥存储主密钥失败".into()))?;
        fs::create_dir_all(self.config_dir())?;
        crate::write_file_atomic(&path, &key)?;
        restrict_private_file(&path);
        Ok(Some(key))
    }

    fn load_secrets(&self, plugin_id: &str) -> BTreeMap<String, String> {
        let path = self.secrets_path(plugin_id);
        let Ok(text) = fs::read_to_string(&path) else {
            return BTreeMap::new();
        };
        let parsed: Result<BTreeMap<String, String>, _> = (|| {
            let blob: VaultBlob = serde_json::from_str(&text)?;
            if blob.version != 1 {
                return Err(serde_json::Error::io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "unsupported vault version",
                )));
            }
            let key = self
                .load_vault_key(false)
                .map_err(|_| serde_json::Error::io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "vault key unavailable",
                )))?
                .ok_or_else(|| {
                    serde_json::Error::io(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "vault key missing",
                    ))
                })?;
            let nonce_bytes = decode_hex(&blob.nonce).ok_or_else(|| {
                serde_json::Error::io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "invalid nonce",
                ))
            })?;
            let mut data = decode_hex(&blob.ciphertext).ok_or_else(|| {
                serde_json::Error::io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "invalid ciphertext",
                ))
            })?;
            let nonce_arr: [u8; 12] = nonce_bytes.try_into().map_err(|_| {
                serde_json::Error::io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "invalid nonce length",
                ))
            })?;
            let unbound = UnboundKey::new(&AES_256_GCM, &key).map_err(|_| {
                serde_json::Error::io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "invalid vault key",
                ))
            })?;
            let less_safe = LessSafeKey::new(unbound);
            let plaintext = less_safe
                .open_in_place(
                    Nonce::assume_unique_for_key(nonce_arr),
                    Aad::from(plugin_id.as_bytes()),
                    &mut data,
                )
                .map_err(|_| {
                    serde_json::Error::io(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "vault authentication failed",
                    ))
                })?;
            Ok(serde_json::from_slice::<BTreeMap<String, String>>(plaintext)?)
        })();
        match parsed {
            Ok(secrets) => secrets,
            Err(_) => {
                backup_corrupt(&path);
                BTreeMap::new()
            }
        }
    }

    fn save_secrets(
        &self,
        plugin_id: &str,
        secrets: &BTreeMap<String, String>,
    ) -> Result<(), CoreError> {
        if secrets.is_empty() {
            match fs::remove_file(self.secrets_path(plugin_id)) {
                Ok(()) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => return Err(err.into()),
            }
            return Ok(());
        }
        let Some(key) = self.load_vault_key(true)? else {
            return Err(CoreError::Other("无法初始化密钥存储".into()));
        };
        let plaintext = serde_json::to_vec(secrets)?;
        if plaintext.len() > MAX_CONFIG_JSON_BYTES {
            return Err(invalid(format!(
                "插件密钥数据过大（上限 {} KB）",
                MAX_CONFIG_JSON_BYTES / 1024
            )));
        }
        let rng = SystemRandom::new();
        let mut nonce_bytes = [0u8; 12];
        rng.fill(&mut nonce_bytes)
            .map_err(|_| CoreError::Other("生成加密随机数失败".into()))?;
        let unbound = UnboundKey::new(&AES_256_GCM, &key)
            .map_err(|_| CoreError::Other("初始化密钥存储加密失败".into()))?;
        let less_safe = LessSafeKey::new(unbound);
        let mut in_out = plaintext;
        less_safe
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce_bytes),
                Aad::from(plugin_id.as_bytes()),
                &mut in_out,
            )
            .map_err(|_| CoreError::Other("加密插件密钥失败".into()))?;
        let blob = VaultBlob {
            version: 1,
            nonce: encode_hex(&nonce_bytes),
            ciphertext: encode_hex(&in_out),
        };
        let json = serde_json::to_vec_pretty(&blob)?;
        fs::create_dir_all(self.config_dir())?;
        crate::write_file_atomic(&self.secrets_path(plugin_id), &json)?;
        restrict_private_file(&self.secrets_path(plugin_id));
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct VaultBlob {
    version: u32,
    nonce: String,
    ciphertext: String,
}

fn backup_corrupt(path: &Path) {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut target = dir.join(format!("{name}.corrupt"));
    let mut serial = 2u32;
    while target.exists() && serial < 10_000 {
        target = dir.join(format!("{name}.corrupt.{serial}"));
        serial += 1;
    }
    let _ = fs::rename(path, target);
}

fn restrict_private_file(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = path;
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0;
    while i < bytes.len() {
        let hi = hex_val(bytes[i])?;
        let lo = hex_val(bytes[i + 1])?;
        out.push((hi << 4) | lo);
        i += 2;
    }
    Some(out)
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
