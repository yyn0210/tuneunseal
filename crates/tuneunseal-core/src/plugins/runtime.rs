//! Wasmtime-based plugin runtime (`wasm32-wasip1`).
//!
//! Every `tuneunseal_call` runs in a fresh `Store`/`Instance`, so a trap,
//! out-of-bounds access or memory exhaustion cannot leak into later calls.
//! Only the compiled `Module` and `Engine` are reused.
//!
//! Guest ABI (stable, documented in `docs/plugin-spec.md`):
//! - exports `memory`, `alloc(i32) -> i32`, `free(ptr, len)`,
//!   `tuneunseal_call(method_ptr, method_len, params_ptr, params_len) -> i32`
//! - `tuneunseal_call` and host `http_request` return a pointer to a
//!   length-prefixed UTF-8 JSON buffer `[u32 little-endian length][bytes]`
//! - imports under module `tuneunseal`: `http_request(ptr, len) -> i32`,
//!   `log(level, ptr, len)`

use crate::plugins::audit::{AuditEntry, AuditLog};
use crate::plugins::config::{ConfigFieldKind, PluginConfigStore};
use crate::plugins::files::file_request_envelope;
use crate::plugins::http::{http_request_envelope_authorized, HttpPolicy};
use crate::plugins::manifest::PluginManifest;
use crate::plugins::permissions::{
    PermissionPrompter, PluginGrants, PluginPermissionStore,
};
use crate::plugins::PluginErrorInfo;
use crate::CoreError;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;
use wasmtime::{Caller, Config, Engine, Instance, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder, TypedFunc};
use wasmtime_wasi::p1::WasiP1Ctx;
use wasmtime_wasi::WasiCtxBuilder;

/// Maximum bytes accepted for a host `http_request` JSON payload (excluding
/// the declared request body, which has its own policy limit).
pub const MAX_HTTP_REQUEST_JSON: usize = 256 * 1024;
/// Maximum bytes accepted for a single `log` message.
pub const MAX_LOG_MESSAGE_BYTES: usize = 4096;
/// Maximum bytes accepted for a config/secret host request JSON payload.
pub const MAX_CONFIG_JSON: usize = 16 * 1024;
/// Maximum bytes accepted for a file request JSON payload (base64 of a
/// 16 MiB file plus envelope overhead).
pub const MAX_FILE_REQUEST_JSON: usize = 24 * 1024 * 1024;

/// Runtime safety limits. `Default` is used by the application; tests use
/// shorter timeouts / smaller limits via [`PluginRuntime::with_limits`].
#[derive(Clone, Debug)]
pub struct RuntimeLimits {
    /// Wall-clock timeout for one plugin call (epoch interruption).
    pub timeout: Duration,
    /// Maximum linear memory per instance. Also caps the guest's total heap.
    pub memory_limit_bytes: usize,
    /// Maximum method name + params JSON size.
    pub max_request_bytes: usize,
    /// Maximum result JSON size read back from the guest.
    pub max_result_bytes: usize,
    pub max_log_entries: usize,
    /// Maximum total bytes of collected log lines.
    pub max_log_bytes: usize,
    pub http: HttpPolicy,
}

impl Default for RuntimeLimits {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(30),
            memory_limit_bytes: 64 * 1024 * 1024,
            max_request_bytes: 4 * 1024 * 1024,
            max_result_bytes: 8 * 1024 * 1024,
            max_log_entries: 200,
            max_log_bytes: 32 * 1024,
            http: HttpPolicy::default(),
        }
    }
}

struct HostState {
    wasi: WasiP1Ctx,
    limits: StoreLimits,
    manifest: PluginManifest,
    data_dir: Option<PathBuf>,
    fallback_grants: PluginGrants,
    prompt: Option<PermissionPrompter>,
    audit: Option<AuditLog>,
    http: HttpPolicy,
    logs: Vec<String>,
    log_bytes: usize,
    log_truncated: bool,
    max_log_entries: usize,
    max_log_bytes: usize,
}

