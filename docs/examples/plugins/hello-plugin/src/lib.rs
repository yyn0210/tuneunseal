//! Harmless TuneUnseal plugin host v2 example.
//!
//! Demonstrates the v2 ABI: `alloc`/`free`/`tuneunseal_call`, the `config_get`
//! host import, and returning length-prefixed JSON envelopes. It declares no
//! network or file permissions and never calls `http_request`/`file_request`.

mod alloc;

#[link(wasm_import_module = "tuneunseal")]
extern "C" {
    fn config_get(ptr: i32, len: i32) -> i32;
}

#[no_mangle]
pub extern "C" fn alloc(size: i32) -> i32 {
    if size <= 0 {
        return 0;
    }
    alloc::alloc_bytes(size as usize) as i32
}

fn read_buffer(ptr: i32) -> Option<String> {
    if ptr <= 0 {
        return None;
    }
    let len = unsafe { std::ptr::read_unaligned(ptr as *const u32) } as usize;
    if len > 8 * 1024 * 1024 {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts((ptr as *const u8).add(4), len) };
    Some(String::from_utf8_lossy(bytes).into_owned())
}

fn write_buffer(text: &str) -> i32 {
    let bytes = text.as_bytes();
    let total = 4 + bytes.len();
    let ptr = alloc(total as i32);
    if ptr == 0 {
        return 0;
    }
    unsafe {
        std::ptr::write_unaligned(ptr as *mut u32, bytes.len() as u32);
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), (ptr as *mut u8).add(4), bytes.len());
    }
    ptr
}

/// Extract a JSON string field from a flat object / nested config object.
fn json_string(source: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let mut rest = source;
    while let Some(pos) = rest.find(&needle) {
        rest = &rest[pos + needle.len()..];
        let trimmed = rest.trim_start();
        let Some(after_colon) = trimmed.strip_prefix(':') else {
            continue;
        };
        let value = after_colon.trim_start();
        let Some(mut chars) = value.strip_prefix('"') else {
            continue;
        };
        let mut out = String::new();
        while let Some(ch) = chars.chars().next() {
            chars = &chars[ch.len_utf8()..];
            match ch {
                '"' => return Some(out),
                '\\' => {
                    if let Some(next) = chars.chars().next() {
                        chars = &chars[next.len_utf8()..];
                        out.push(match next {
                            'n' => '\n',
                            't' => '\t',
                            'r' => '\r',
                            other => other,
                        });
                    }
                }
                other => out.push(other),
            }
        }
    }
    None
}

fn json_number(source: &str, key: &str) -> Option<f64> {
    let needle = format!("\"{}\"", key);
    let pos = source.find(&needle)?;
    let rest = &source[pos + needle.len()..];
    let after_colon = rest.trim_start().strip_prefix(':')?;
    let value = after_colon.trim_start();
    let end = value
        .find(|c: char| !(c.is_ascii_digit() || c == '-' || c == '+' || c == '.' || c == 'e' || c == 'E'))
        .unwrap_or(value.len());
    value[..end].parse().ok()
}

fn json_bool(source: &str, key: &str) -> Option<bool> {
    let needle = format!("\"{}\"", key);
    let pos = source.find(&needle)?;
    let rest = &source[pos + needle.len()..];
    let after_colon = rest.trim_start().strip_prefix(':')?;
    let value = after_colon.trim_start();
    if value.starts_with("true") {
        Some(true)
    } else if value.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn escape_json(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn build_greeting() -> String {
    let envelope = read_buffer(unsafe { config_get(0, 0) }).unwrap_or_default();
    let greeting = json_string(&envelope, "greeting").unwrap_or_else(|| "你好".to_string());
    let repeat = json_number(&envelope, "repeat").unwrap_or(1.0).clamp(1.0, 5.0) as usize;
    let loud = json_bool(&envelope, "loud").unwrap_or(false);
    let bracket = json_string(&envelope, "style").as_deref() == Some("bracket");
    let base = format!("{}，TuneUnseal 插件宿主工作正常。", greeting);
    let base = if loud { base.to_uppercase() } else { base };
    let base = if bracket { format!("[{}]", base) } else { base };
    std::iter::repeat(base)
        .take(repeat)
        .collect::<Vec<_>>()
        .join(" ")
}

fn success(data_json: &str) -> i32 {
    write_buffer(&format!("{{\"ok\":true,\"data\":{}}}", data_json))
}

fn failure(code: &str, message: &str) -> i32 {
    write_buffer(&format!(
        "{{\"ok\":false,\"error\":{{\"code\":\"{}\",\"message\":\"{}\"}}}}",
        escape_json(code),
        escape_json(message)
    ))
}

fn dispatch(method: &str) -> i32 {
    match method {
        "greet" => success(&format!(
            "{{\"message\":\"{}\"}}",
            escape_json(&build_greeting())
        )),
        "hello" | "cli.hello" => success(&format!("\"{}\"", escape_json(&build_greeting()))),
        _ => failure("not_found", "未知方法"),
    }
}

#[no_mangle]
pub extern "C" fn tuneunseal_call(
    method_ptr: i32,
    method_len: i32,
    _params_ptr: i32,
    _params_len: i32,
) -> i32 {
    if method_ptr <= 0 || method_len <= 0 || method_len > 128 {
        return failure("invalid_request", "方法名无效");
    }
    let bytes = unsafe { std::slice::from_raw_parts(method_ptr as *const u8, method_len as usize) };
    match std::str::from_utf8(bytes) {
        Ok(method) => dispatch(method),
        Err(_) => failure("invalid_request", "方法名不是合法 UTF-8"),
    }
}
