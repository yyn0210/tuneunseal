//! QQ Music QMC v1 (static key) and QMC v2 (footer key) decryption.
//!
//! Algorithm reference: `unlock-music/cli` (MIT) `algo/qmc/{cipher_static,
//! cipher_map,cipher_rc4,key_derive,qmc}.go`, with the key-derivation TEA
//! taken from `golang.org/x/crypto/tea` (32 rounds, big-endian words) and the
//! CBC-like wrapper from `decryptTencentTea` in `key_derive.go`.

use super::sniff::sniff_audio_ext;
use super::{CryptoError, CryptoMeta};

// ---------------------------------------------------------------- static v1

const STATIC_CIPHER_BOX: [u8; 256] = [
    0x77, 0x48, 0x32, 0x73, 0xDE, 0xF2, 0xC0, 0xC8, 0x95, 0xEC, 0x30, 0xB2, 0x51, 0xC3, 0xE1, 0xA0,
    0x9E, 0xE6, 0x9D, 0xCF, 0xFA, 0x7F, 0x14, 0xD1, 0xCE, 0xB8, 0xDC, 0xC3, 0x4A, 0x67, 0x93, 0xD6,
    0x28, 0xC2, 0x91, 0x70, 0xCA, 0x8D, 0xA2, 0xA4, 0xF0, 0x08, 0x61, 0x90, 0x7E, 0x6F, 0xA2, 0xE0,
    0xEB, 0xAE, 0x3E, 0xB6, 0x67, 0xC7, 0x92, 0xF4, 0x91, 0xB5, 0xF6, 0x6C, 0x5E, 0x84, 0x40, 0xF7,
    0xF3, 0x1B, 0x02, 0x7F, 0xD5, 0xAB, 0x41, 0x89, 0x28, 0xF4, 0x25, 0xCC, 0x52, 0x11, 0xAD, 0x43,
    0x68, 0xA6, 0x41, 0x8B, 0x84, 0xB5, 0xFF, 0x2C, 0x92, 0x4A, 0x26, 0xD8, 0x47, 0x6A, 0x7C, 0x95,
    0x61, 0xCC, 0xE6, 0xCB, 0xBB, 0x3F, 0x47, 0x58, 0x89, 0x75, 0xC3, 0x75, 0xA1, 0xD9, 0xAF, 0xCC,
    0x08, 0x73, 0x17, 0xDC, 0xAA, 0x9A, 0xA2, 0x16, 0x41, 0xD8, 0xA2, 0x06, 0xC6, 0x8B, 0xFC, 0x66,
    0x34, 0x9F, 0xCF, 0x18, 0x23, 0xA0, 0x0A, 0x74, 0xE7, 0x2B, 0x27, 0x70, 0x92, 0xE9, 0xAF, 0x37,
    0xE6, 0x8C, 0xA7, 0xBC, 0x62, 0x65, 0x9C, 0xC2, 0x08, 0xC9, 0x88, 0xB3, 0xF3, 0x43, 0xAC, 0x74,
    0x2C, 0x0F, 0xD4, 0xAF, 0xA1, 0xC3, 0x01, 0x64, 0x95, 0x4E, 0x48, 0x9F, 0xF4, 0x35, 0x78, 0x95,
    0x7A, 0x39, 0xD6, 0x6A, 0xA0, 0x6D, 0x40, 0xE8, 0x4F, 0xA8, 0xEF, 0x11, 0x1D, 0xF3, 0x1B, 0x3F,
    0x3F, 0x07, 0xDD, 0x6F, 0x5B, 0x19, 0x30, 0x19, 0xFB, 0xEF, 0x0E, 0x37, 0xF0, 0x0E, 0xCD, 0x16,
    0x49, 0xFE, 0x53, 0x47, 0x13, 0x1A, 0xBD, 0xA4, 0xF1, 0x40, 0x19, 0x60, 0x0E, 0xED, 0x68, 0x09,
    0x06, 0x5F, 0x4D, 0xCF, 0x3D, 0x1A, 0xFE, 0x20, 0x77, 0xE4, 0xD9, 0xDA, 0xF9, 0xA4, 0x2B, 0x76,
    0x1C, 0x71, 0xDB, 0x00, 0xBC, 0xFD, 0x0C, 0x6C, 0xA5, 0x47, 0xF7, 0xF6, 0x00, 0x79, 0x4A, 0x11,
];