impl HostState {
    /// Reload grants from disk when a data directory is configured so grant
    /// changes on the management page apply immediately.
    fn current_grants(&self) -> PluginGrants {
        match &self.data_dir {
            Some(dir) => PluginPermissionStore::new(dir).load(&self.manifest),
            None => self.fallback_grants.clone(),
        }
    }
}

/// Result of one `tuneunseal_call`, parsed from the plugin's JSON envelope.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginCallResponse {
    pub ok: bool,
    pub data: Option<Value>,
    pub error: Option<PluginErrorInfo>,
    /// Lines emitted through the `tuneunseal.log` import during this call.
    pub logs: Vec<String>,
}

impl PluginCallResponse {
    /// Parse `{"ok":true,"data":...}` or `{"ok":false,"error":{"code","message"}}`.
    pub fn from_envelope_json(raw: &str, logs: Vec<String>) -> Result<Self, CoreError> {
        let value: Value = serde_json::from_str(raw).map_err(|e| {
            CoreError::Other(format!("插件返回的结果不是有效的 JSON：{e}"))
        })?;
        Self::from_envelope_value(value, logs)
    }

    pub fn from_envelope_value(value: Value, logs: Vec<String>) -> Result<Self, CoreError> {
        let Some(obj) = value.as_object() else {
            return Err(CoreError::Other(
                "插件返回的结果必须是 JSON 对象信封".into(),
            ));
        };
        let Some(ok) = obj.get("ok").and_then(|v| v.as_bool()) else {
            return Err(CoreError::Other(
                "插件返回的信封格式无效：缺少布尔字段 ok".into(),
            ));
        };
        if ok {
            let Some(data) = obj.get("data") else {
                return Err(CoreError::Other(
                    "插件返回的成功信封缺少 data 字段".into(),
                ));
            };
            return Ok(PluginCallResponse {
                ok: true,
                data: Some(data.clone()),
                error: None,
                logs,
            });
        }
        let Some(error_obj) = obj.get("error").and_then(|v| v.as_object()) else {
            return Err(CoreError::Other(
                "插件返回的错误信封缺少 error 对象".into(),
            ));
        };
        let code = error_obj
            .get("code")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| CoreError::Other("插件返回的错误信封缺少 code".into()))?;
        let message = error_obj
            .get("message")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| CoreError::Other("插件返回的错误信封缺少 message".into()))?;
        if code.len() > 64 {
            return Err(CoreError::Other("插件返回的错误 code 过长".into()));
        }
        if message.chars().count() > 500 {
            return Err(CoreError::Other("插件返回的错误 message 过长".into()));
        }
        Ok(PluginCallResponse {
            ok: false,
            data: None,
            error: Some(PluginErrorInfo {
                code: code.to_string(),
                message: message.to_string(),
            }),
            logs,
        })
    }
}

/// Compiled plugin module plus its manifest. Thread-safe and reusable; each
/// call gets a fresh isolated instance.
pub struct PluginRuntime {
    engine: Engine,
    module: Module,
    manifest: PluginManifest,
    limits: RuntimeLimits,
    data_dir: Option<PathBuf>,
    fallback_grants: PluginGrants,
    prompt: Option<PermissionPrompter>,
    audit: Option<AuditLog>,
}

impl PluginRuntime {
    pub fn new(manifest: PluginManifest, wasm: &[u8]) -> Result<Self, CoreError> {
        Self::with_limits(manifest, wasm, RuntimeLimits::default())
    }

