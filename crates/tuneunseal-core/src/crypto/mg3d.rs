//! Migu MG3D (encrypted WAV) decryption.
//!
//! Per REQ-CRYPTO-008 a 32-byte candidate key consisting only of uppercase
//! hexadecimal ASCII (`0-9A-F`) is embedded at 32-byte aligned offsets
//! `0x20, 0x40, ..., 0x260`. Each candidate decrypts the first 0x100 bytes
//! with `wrapping_sub(key[i % 32])`; the first candidate whose result looks
//! like a RIFF/WAVE header with `fmt ` size 16/18/40 and printable chunk
//! names is used to `wrapping_sub` the whole file.

use super::{CryptoError, CryptoMeta};

const MIN_FILE_LEN: usize = 0x280;
const KEY_LEN: usize = 0x20;
const HEADER_PROBE_LEN: usize = 0x100;
const FIRST_KEY_OFFSET: usize = 0x20;
const LAST_KEY_OFFSET: usize = 0x260;

fn is_upper_hex(b: u8) -> bool {
    b.is_ascii_digit() || (b'A'..=b'F').contains(&b)
}

fn is_printable(b: u8) -> bool {
    (0x20..=0x7E).contains(&b)
}

fn wav_header_valid(header: &[u8; HEADER_PROBE_LEN]) -> bool {
    if &header[0..4] != b"RIFF" || &header[8..16] != b"WAVEfmt " {
        return false;
    }
    let fmt_size = u32::from_le_bytes(header[0x10..0x14].try_into().unwrap()) as usize;
    if !matches!(fmt_size, 16 | 18 | 40) {
        return false;
    }
    // Offset of the chunk right after `fmt ` (0x14 + fmt_size): its 4-byte
    // name must be printable ASCII.
    let first_off = 0x14 + fmt_size;
    if first_off + 4 > HEADER_PROBE_LEN {
        return false;
    }
    if !header[first_off..first_off + 4].iter().all(|&b| is_printable(b)) {
        return false;
    }
    // If the following chunk starts within the probe, its name must also be
    // printable ASCII. Next offset = first_off + 8 + read_u32_le(first_off+4).
    let skip = u32::from_le_bytes(
        header[first_off + 4..first_off + 8]
            .try_into()
            .unwrap(),
    ) as u64;
    let second_off = first_off as u64 + 8 + skip;
    if second_off <= HEADER_PROBE_LEN as u64 {
        let second_off = second_off as usize;
        if second_off + 4 > HEADER_PROBE_LEN {
            return false;
        }
        if !header[second_off..second_off + 4]
            .iter()
            .all(|&b| is_printable(b))
        {
            return false;
        }
    }
    true
}

pub fn decrypt(data: &[u8]) -> Result<(Vec<u8>, String, CryptoMeta), CryptoError> {
    if data.len() < MIN_FILE_LEN {
        return Err(CryptoError::Truncated(format!(
            "mg3d: 文件长度为 {} 字节，小于最小长度 0x280 字节",
            data.len()
        )));
    }

    let mut key: Option<[u8; KEY_LEN]> = None;
    let mut offset = FIRST_KEY_OFFSET;
    while offset <= LAST_KEY_OFFSET {
        let candidate = &data[offset..offset + KEY_LEN];
        if candidate.iter().all(|&b| is_upper_hex(b)) {
            let mut probe = [0u8; HEADER_PROBE_LEN];
            for (i, b) in probe.iter_mut().enumerate() {
                *b = data[i].wrapping_sub(candidate[i % KEY_LEN]);
            }
            if wav_header_valid(&probe) {
                key = Some(candidate.try_into().unwrap());
                break;
            }
        }
        offset += KEY_LEN;
    }

    let key = key.ok_or_else(|| {
        CryptoError::KeyNotFound("mg3d: 未找到满足 WAV 头约束的大写十六进制密钥".into())
    })?;

    let mut plain = Vec::with_capacity(data.len());
    for (i, &b) in data.iter().enumerate() {
        plain.push(b.wrapping_sub(key[i % KEY_LEN]));
    }

    // Re-confirm the decrypted plaintext header is RIFF....WAVE.
    if plain.len() < 12 || &plain[0..4] != b"RIFF" || &plain[8..12] != b"WAVE" {
        return Err(CryptoError::InvalidFormat {
            format: "mg3d".into(),
            message: "解密后明文头不是 RIFF....WAVE".into(),
        });
    }

    Ok((plain, "wav".to_string(), CryptoMeta::default()))
}
