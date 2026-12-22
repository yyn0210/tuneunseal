//! NetEase Cloud Music `.ncm` container decryption.
//!
//! Delegates container parsing and the AES-128-ECB / NCM stream-cipher layers
//! to the audited `ncm2mp3-core` crate, then maps its errors, metadata and
//! cover into [`CryptoError`] / [`CryptoMeta`].

use std::io::Cursor;

use ncm2mp3_core::{AudioFormat, NcmDecoder, NcmError};

use super::sniff::sniff_audio_ext;
use super::{CryptoError, CryptoMeta};

const NCM_MAGIC: &[u8; 8] = b"CTENFDAM";

fn map_err(err: NcmError) -> CryptoError {
    match err {
        NcmError::Io(e) => CryptoError::Io(e),
        NcmError::UnexpectedEof(field) => {
            CryptoError::Truncated(format!("ncm: 读取 {field} 时文件意外结束"))
        }
        NcmError::LengthTooLarge { declared, limit } => CryptoError::InvalidFormat {
            format: "ncm".into(),
            message: format!("声明的段长度 {declared} 超过上限 {limit}"),
        },
        other => CryptoError::InvalidFormat {
            format: "ncm".into(),
            message: other.to_string(),
        },
    }
}

fn meta_string(s: &str) -> Option<String> {
    if s.trim().is_empty() {
        None
    } else {
        Some(s.to_string())
    }
}

pub fn decrypt(data: &[u8]) -> Result<(Vec<u8>, String, CryptoMeta), CryptoError> {
    if data.len() < 8 {
        return Err(CryptoError::Truncated(
            "ncm: 文件过短，缺少 8 字节 CTENFDAM 魔数".into(),
        ));
    }
    if &data[..8] != NCM_MAGIC {
        return Err(CryptoError::InvalidFormat {
            format: "ncm".into(),
            message: "魔数不匹配（期望 CTENFDAM）".into(),
        });
    }

    let (mut decoder, headers) =
        NcmDecoder::from_reader(Cursor::new(data)).map_err(map_err)?;

    let meta = CryptoMeta {
        title: meta_string(&headers.metadata.title),
        artist: meta_string(&headers.metadata.artists.join(";")),
        album: meta_string(&headers.metadata.album),
        cover: headers.cover.as_ref().map(|c| c.data.clone()),
    };

    let mut plain = Vec::new();
    let written = decoder.decode_to_writer(&mut plain).map_err(map_err)?;
    if written == 0 || plain.is_empty() {
        return Err(CryptoError::Truncated("ncm: 音频区为空".into()));
    }

    // Prefer the format sniffed from the decrypted audio bytes; fall back to
    // the container's declared format when sniffing is inconclusive.
    let format = match sniff_audio_ext(&plain[..plain.len().min(64)]) {
        Some(ext) => ext.to_string(),
        None => match headers.effective_format() {
            AudioFormat::Unknown => {
                return Err(CryptoError::InvalidFormat {
                    format: "ncm".into(),
                    message: "无法识别解密后的音频格式（音频区损坏或为空）".into(),
                });
            }
            f => f.extension().to_string(),
        },
    };

    Ok((plain, format, meta))
}