    pub fn with_limits(
        manifest: PluginManifest,
        wasm: &[u8],
        limits: RuntimeLimits,
    ) -> Result<Self, CoreError> {
        if !is_wasm_binary(wasm) {
            return Err(CoreError::InvalidInput(
                "插件入口不是有效的 WASM 模块（缺少 \\0asm 魔数）".into(),
            ));
        }
        let mut config = Config::new();
        config.epoch_interruption(true);
        let engine = Engine::new(&config)
            .map_err(|e| CoreError::Other(format!("初始化 WASM 引擎失败：{e}")))?;
        let module = Module::new(&engine, wasm)
            .map_err(|e| CoreError::InvalidInput(format!("插件 WASM 模块无效：{e}")))?;
        let fallback_grants = PluginGrants::defaults_for(&manifest);
        Ok(Self {
            engine,
            module,
            manifest,
            limits,
            data_dir: None,
            fallback_grants,
            prompt: None,
            audit: None,
        })
    }

    /// Bind the runtime to an application data directory. Config, secrets,
    /// persisted grants and the audit log all resolve under this directory.
    pub fn with_data_dir(mut self, data_dir: impl Into<PathBuf>) -> Self {
        let data_dir = data_dir.into();
        self.fallback_grants = PluginPermissionStore::new(&data_dir).load(&self.manifest);
        self.audit = Some(AuditLog::new(&data_dir));
        self.data_dir = Some(data_dir);
        self
    }

    /// Override fallback grants used when no data directory is configured
    /// (mainly useful for tests). When a data directory is set, persisted
    /// grants always win.
    pub fn with_grants(mut self, grants: PluginGrants) -> Self {
        self.fallback_grants = grants;
        self
    }

    /// Install an interactive prompter for `ask` grants. Without one,
    /// `ask` grants fail with `permission_required`.
    pub fn with_permission_prompt(mut self, prompt: PermissionPrompter) -> Self {
        self.prompt = Some(prompt);
        self
    }

    pub fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    pub fn limits(&self) -> &RuntimeLimits {
        &self.limits
    }

    /// Invoke `tuneunseal_call(method, params_json)` with a JSON value or `null`.
    pub fn call(&self, method: &str, params: &Value) -> Result<PluginCallResponse, CoreError> {
        let params_json = serde_json::to_string(params)
            .map_err(|e| CoreError::Other(format!("序列化调用参数失败：{e}")))?;
        self.call_json(method, &params_json)
    }

    /// Invoke `tuneunseal_call` with a JSON value and a per-call timeout
    /// override (the remaining runtime limits stay unchanged).
    pub fn call_with_timeout(
        &self,
        method: &str,
        params: &Value,
        timeout: Duration,
    ) -> Result<PluginCallResponse, CoreError> {
        let params_json = serde_json::to_string(params)
            .map_err(|e| CoreError::Other(format!("序列化调用参数失败：{e}")))?;
        let mut limits = self.limits.clone();
        limits.timeout = timeout;
        self.call_json_with_limits(method, &params_json, &limits)
    }

    /// Invoke `tuneunseal_call` with pre-serialized params JSON.
    pub fn call_json(
        &self,
        method: &str,
        params_json: &str,
    ) -> Result<PluginCallResponse, CoreError> {
        self.call_json_with_limits(method, params_json, &self.limits)
    }