fn static_mask(offset: usize) -> u8 {
    let off = if offset > 0x7FFF { offset % 0x7FFF } else { offset };
    let idx = (((off as u64) * (off as u64) + 27) & 0xFF) as usize;
    STATIC_CIPHER_BOX[idx]
}

// ---------------------------------------------------------------- map v2

fn map_mask(key: &[u8], offset: usize) -> u8 {
    let off = if offset > 0x7FFF { offset % 0x7FFF } else { offset };
    let idx = (((off as u64) * (off as u64) + 71214) % key.len() as u64) as usize;
    let value = key[idx];
    let r = (((idx & 0x7) + 4) % 8) as u32;
    // Faithful to the reference `rotate`: `(value << r) | (value >> r)` on u8.
    let left = value.wrapping_shl(r);
    let right = value >> r;
    left | right
}

// ---------------------------------------------------------------- rc4 v2

const RC4_SEGMENT_SIZE: usize = 5120;
const RC4_FIRST_SEGMENT_SIZE: usize = 128;

struct Rc4Cipher {
    key: Vec<u8>,
    box0: Vec<u8>,
    hash: u32,
    n: usize,
}

impl Rc4Cipher {
    fn new(key: Vec<u8>) -> Self {
        let n = key.len();
        let mut box0: Vec<u8> = (0..n).map(|i| i as u8).collect();
        let mut j: usize = 0;
        for i in 0..n {
            j = (j + box0[i] as usize + key[i % n] as usize) % n;
            box0.swap(i, j);
        }
        // getHashBase: product of non-zero key bytes until wrap-around.
        let mut hash: u32 = 1;
        for &kb in key.iter() {
            let v = kb as u32;
            if v == 0 {
                continue;
            }
            let next = hash.wrapping_mul(v);
            if next == 0 || next <= hash {
                break;
            }
            hash = next;
        }
        Rc4Cipher { key, box0, hash, n }
    }

    fn get_segment_skip(&self, id: usize) -> i64 {
        let seed = self.key[id % self.n] as u64;
        let denom = ((id as u64) + 1).wrapping_mul(seed);
        let v = (self.hash as f64) / (denom as f64) * 100.0;
        let idx = v as i64; // saturating cast (reference Rust behaviour)
        idx % (self.n as i64)
    }

    fn enc_first_segment(&self, buf: &mut [u8], offset: usize) {
        for (i, b) in buf.iter_mut().enumerate() {
            let skip = self.get_segment_skip(offset + i);
            let idx = skip.rem_euclid(self.n as i64) as usize;
            *b ^= self.key[idx];
        }
    }

    fn enc_a_segment(&self, buf: &mut [u8], offset: usize) {
        let n = self.n;
        let mut box_ = self.box0.clone();
        let mut j: usize = 0;
        let mut k: usize = 0;
        let skip_len =
            (offset % RC4_SEGMENT_SIZE) as i64 + self.get_segment_skip(offset / RC4_SEGMENT_SIZE);
        let mut i: i64 = -skip_len;
        while i < buf.len() as i64 {
            j = (j + 1) % n;
            k = (box_[j] as usize + k) % n;
            box_.swap(j, k);
            if i >= 0 {
                let idx = (box_[j] as usize + box_[k] as usize) % n;
                buf[i as usize] ^= box_[idx];
            }
            i += 1;
        }
    }

