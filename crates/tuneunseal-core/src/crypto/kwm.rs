//! Kuwo KWM classic (v1) decryption.
//!
//! Header layout (per REQ-CRYPTO-007):
//! - `[0x00..0x10)` magic: `yeelion-kuwo-tme` or `yeelion-kuwo\0\0\0\0`
//! - `[0x10..0x14)` little-endian version (2 = KWM v2 requiring an external ekey)
//! - `[0x18..0x20)` little-endian u64 key, rendered as a decimal string
//! - `[0x400..)` encrypted audio, XOR-ed with a 32-byte mask
//!
//! KWM v2 needs an external ekey and is not supported; it returns a readable
//! `UnsupportedFormat` error instead of pretending to succeed.

use super::sniff::sniff_audio_ext;
use super::{CryptoError, CryptoMeta};

const HEADER_LEN: usize = 0x400;
const MAGIC_1: [u8; 16] = *b"yeelion-kuwo-tme";
const MAGIC_2: [u8; 16] = *b"yeelion-kuwo\0\0\0\0";
const PRE_DEFINED_KEY: &[u8; 32] = b"MoOtOiTvINGwd2E6n0E1i7L5t2IoOoNk";

fn trim_key(key_raw: &str) -> String {
    let bytes = key_raw.as_bytes();
    if bytes.is_empty() {
        return "0".repeat(32);
    }
    if bytes.len() >= 32 {
        return key_raw[..32].to_string();
    }
    // JS `padEnd(32, keyRaw)`: repeat the pattern cyclically.
    let mut out = String::with_capacity(32);
    for i in 0..32 {
        out.push(bytes[i % bytes.len()] as char);
    }
    out
}

pub fn decrypt(data: &[u8]) -> Result<(Vec<u8>, String, CryptoMeta), CryptoError> {
    if data.len() < 16 {
        return Err(CryptoError::Truncated(format!(
            "kwm: 文件过短（{} 字节），缺少 16 字节魔数",
            data.len()
        )));
    }
    let magic = &data[..16];
    if magic != &MAGIC_1[..] && magic != &MAGIC_2[..] {
        return Err(CryptoError::InvalidFormat {
            format: "kwm".into(),
            message: "魔数不匹配（期望 yeelion-kuwo-tme 或 yeelion-kuwo\\0\\0\\0\\0）".into(),
        });
    }
    if data.len() < HEADER_LEN {
        return Err(CryptoError::Truncated(format!(
            "kwm: 文件长度为 {} 字节，小于固定头部 0x400 字节",
            data.len()
        )));
    }

    // KWM v2 is identified by version 2 in the header; it requires an external
    // ekey that this library does not have.
    let version = u32::from_le_bytes(data[0x10..0x14].try_into().unwrap());
    if version == 2 {
        return Err(CryptoError::UnsupportedFormat(
            "kwm: 检测到 KWM v2，需要外部 ekey，暂不支持".into(),
        ));
    }

    let audio = &data[HEADER_LEN..];
    if audio.is_empty() {
        return Err(CryptoError::Truncated(
            "kwm: 0x400 字节头部之后没有音频数据".into(),
        ));
    }

    let key_u64 = u64::from_le_bytes(data[0x18..0x20].try_into().unwrap());
    let key_str = key_u64.to_string();
    let key_trim = trim_key(&key_str);
    let key_bytes = key_trim.as_bytes();
    let mut mask = [0u8; 32];
    for i in 0..32 {
        mask[i] = PRE_DEFINED_KEY[i] ^ key_bytes[i];
    }

    let mut plain = Vec::with_capacity(audio.len());
    for (i, &b) in audio.iter().enumerate() {
        plain.push(b ^ mask[i % 32]);
    }

    let sniff_head = &plain[..plain.len().min(64)];
    let format = sniff_audio_ext(sniff_head).ok_or_else(|| CryptoError::InvalidFormat {
        format: "kwm".into(),
        message: "解密后无法识别音频格式（密钥错误或文件损坏）".into(),
    })?;

    Ok((plain, format.to_string(), CryptoMeta::default()))
}