    fn call_json_with_limits(
        &self,
        method: &str,
        params_json: &str,
        limits: &RuntimeLimits,
    ) -> Result<PluginCallResponse, CoreError> {
        if method.is_empty() || method.len() > 128 {
            return Err(CoreError::InvalidInput(
                "插件方法名不能为空且不能超过 128 个字符".into(),
            ));
        }
        if serde_json::from_str::<Value>(params_json).is_err() {
            return Err(CoreError::InvalidInput(
                "插件调用参数不是有效的 JSON".into(),
            ));
        }
        let request_bytes = method.len() + params_json.len();
        if request_bytes > limits.max_request_bytes {
            return Err(CoreError::InvalidInput(format!(
                "插件调用参数超过大小上限（{} 字节）",
                limits.max_request_bytes
            )));
        }

        let limits = limits.clone();
        let store_limits = StoreLimitsBuilder::new()
            .memory_size(limits.memory_limit_bytes)
            .trap_on_grow_failure(true)
            .build();
        let state = HostState {
            // Defaults: no preopened dirs, no env, no args, stdin closed,
            // stdout/stderr discarded, sockets denied.
            wasi: WasiCtxBuilder::new().build_p1(),
            limits: store_limits,
            manifest: self.manifest.clone(),
            data_dir: self.data_dir.clone(),
            fallback_grants: self.fallback_grants.clone(),
            prompt: self.prompt.clone(),
            audit: self.audit.clone(),
            http: limits.http.clone().clamped(),
            logs: Vec::new(),
            log_bytes: 0,
            log_truncated: false,
            max_log_entries: limits.max_log_entries,
            max_log_bytes: limits.max_log_bytes,
        };
        let mut store = Store::new(&self.engine, state);
        store.limiter(|s| &mut s.limits);
        store.set_epoch_deadline(1);

        let timed_out = Arc::new(AtomicBool::new(false));
        let (done_tx, done_rx) = mpsc::channel::<()>();
        let engine = self.engine.clone();
        let flag = timed_out.clone();
        let timeout = limits.timeout;
        let watcher = std::thread::Builder::new()
            .name("tuneunseal-plugin-timeout".into())
            .spawn(move || {
                if done_rx.recv_timeout(timeout).is_err() {
                    flag.store(true, Ordering::SeqCst);
                    engine.increment_epoch();
                }
            })
            .map_err(|e| CoreError::Other(format!("启动插件超时监控失败：{e}")))?;

        let outcome = self.execute_call(&mut store, method, params_json, &timed_out, &limits);
        let _ = done_tx.send(());
        let _ = watcher.join();

        let (raw, logs) = outcome?;
        PluginCallResponse::from_envelope_json(&raw, logs)
    }

    fn execute_call(
        &self,
        store: &mut Store<HostState>,
        method: &str,
        params_json: &str,
        timed_out: &AtomicBool,
        limits: &RuntimeLimits,
    ) -> Result<(String, Vec<String>), CoreError> {
        let map_err = |err: wasmtime::Error| map_wasm_error(err, timed_out, limits.timeout);

        let mut linker: Linker<HostState> = Linker::new(&self.engine);
        wasmtime_wasi::p1::add_to_linker_sync(&mut linker, |state: &mut HostState| {
            &mut state.wasi
        })
        .map_err(|e| CoreError::Other(format!("注册 WASI 接口失败：{e}")))?;
        linker
            .func_wrap("tuneunseal", "http_request", host_http_request)
            .map_err(|e| CoreError::Other(format!("注册 http_request 失败：{e}")))?;
        linker
            .func_wrap("tuneunseal", "log", host_log)
            .map_err(|e| CoreError::Other(format!("注册 log 失败：{e}")))?;
        linker
            .func_wrap("tuneunseal", "config_get", host_config_get)
            .map_err(|e| CoreError::Other(format!("注册 config_get 失败：{e}")))?;
        linker
            .func_wrap("tuneunseal", "secret_get", host_secret_get)
            .map_err(|e| CoreError::Other(format!("注册 secret_get 失败：{e}")))?;
        linker
            .func_wrap("tuneunseal", "file_request", host_file_request)
            .map_err(|e| CoreError::Other(format!("注册 file_request 失败：{e}")))?;

        let instance = linker
            .instantiate(&mut *store, &self.module)
            .map_err(&map_err)?;

        let result = call_guest(&mut *store, &instance, method, params_json, limits, timed_out);
        let logs = store.data().logs.clone();
        let raw = result?;
        Ok((raw, logs))
    }
}

/// Validate that `bytes` is a parseable WASM module (used during installation).
pub fn validate_wasm_bytes(bytes: &[u8]) -> Result<(), CoreError> {
    if !is_wasm_binary(bytes) {
        return Err(CoreError::InvalidInput(
            "入口文件不是有效的 WASM 模块（缺少 \\0asm 魔数）".into(),
        ));
    }
    let mut config = Config::new();
    config.epoch_interruption(true);
    let engine = Engine::new(&config)
        .map_err(|e| CoreError::Other(format!("初始化 WASM 引擎失败：{e}")))?;
    Module::validate(&engine, bytes)
        .map_err(|e| CoreError::InvalidInput(format!("入口文件不是有效的 WASM 模块：{e}")))
}