    fn decrypt(&mut self, buf: &mut [u8], offset: usize) {
        let mut to_process = buf.len();
        let mut processed = 0usize;
        let mut off = offset;

        if off < RC4_FIRST_SEGMENT_SIZE {
            let block_size = to_process.min(RC4_FIRST_SEGMENT_SIZE - off);
            self.enc_first_segment(&mut buf[..block_size], off);
            off += block_size;
            to_process -= block_size;
            processed += block_size;
            if to_process == 0 {
                return;
            }
        }

        if off % RC4_SEGMENT_SIZE != 0 {
            let block_size = to_process.min(RC4_SEGMENT_SIZE - off % RC4_SEGMENT_SIZE);
            self.enc_a_segment(&mut buf[processed..processed + block_size], off);
            off += block_size;
            to_process -= block_size;
            processed += block_size;
            if to_process == 0 {
                return;
            }
        }

        while to_process > RC4_SEGMENT_SIZE {
            self.enc_a_segment(&mut buf[processed..processed + RC4_SEGMENT_SIZE], off);
            off += RC4_SEGMENT_SIZE;
            to_process -= RC4_SEGMENT_SIZE;
            processed += RC4_SEGMENT_SIZE;
        }

        if to_process > 0 {
            self.enc_a_segment(&mut buf[processed..], off);
        }
    }
}

// ---------------------------------------------------------------- cipher enum

enum QmcCipher {
    Static,
    Map(Vec<u8>),
    Rc4(Rc4Cipher),
}

impl QmcCipher {
    fn from_key(key: Vec<u8>) -> Self {
        if key.len() > 300 {
            QmcCipher::Rc4(Rc4Cipher::new(key))
        } else if !key.is_empty() {
            QmcCipher::Map(key)
        } else {
            QmcCipher::Static
        }
    }

    fn decrypt(&mut self, buf: &mut [u8], offset: usize) {
        match self {
            QmcCipher::Static => {
                for (i, b) in buf.iter_mut().enumerate() {
                    *b ^= static_mask(offset + i);
                }
            }
            QmcCipher::Map(key) => {
                for (i, b) in buf.iter_mut().enumerate() {
                    *b ^= map_mask(key, offset + i);
                }
            }
            QmcCipher::Rc4(c) => c.decrypt(buf, offset),
        }
    }
}

// ---------------------------------------------------------------- base64

fn b64_val(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Standard base64 decoding (strict padding, CR/LF ignored like Go's StdEncoding).
fn base64_decode(input: &[u8]) -> Result<Vec<u8>, String> {
    let cleaned: Vec<u8> = input
        .iter()
        .copied()
        .filter(|b| !matches!(b, b'\r' | b'\n'))
        .collect();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    if cleaned.len() % 4 != 0 {
        return Err("base64 长度不是 4 的倍数".into());
    }
    let mut out = Vec::with_capacity(cleaned.len() / 4 * 3);
    let chunks = cleaned.len() / 4;
    for (ci, chunk) in cleaned.chunks_exact(4).enumerate() {
        let last = ci + 1 == chunks;
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';
        if (pad2 || pad3) && !last {
            return Err("base64 填充位置非法".into());
        }
        if pad2 && !pad3 {
            return Err("base64 填充长度非法".into());
        }
        let a = b64_val(chunk[0]).ok_or_else(|| "base64 含非法字符".to_string())?;
        let b = b64_val(chunk[1]).ok_or_else(|| "base64 含非法字符".to_string())?;
        if pad2 {
            out.push((a << 2) | (b >> 4));
        } else {
            let c = b64_val(chunk[2]).ok_or_else(|| "base64 含非法字符".to_string())?;
            out.push((a << 2) | (b >> 4));
            out.push((b << 4) | (c >> 2));
            if pad3 {
                // 2 output bytes
            } else {
                let d = b64_val(chunk[3]).ok_or_else(|| "base64 含非法字符".to_string())?;
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- Tencent TEA

const TEA_DELTA: u32 = 0x9E37_79B9;
/// `tea.NewCipherWithRounds(key, 32)` executes `rounds/2` = 16 iterations,
/// each doing two TEA half-rounds.
const TEA_ITERATIONS: u32 = 16;

fn parse_tea_key(key: &[u8; 16]) -> [u32; 4] {
    [
        u32::from_be_bytes([key[0], key[1], key[2], key[3]]),
        u32::from_be_bytes([key[4], key[5], key[6], key[7]]),
        u32::from_be_bytes([key[8], key[9], key[10], key[11]]),
        u32::from_be_bytes([key[12], key[13], key[14], key[15]]),
    ]
}

fn tea_decrypt_block(block: &mut [u8; 8], key: &[u32; 4]) {
    let mut v0 = u32::from_be_bytes([block[0], block[1], block[2], block[3]]);
    let mut v1 = u32::from_be_bytes([block[4], block[5], block[6], block[7]]);
    let mut sum = TEA_DELTA.wrapping_mul(TEA_ITERATIONS);
    for _ in 0..TEA_ITERATIONS {
        v1 = v1.wrapping_sub(
            ((v0 << 4).wrapping_add(key[2]))
                ^ (v0.wrapping_add(sum))
                ^ ((v0 >> 5).wrapping_add(key[3])),
        );
        v0 = v0.wrapping_sub(
            ((v1 << 4).wrapping_add(key[0]))
                ^ (v1.wrapping_add(sum))
                ^ ((v1 >> 5).wrapping_add(key[1])),
        );
        sum = sum.wrapping_sub(TEA_DELTA);
    }
    block[0..4].copy_from_slice(&v0.to_be_bytes());
    block[4..8].copy_from_slice(&v1.to_be_bytes());
}

fn qmc_crypt_block(
    input: &[u8],
    in_pos: &mut usize,
    dest_buf: &mut [u8; 8],
    key: &[u32; 4],
    iv_prev: &mut [u8; 8],
    iv_cur: &mut [u8; 8],
    dest_idx: &mut usize,
) -> Result<(), String> {
    *iv_prev = *iv_cur;
    if *in_pos + 8 > input.len() {
        return Err("inBuf size too small".into());
    }
    iv_cur.copy_from_slice(&input[*in_pos..*in_pos + 8]);
    for j in 0..8 {
        dest_buf[j] ^= input[*in_pos + j];
    }
    tea_decrypt_block(dest_buf, key);
    *in_pos += 8;
    *dest_idx = 0;
    Ok(())
}

/// Port of `decryptTencentTea` from unlock-music/cli `algo/qmc/key_derive.go`.
fn decrypt_tencent_tea(input: &[u8], key: &[u8; 16]) -> Result<Vec<u8>, String> {
    const SALT_LEN: usize = 2;
    const ZERO_LEN: usize = 7;
    if input.len() % 8 != 0 {
        return Err("inBuf size not a multiple of the block size".into());
    }
    if input.len() < 16 {
        return Err("inBuf size too small".into());
    }
    let k = parse_tea_key(key);

    let mut dest_buf = [0u8; 8];
    dest_buf.copy_from_slice(&input[..8]);
    tea_decrypt_block(&mut dest_buf, &k);
    let pad_len = (dest_buf[0] & 0x7) as usize;
    if input.len() < 1 + pad_len + SALT_LEN + ZERO_LEN {
        return Err("inBuf size too small".into());
    }
    let out_len = input.len() - 1 - pad_len - SALT_LEN - ZERO_LEN;
    let mut out = vec![0u8; out_len];

    let mut iv_prev = [0u8; 8];
    let mut iv_cur = [0u8; 8];
    iv_cur.copy_from_slice(&input[..8]);
    let mut in_pos = 8usize;
    let mut dest_idx = 1 + pad_len;

    let mut i = 1usize;
    while i <= SALT_LEN {
        if dest_idx < 8 {
            dest_idx += 1;
            i += 1;
        } else if dest_idx == 8 {
            qmc_crypt_block(
                input, &mut in_pos, &mut dest_buf, &k, &mut iv_prev, &mut iv_cur, &mut dest_idx,
            )?;
        } else {
            return Err("inBuf size too small".into());
        }
    }

    let mut out_pos = 0usize;
    while out_pos < out_len {
        if dest_idx < 8 {
            out[out_pos] = dest_buf[dest_idx] ^ iv_prev[dest_idx];
            dest_idx += 1;
            out_pos += 1;
        } else if dest_idx == 8 {
            qmc_crypt_block(
                input, &mut in_pos, &mut dest_buf, &k, &mut iv_prev, &mut iv_cur, &mut dest_idx,
            )?;
        } else {
            return Err("inBuf size too small".into());
        }
    }

    // Faithful to the reference zero check: the 7 trailing "zero" bytes are
    // validated at the current destination index only (Go does not advance
    // `destIdx` inside its zero-check loop).
    if dest_idx >= 8 {
        return Err("zero check failed".into());
    }
    if dest_buf[dest_idx] != iv_prev[dest_idx] {
        return Err("zero check failed".into());
    }

    Ok(out)
}

// ---------------------------------------------------------------- key derivation

const RAW_KEY_PREFIX_V2: &[u8] = b"QQMusic EncV2,Key:";
const DERIVE_V2_KEY1: [u8; 16] = [
    0x33, 0x38, 0x36, 0x5A, 0x4A, 0x59, 0x21, 0x40, 0x23, 0x2A, 0x24, 0x25, 0x5E, 0x26, 0x29, 0x28,
];
const DERIVE_V2_KEY2: [u8; 16] = [
    0x2A, 0x2A, 0x23, 0x21, 0x28, 0x23, 0x24, 0x25, 0x26, 0x5E, 0x61, 0x31, 0x63, 0x5A, 0x2C, 0x54,
];

fn simple_make_key(salt: u8, length: usize) -> Vec<u8> {
    (0..length)
        .map(|i| {
            let tmp = (salt as f64 + (i as f64) * 0.1).tan();
            (tmp.abs() * 100.0) as u8
        })
        .collect()
}

fn derive_key_v1(raw_key_dec: &[u8]) -> Result<Vec<u8>, String> {
    if raw_key_dec.len() < 16 {
        return Err("qmc: key length is too short".into());
    }
    let simple_key = simple_make_key(106, 8);
    let mut tea_key = [0u8; 16];
    for i in 0..8 {
        tea_key[i << 1] = simple_key[i];
        tea_key[i << 1 | 1] = raw_key_dec[i];
    }
    let rs = decrypt_tencent_tea(&raw_key_dec[8..], &tea_key)?;
    let mut out = Vec::with_capacity(8 + rs.len());
    out.extend_from_slice(&raw_key_dec[..8]);
    out.extend_from_slice(&rs);
    Ok(out)
}

fn derive_key_v2(raw: &[u8]) -> Result<Vec<u8>, String> {
    let buf = decrypt_tencent_tea(raw, &DERIVE_V2_KEY1)?;
    let buf = decrypt_tencent_tea(&buf, &DERIVE_V2_KEY2)?;
    base64_decode(&buf)
}

fn derive_key(raw_key: &[u8]) -> Result<Vec<u8>, String> {
    let mut raw_key_dec = base64_decode(raw_key)?;
    if raw_key_dec.starts_with(RAW_KEY_PREFIX_V2) {
        raw_key_dec = derive_key_v2(&raw_key_dec[RAW_KEY_PREFIX_V2.len()..])
            .map_err(|e| format!("deriveKeyV2 failed: {e}"))?;
    }
    derive_key_v1(&raw_key_dec)
}

// ---------------------------------------------------------------- footer

enum Footer {
    /// Embedded ekey (still base64 text) plus encrypted audio length.
    Key { ekey: Vec<u8>, audio_len: usize },
    /// No embedded key: static cipher over the whole file.
    Static { audio_len: usize },
}

fn parse_footer(data: &[u8]) -> Result<Footer, CryptoError> {
    let file_len = data.len();
    if file_len < 4 {
        return Err(CryptoError::Truncated("qmc: 文件过短（至少 4 字节）".into()));
    }
    let suffix = &data[file_len - 4..];
    match suffix {
        b"QTag" => {
            if file_len < 8 {
                return Err(CryptoError::Truncated(
                    "qmc: QTag 尾部缺少元数据长度字段".into(),
                ));
            }
            let raw_meta_len =
                u32::from_be_bytes(data[file_len - 8..file_len - 4].try_into().unwrap())
                    as usize;
            if raw_meta_len > file_len - 8 {
                return Err(CryptoError::Truncated(format!(
                    "qmc: QTag 元数据长度 {raw_meta_len} 超出文件大小 {file_len}"
                )));
            }
            let audio_len = file_len - 8 - raw_meta_len;
            let raw_meta = &data[audio_len..audio_len + raw_meta_len];
            let items: Vec<&[u8]> = raw_meta.split(|&b| b == b',').collect();
            if items.len() != 3 || items[0].is_empty() {
                return Err(CryptoError::InvalidFormat {
                    format: "qmc".into(),
                    message: "QTag 尾部元数据格式非法（期望 ekey,songId,extra 三段）".into(),
                });
            }
            Ok(Footer::Key {
                ekey: items[0].to_vec(),
                audio_len,
            })
        }
        b"STag" => Err(CryptoError::KeyNotFound(
            "qmc: 文件尾部为 STag，不含可用的媒体密钥".into(),
        )),
        b"cex\0" => Err(CryptoError::UnsupportedFormat(
            "qmc: musicex/mmkv 密钥（cex）不受支持".into(),
        )),
        _ => {
            let size = u32::from_le_bytes(suffix.try_into().unwrap()) as usize;
            if size != 0 && size <= 0xFFFF {
                if size + 4 > file_len {
                    return Err(CryptoError::Truncated(format!(
                        "qmc: 尾部密钥长度 {size} 超出文件大小 {file_len}"
                    )));
                }
                let audio_len = file_len - 4 - size;
                let mut raw_key = data[audio_len..file_len - 4].to_vec();
                while raw_key.last() == Some(&0) {
                    raw_key.pop();
                }
                Ok(Footer::Key {
                    ekey: raw_key,
                    audio_len,
                })
            } else {
                Ok(Footer::Static { audio_len: file_len })
            }
        }
    }
}

// ---------------------------------------------------------------- handler

pub fn decrypt(
    ext: &str,
    data: &[u8],
) -> Result<(Vec<u8>, String, CryptoMeta), CryptoError> {
    let _ = ext; // extension only selects the family; sniffing names the output
    let footer = parse_footer(data)?;
    let (ekey, audio_len) = match footer {
        Footer::Key { ekey, audio_len } => (Some(ekey), audio_len),
        Footer::Static { audio_len } => (None, audio_len),
    };
    if audio_len == 0 {
        return Err(CryptoError::Truncated("qmc: 音频区为空".into()));
    }

    let decoded_key = match ekey {
        Some(raw) => derive_key(&raw)
            .map_err(|e| CryptoError::KeyNotFound(format!("qmc: 密钥解析失败: {e}")))?,
        None => Vec::new(),
    };

    let mut cipher = QmcCipher::from_key(decoded_key);
    let mut plain = data[..audio_len].to_vec();
    cipher.decrypt(&mut plain, 0);

    let sniffed = sniff_audio_ext(&plain[..plain.len().min(64)]).ok_or_else(|| {
        CryptoError::InvalidFormat {
            format: "qmc".into(),
            message: "解密校验失败：明文音频格式无法识别（密钥错误或文件损坏）".into(),
        }
    })?;

    Ok((plain, sniffed.to_string(), CryptoMeta::default()))
}