fn is_wasm_binary(bytes: &[u8]) -> bool {
    bytes.len() >= 8 && &bytes[..4] == b"\0asm"
}

fn map_wasm_error(err: wasmtime::Error, timed_out: &AtomicBool, timeout: Duration) -> CoreError {
    if timed_out.load(Ordering::SeqCst) {
        CoreError::Other(format!("插件调用超时（{} 毫秒）", timeout.as_millis()))
    } else {
        CoreError::Other(format!("插件执行出错：{err}"))
    }
}

fn call_guest(
    store: &mut Store<HostState>,
    instance: &Instance,
    method: &str,
    params_json: &str,
    limits: &RuntimeLimits,
    timed_out: &AtomicBool,
) -> Result<String, CoreError> {
    let map = |err: wasmtime::Error| map_wasm_error(err, timed_out, limits.timeout);

    let memory = instance.get_memory(&mut *store, "memory").ok_or_else(|| {
        CoreError::Other("插件缺少必需的导出：memory".into())
    })?;
    let alloc = instance
        .get_typed_func::<i32, i32>(&mut *store, "alloc")
        .map_err(|e| CoreError::Other(format!("插件缺少有效的 alloc 导出：{e}")))?;
    let free = instance
        .get_typed_func::<(i32, i32), ()>(&mut *store, "free")
        .map_err(|e| CoreError::Other(format!("插件缺少有效的 free 导出：{e}")))?;
    let call = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&mut *store, "tuneunseal_call")
        .map_err(|e| CoreError::Other(format!("插件缺少有效的 tuneunseal_call 导出：{e}")))?;

    let method_bytes = method.as_bytes();
    let params_bytes = params_json.as_bytes();
    let method_ptr = guest_alloc(store, &alloc, &memory, method_bytes.len(), &map)?;
    memory
        .write(&mut *store, method_ptr as usize, method_bytes)
        .map_err(|e| CoreError::Other(format!("写入方法名失败：{e}")))?;
    let params_ptr = guest_alloc(store, &alloc, &memory, params_bytes.len(), &map)?;
    memory
        .write(&mut *store, params_ptr as usize, params_bytes)
        .map_err(|e| CoreError::Other(format!("写入调用参数失败：{e}")))?;

    let result = call
        .call(
            &mut *store,
            (
                method_ptr,
                method_bytes.len() as i32,
                params_ptr,
                params_bytes.len() as i32,
            ),
        )
        .map_err(&map);

    // Best-effort cleanup of input buffers; the store is dropped right after.
    let _ = free.call(&mut *store, (method_ptr, method_bytes.len() as i32));
    let _ = free.call(&mut *store, (params_ptr, params_bytes.len() as i32));

    let ret_ptr = result?;
    if ret_ptr <= 0 {
        return Err(CoreError::Other(
            "插件未返回结果（tuneunseal_call 返回空指针）".into(),
        ));
    }
    let ret_start = ret_ptr as usize;
    let data_size = memory.data_size(&*store);
    if ret_start
        .checked_add(4)
        .map_or(true, |end| end > data_size)
    {
        return Err(CoreError::Other("插件返回结果指针越界".into()));
    }
    let mut len_bytes = [0u8; 4];
    memory
        .read(&*store, ret_start, &mut len_bytes)
        .map_err(|e| CoreError::Other(format!("读取返回结果长度失败：{e}")))?;
    let len = u32::from_le_bytes(len_bytes) as usize;
    if len > limits.max_result_bytes {
        return Err(CoreError::Other(format!(
            "插件返回结果超过大小上限（{} 字节）",
            limits.max_result_bytes
        )));
    }
    let end = ret_start
        .checked_add(4)
        .and_then(|v| v.checked_add(len))
        .ok_or_else(|| CoreError::Other("插件返回结果长度无效".into()))?;
    if end > data_size {
        return Err(CoreError::Other("插件返回结果缓冲区越界".into()));
    }
    let mut out = vec![0u8; len];
    memory
        .read(&*store, ret_start + 4, &mut out)
        .map_err(|e| CoreError::Other(format!("读取返回结果失败：{e}")))?;
    let _ = free.call(&mut *store, (ret_ptr, (4 + len) as i32));

    String::from_utf8(out)
        .map_err(|_| CoreError::Other("插件返回结果不是有效的 UTF-8".into()))
}

fn guest_alloc(
    store: &mut Store<HostState>,
    alloc: &TypedFunc<i32, i32>,
    memory: &Memory,
    len: usize,
    map: &impl Fn(wasmtime::Error) -> CoreError,
) -> Result<i32, CoreError> {
    if len > i32::MAX as usize {
        return Err(CoreError::Other("插件调用参数过大".into()));
    }
    let ptr = alloc.call(&mut *store, len as i32).map_err(map)?;
    if ptr <= 0 {
        return Err(CoreError::Other("插件内存分配失败（alloc 返回空指针）".into()));
    }
    let start = ptr as usize;
    let data_size = memory.data_size(&*store);
    if start.checked_add(len).map_or(true, |end| end > data_size) {
        return Err(CoreError::Other("插件内存分配越界".into()));
    }
    Ok(ptr)
}

fn read_guest_bytes(
    caller: &mut Caller<'_, HostState>,
    what: &str,
    ptr: i32,
    len: i32,
    max_len: usize,
) -> Result<Vec<u8>, wasmtime::Error> {
    if ptr < 0 || len < 0 {
        return Err(wasmtime::Error::msg(format!("{what} 指针或长度无效")));
    }
    let len = len as usize;
    if len > max_len {
        return Err(wasmtime::Error::msg(format!(
            "{what} 数据超过大小上限（{max_len} 字节）"
        )));
    }
    let memory = caller
        .get_export("memory")
        .and_then(|e| e.into_memory())
        .ok_or_else(|| wasmtime::Error::msg(format!("{what} 失败：插件缺少 memory 导出")))?;
    let start = ptr as usize;
    let data_size = memory.data_size(&*caller);
    if start
        .checked_add(len)
        .map_or(true, |end| end > data_size)
    {
        return Err(wasmtime::Error::msg(format!("{what} 指针越界")));
    }
    Ok(memory.data(&*caller)[start..start + len].to_vec())
}

/// Allocate a guest buffer via the guest's `alloc` export and write a
/// length-prefixed JSON payload into it. Returns the pointer.
fn write_guest_result(
    caller: &mut Caller<'_, HostState>,
    out: &[u8],
    max_len: usize,
) -> Result<i32, wasmtime::Error> {
    if out.len() > max_len || out.len() > i32::MAX as usize - 4 {
        return Err(wasmtime::Error::msg("宿主结果超过插件可接收的大小上限"));
    }
    let memory = caller
        .get_export("memory")
        .and_then(|e| e.into_memory())
        .ok_or_else(|| wasmtime::Error::msg("插件缺少 memory 导出"))?;
    let alloc = caller
        .get_export("alloc")
        .and_then(|e| e.into_func())
        .ok_or_else(|| wasmtime::Error::msg("插件缺少 alloc 导出"))?;
    let alloc = alloc
        .typed::<i32, i32>(&*caller)
        .map_err(|e| wasmtime::Error::msg(format!("插件 alloc 导出签名无效：{e}")))?;
    let total = out.len() + 4;
    let ptr = alloc
        .call(&mut *caller, total as i32)
        .map_err(|e| wasmtime::Error::msg(format!("插件内存分配失败：{e}")))?;
    if ptr <= 0 {
        return Err(wasmtime::Error::msg("插件内存分配失败（alloc 返回空指针）"));
    }
    let start = ptr as usize;
    let data_size = memory.data_size(&*caller);
    if start
        .checked_add(total)
        .map_or(true, |end| end > data_size)
    {
        return Err(wasmtime::Error::msg("插件分配的结果缓冲区越界"));
    }
    memory
        .write(&mut *caller, start, &(out.len() as u32).to_le_bytes())
        .map_err(|e| wasmtime::Error::msg(format!("写入结果长度失败：{e}")))?;
    memory
        .write(&mut *caller, start + 4, out)
        .map_err(|e| wasmtime::Error::msg(format!("写入结果失败：{e}")))?;
    Ok(ptr)
}

fn host_http_request(
    mut caller: Caller<'_, HostState>,
    req_ptr: i32,
    req_len: i32,
) -> Result<i32, wasmtime::Error> {
    let max_len = {
        let state = caller.data();
        MAX_HTTP_REQUEST_JSON
            .saturating_add(state.http.max_request_body_bytes)
            .min(2 * 1024 * 1024)
    };
    let bytes = read_guest_bytes(&mut caller, "http_request", req_ptr, req_len, max_len)?;
    let req_json = String::from_utf8_lossy(&bytes).to_string();
    let envelope = {
        let state = caller.data();
        let grants = state.current_grants();
        http_request_envelope_authorized(
            &state.http,
            &state.manifest,
            &grants,
            state.prompt.as_ref(),
            state.audit.as_ref(),
            &req_json,
        )
    };
    if let Some(audit) = caller.data().audit.clone() {
        if let Some(error) = envelope.get("error") {
            if error.get("code").and_then(|v| v.as_str()) == Some("blocked_address") {
                let plugin_id = caller.data().manifest.id.clone();
                let message = error
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("blocked address");
                audit.record(
                    AuditEntry::new(plugin_id, "http", "blocked", "blocked")
                        .with_detail(message),
                );
            }
        }
    }
    let out = serde_json::to_vec(&envelope)
        .map_err(|e| wasmtime::Error::msg(format!("序列化 HTTP 响应失败：{e}")))?;
    // Responses (body up to 4MB) may be JSON-escaped; allow up to 32MB in the
    // guest heap, still bounded by the store's memory limit.
    write_guest_result(&mut caller, &out, 32 * 1024 * 1024)
}

fn write_json_envelope(
    caller: &mut Caller<'_, HostState>,
    envelope: &Value,
) -> Result<i32, wasmtime::Error> {
    let out = serde_json::to_vec(envelope)
        .map_err(|e| wasmtime::Error::msg(format!("序列化宿主响应失败：{e}")))?;
    write_guest_result(caller, &out, 32 * 1024 * 1024)
}

fn host_config_get(
    mut caller: Caller<'_, HostState>,
    _ptr: i32,
    _len: i32,
) -> Result<i32, wasmtime::Error> {
    let (config, secret_keys) = {
        let state = caller.data();
        match &state.data_dir {
            Some(dir) => {
                let store = PluginConfigStore::new(dir);
                let config = store.effective_values(&state.manifest);
                let keys = store.secret_keys(&state.manifest.id);
                (config, keys)
            }
            None => (Default::default(), Vec::new()),
        }
    };
    if let Some(audit) = caller.data().audit.clone() {
        let plugin_id = caller.data().manifest.id.clone();
        audit.record(AuditEntry::new(plugin_id, "config_get", "config", "ok"));
    }
    write_json_envelope(
        &mut caller,
        &json!({ "ok": true, "data": { "config": config, "secret_keys": secret_keys } }),
    )
}

fn host_secret_get(
    mut caller: Caller<'_, HostState>,
    ptr: i32,
    len: i32,
) -> Result<i32, wasmtime::Error> {
    let bytes = read_guest_bytes(&mut caller, "secret_get", ptr, len, MAX_CONFIG_JSON)?;
    let request: Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(e) => {
            return write_json_envelope(
                &mut caller,
                &json!({ "ok": false, "error": { "code": "invalid_request", "message": format!("secret_get 请求格式无效：{e}") } }),
            );
        }
    };
    let key = match request.get("key").and_then(|v| v.as_str()) {
        Some(key) if !key.is_empty() => key.to_string(),
        _ => {
            return write_json_envelope(
                &mut caller,
                &json!({ "ok": false, "error": { "code": "invalid_request", "message": "secret_get 请求缺少字符串字段 key" } }),
            );
        }
    };
    let declared_secret = {
        let state = caller.data();
        state
            .manifest
            .ui
            .as_ref()
            .and_then(|ui| ui.config.as_ref())
            .and_then(|schema| schema.properties.get(&key))
            .map(|field| field.kind == ConfigFieldKind::Secret)
            .unwrap_or(false)
    };
    if !declared_secret {
        if let Some(audit) = caller.data().audit.clone() {
            let plugin_id = caller.data().manifest.id.clone();
            audit.record(
                AuditEntry::new(plugin_id, "secret_get", &key, "deny")
                    .with_detail("not a declared secret field"),
            );
        }
        return write_json_envelope(
            &mut caller,
            &json!({
                "ok": false,
                "error": {
                    "code": "permission_denied",
                    "message": format!("配置项 {key} 不是插件清单中声明的 secret 字段")
                }
            }),
        );
    }
    let value = {
        let state = caller.data();
        state
            .data_dir
            .as_ref()
            .and_then(|dir| PluginConfigStore::new(dir).get_secret(&state.manifest.id, &key))
    };
    if let Some(audit) = caller.data().audit.clone() {
        let plugin_id = caller.data().manifest.id.clone();
        audit.record(AuditEntry::new(
            plugin_id,
            "secret_get",
            &key,
            if value.is_some() { "ok" } else { "missing" },
        ));
    }
    write_json_envelope(
        &mut caller,
        &json!({ "ok": true, "data": { "value": value } }),
    )
}

fn host_file_request(
    mut caller: Caller<'_, HostState>,
    ptr: i32,
    len: i32,
) -> Result<i32, wasmtime::Error> {
    let bytes = read_guest_bytes(&mut caller, "file_request", ptr, len, MAX_FILE_REQUEST_JSON)?;
    let req_json = String::from_utf8_lossy(&bytes).to_string();
    let envelope = {
        let state = caller.data();
        let grants = state.current_grants();
        file_request_envelope(
            &state.manifest,
            &grants,
            state.prompt.as_ref(),
            state.audit.as_ref(),
            &req_json,
        )
    };
    let out = serde_json::to_vec(&envelope)
        .map_err(|e| wasmtime::Error::msg(format!("序列化文件响应失败：{e}")))?;
    write_guest_result(&mut caller, &out, 32 * 1024 * 1024)
}

fn host_log(
    mut caller: Caller<'_, HostState>,
    level: i32,
    ptr: i32,
    len: i32,
) -> Result<(), wasmtime::Error> {
    let bytes = read_guest_bytes(&mut caller, "log", ptr, len, MAX_LOG_MESSAGE_BYTES)?;
    let level_name = match level {
        0 => "debug",
        1 => "info",
        2 => "warn",
        3 => "error",
        _ => "log",
    };
    let text = String::from_utf8_lossy(&bytes);
    let line = format!("[{level_name}] {text}");
    let state = caller.data_mut();
    if !state.log_truncated
        && (state.logs.len() >= state.max_log_entries
            || state.log_bytes.saturating_add(line.len()) > state.max_log_bytes)
    {
        state.log_truncated = true;
        state.logs.push("(日志过多，已截断)".to_string());
    }
    if !state.log_truncated {
        state.log_bytes += line.len();
        state.logs.push(line);
    }
    Ok(())
}
