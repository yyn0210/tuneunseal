//! Encrypted music file detection and decryption.
//!
//! Supported container families: NetEase Cloud Music `ncm`, QQ Music `qmc`
//! (QMC v1 static keys and QMC v2 footer keys), Kugou `kgm`/`kgma`/`vpr`,
//! Kuwo `kwm` (classic / v1) and Migu `mg3d`.
//!
//! Decryption never modifies the source file. Outputs are written to a
//! temporary file in the destination directory and atomically renamed into
//! place; on failure the temporary file is removed and no partial target is
//! left behind.

mod kgm;
mod kwm;
mod mg3d;
mod ncm;
mod qmc;
mod sniff;

use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

/// Errors produced by encrypted-file inspection, decryption and export.
#[derive(Debug, thiserror::Error)]
pub enum CryptoError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid {format} file: {message}")]
    InvalidFormat { format: String, message: String },
    #[error("truncated input: {0}")]
    Truncated(String),
    #[error("unsupported encrypted format: {0}")]
    UnsupportedFormat(String),
    #[error("key not found: {0}")]
    KeyNotFound(String),
    #[error("output already exists: {0}")]
    OutputExists(PathBuf),
    #[error("{0}")]
    Other(String),
}

/// Encrypted container families known to TuneUnseal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncryptedFormat {
    Ncm,
    Qmc,
    Kgm,
    Vpr,
    Kwm,
    Mg3d,
}

/// Metadata extracted from an encrypted container while decrypting.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CryptoMeta {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub cover: Option<Vec<u8>>,
}

/// Result of a decrypt/export operation.
#[derive(Clone, Debug)]
pub struct DecryptOutcome {
    /// Plain audio format extension (mp3, flac, ogg, m4a, wav, aac, aiff ...).
    pub format: String,
    pub bytes_written: u64,
    pub meta: CryptoMeta,
    /// Final path of the decrypted audio file.
    pub output_path: PathBuf,
}

// ---------------------------------------------------------------- extension table

const QMC_EXTENSIONS: &[&str] = &[
    "qmc0", "qmc2", "qmc3", "qmc4", "qmc6", "qmc8", "qmcflac", "qmcogg", "mflac", "mflac0",
    "mflac1", "mflac2", "mflac3", "mflac4", "mflac5", "mflac6", "mflac7", "mflac8", "mgg", "mgg0",
    "mgg1", "mgg2",
];

/// Returns true for extensions that are handled by the decryptor (lowercase, no dot).
pub fn is_encrypted_extension(ext: &str) -> bool {
    let lower = ext.to_ascii_lowercase();
    let ext = lower.as_str();
    if QMC_EXTENSIONS.contains(&ext) {
        return true;
    }
    matches!(ext, "ncm" | "kgm" | "kgma" | "vpr" | "kwm" | "mg3d")
}

fn extension_of(path: &Path) -> String {
    path.extension()
        .and_then(OsStr::to_str)
        .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
        .unwrap_or_default()
}

pub fn is_encrypted_path(path: &Path) -> bool {
    match path.extension().and_then(OsStr::to_str) {
        Some(ext) => is_encrypted_extension(ext),
        None => false,
    }
}

const NCM_MAGIC: &[u8; 8] = b"CTENFDAM";
const KGM_MAGIC: &[u8; 16] = &[
    0x7C, 0xD5, 0x32, 0xEB, 0x86, 0x02, 0x7F, 0x4B, 0xA8, 0xAF, 0xA6, 0x8E, 0x0F, 0xFF, 0x99, 0x14,
];
const VPR_MAGIC: &[u8; 16] = &[
    0x05, 0x28, 0xBC, 0x96, 0xE9, 0xE4, 0x5A, 0x43, 0x91, 0xAA, 0xBD, 0xD0, 0x7A, 0xF5, 0x36, 0x31,
];
const KWM_MAGIC_1: &[u8; 16] = b"yeelion-kuwo-tme";
const KWM_MAGIC_2: &[u8; 16] = b"yeelion-kuwo\0\0\0\0";

fn format_from_magic(head: &[u8]) -> Option<EncryptedFormat> {
    if head.len() >= 8 && &head[..8] == NCM_MAGIC {
        return Some(EncryptedFormat::Ncm);
    }
    if head.len() >= 16 {
        let m = &head[..16];
        if m == KGM_MAGIC {
            return Some(EncryptedFormat::Kgm);
        }
        if m == VPR_MAGIC {
            return Some(EncryptedFormat::Vpr);
        }
        if m == &KWM_MAGIC_1[..] || m == &KWM_MAGIC_2[..] {
            return Some(EncryptedFormat::Kwm);
        }
    }
    None
}

fn format_from_extension(ext: &str) -> Option<EncryptedFormat> {
    if QMC_EXTENSIONS.contains(&ext) {
        return Some(EncryptedFormat::Qmc);
    }
    match ext {
        "ncm" => Some(EncryptedFormat::Ncm),
        "kgm" | "kgma" => Some(EncryptedFormat::Kgm),
        "vpr" => Some(EncryptedFormat::Vpr),
        "kwm" => Some(EncryptedFormat::Kwm),
        "mg3d" => Some(EncryptedFormat::Mg3d),
        _ => None,
    }
}

pub fn detect_encrypted_format(path: &Path) -> Option<EncryptedFormat> {
    let ext = extension_of(path);
    // `.kgg` (KGM v5) is an explicitly unsupported variant even though it
    // shares the KGM container header.
    if ext == "kgg" {
        return None;
    }
    let mut head = [0u8; 16];
    let n = match File::open(path).and_then(|mut f| {
        use std::io::Read;
        // Read as much as available; tiny files are handled by the length check.
        let mut filled = 0;
        while filled < head.len() {
            match f.read(&mut head[filled..]) {
                Ok(0) => break,
                Ok(k) => filled += k,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(filled)
    }) {
        Ok(n) => n,
        Err(_) => return None,
    };
    if let Some(f) = format_from_magic(&head[..n]) {
        return Some(f);
    }
    format_from_extension(&ext)
}

// ---------------------------------------------------------------- decryption core

enum RequestedFamily {
    Ncm,
    Qmc(String),
    Kgm,
    Vpr,
    Kwm,
    Mg3d,
}

fn requested_family(ext: &str, data: &[u8]) -> Result<RequestedFamily, CryptoError> {
    if ext == "kgg" {
        return Err(CryptoError::UnsupportedFormat(
            "酷狗 .kgg (KGM v5) 需要设备密钥库，暂不支持".into(),
        ));
    }
    let by_ext = match ext {
        "ncm" => Some(RequestedFamily::Ncm),
        "kgm" | "kgma" => Some(RequestedFamily::Kgm),
        "vpr" => Some(RequestedFamily::Vpr),
        "kwm" => Some(RequestedFamily::Kwm),
        "mg3d" => Some(RequestedFamily::Mg3d),
        e if QMC_EXTENSIONS.contains(&e) => Some(RequestedFamily::Qmc(e.to_string())),
        _ => None,
    };
    if let Some(f) = by_ext {
        return Ok(f);
    }
    // Unknown / missing extension: fall back to the container magic for the
    // formats that carry one. QMC and MG3D have no magic and need the suffix.
    match format_from_magic(data) {
        Some(EncryptedFormat::Ncm) => Ok(RequestedFamily::Ncm),
        Some(EncryptedFormat::Kgm) => Ok(RequestedFamily::Kgm),
        Some(EncryptedFormat::Vpr) => Ok(RequestedFamily::Vpr),
        Some(EncryptedFormat::Kwm) => Ok(RequestedFamily::Kwm),
        _ => {
            if ext.is_empty() {
                Err(CryptoError::UnsupportedFormat("未知的加密格式（缺少可识别扩展名）".into()))
            } else {
                Err(CryptoError::UnsupportedFormat(format!(
                    "不支持的加密格式扩展名: .{ext}"
                )))
            }
        }
    }
}

/// Decrypt `input` completely in memory. Returns plaintext, plaintext format
/// extension and extracted metadata.
fn decrypt_input(input: &Path) -> Result<(Vec<u8>, String, CryptoMeta), CryptoError> {
    let data = fs::read(input)?;
    let ext = extension_of(input);
    let family = requested_family(&ext, &data)?;
    let (plain, format, meta) = match family {
        RequestedFamily::Ncm => ncm::decrypt(&data)?,
        RequestedFamily::Qmc(ext) => qmc::decrypt(&ext, &data)?,
        RequestedFamily::Kgm => kgm::decrypt(false, &data)?,
        RequestedFamily::Vpr => kgm::decrypt(true, &data)?,
        RequestedFamily::Kwm => kwm::decrypt(&data)?,
        RequestedFamily::Mg3d => mg3d::decrypt(&data)?,
    };
    Ok((plain, format, meta))
}

// ---------------------------------------------------------------- atomic file output

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn parent_or_dot(path: &Path) -> &Path {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    }
}

fn ensure_parent(path: &Path) -> Result<(), CryptoError> {
    let parent = parent_or_dot(path);
    if !parent.exists() {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

/// Create a fresh temporary file next to `target`. Returns its path and handle.
fn create_temp_next_to(target: &Path) -> Result<(PathBuf, File), CryptoError> {
    let parent = parent_or_dot(target);
    let name = target
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("output");
    for _ in 0..1024 {
        let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(
            ".{name}.tuneunseal-tmp-{}-{n}",
            std::process::id()
        ));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => return Ok((candidate, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(CryptoError::Io(e)),
        }
    }
    Err(CryptoError::Other(format!(
        "无法在 {} 创建临时文件",
        parent.display()
    )))
}

struct TempGuard {
    path: PathBuf,
    armed: bool,
}

impl TempGuard {
    fn new(path: PathBuf) -> Self {
        TempGuard { path, armed: true }
    }
    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for TempGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Write `bytes` to `target` atomically (temp file in same directory + rename).
/// When `overwrite` is false an existing target produces `OutputExists`.
fn write_output_atomic(
    target: &Path,
    bytes: &[u8],
    overwrite: bool,
) -> Result<(), CryptoError> {
    ensure_parent(target)?;
    if !overwrite && target.exists() {
        return Err(CryptoError::OutputExists(target.to_path_buf()));
    }
    let (temp_path, mut file) = create_temp_next_to(target)?;
    let mut guard = TempGuard::new(temp_path.clone());
    if let Err(e) = file.write_all(bytes).and_then(|_| file.flush()) {
        drop(file);
        // guard removes the temporary file on drop
        return Err(CryptoError::Io(e));
    }
    drop(file);
    if !overwrite && target.exists() {
        return Err(CryptoError::OutputExists(target.to_path_buf()));
    }
    fs::rename(&temp_path, target).map_err(|e| {
        // On failure remove the temporary file via guard; target untouched.
        CryptoError::Io(e)
    })?;
    guard.disarm();
    Ok(())
}

fn check_output_not_source(input: &Path, output: &Path, overwrite: bool) -> Result<(), CryptoError> {
    if overwrite && input.exists() && output.exists() && same_file(input, output) {
        return Err(CryptoError::Other(format!(
            "拒绝用解密结果覆盖源文件: {}",
            input.display()
        )));
    }
    Ok(())
}

fn decrypt_to_file_impl(
    input: &Path,
    output: &Path,
    overwrite: bool,
) -> Result<DecryptOutcome, CryptoError> {
    if !overwrite && output.exists() {
        return Err(CryptoError::OutputExists(output.to_path_buf()));
    }
    check_output_not_source(input, output, overwrite)?;
    let (plain, format, meta) = decrypt_input(input)?;
    write_output_atomic(output, &plain, overwrite)?;
    Ok(DecryptOutcome {
        format,
        bytes_written: plain.len() as u64,
        meta,
        output_path: output.to_path_buf(),
    })
}

pub fn decrypt_to_file(input: &Path, output: &Path) -> Result<DecryptOutcome, CryptoError> {
    decrypt_to_file_impl(input, output, false)
}

pub fn decrypt_to_file_overwrite(
    input: &Path,
    output: &Path,
) -> Result<DecryptOutcome, CryptoError> {
    decrypt_to_file_impl(input, output, true)
}

pub fn export_decrypted(
    input: &Path,
    out_dir: Option<&Path>,
) -> Result<DecryptOutcome, CryptoError> {
    let (plain, format, meta) = decrypt_input(input)?;
    let stem = input
        .file_stem()
        .and_then(OsStr::to_str)
        .filter(|s| !s.is_empty())
        .unwrap_or("output")
        .to_string();
    let (dir, prefix) = match out_dir {
        Some(dir) => (dir.to_path_buf(), stem),
        None => (
            parent_or_dot(input).to_path_buf(),
            // `"<stem>.decrypted"` so the exported file is `<stem>.decrypted.<ext>`.
            format!("{stem}.decrypted"),
        ),
    };
    fs::create_dir_all(&dir)?;
    let mut candidate = dir.join(format!("{prefix}.{format}"));
    if candidate.exists() {
        let mut n: u64 = 1;
        loop {
            let next = dir.join(format!("{prefix}-{n}.{format}"));
            if !next.exists() {
                candidate = next;
                break;
            }
            n += 1;
        }
    }
    write_output_atomic(&candidate, &plain, false)?;
    Ok(DecryptOutcome {
        format,
        bytes_written: plain.len() as u64,
        meta,
        output_path: candidate,
    })
}

// ---------------------------------------------------------------- cache

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv1a64_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn cache_key(canonical: &Path, len: u64, mtime_nanos: u128) -> String {
    let mut hash = FNV_OFFSET;
    hash = fnv1a64_update(hash, canonical.to_string_lossy().as_bytes());
    hash = fnv1a64_update(hash, &len.to_le_bytes());
    hash = fnv1a64_update(hash, &mtime_nanos.to_le_bytes());
    format!("{hash:016x}")
}

fn find_cached_entry(dir: &Path, key: &str) -> Option<(PathBuf, String)> {
    let prefix = format!("{key}.");
    let rd = fs::read_dir(dir).ok()?;
    let mut found: Vec<(PathBuf, String)> = Vec::new();
    for entry in rd.flatten() {
        let name = entry.file_name();
        let name = match name.to_str() {
            Some(n) => n,
            None => continue,
        };
        if let Some(ext) = name.strip_prefix(&prefix) {
            if !ext.is_empty() && entry.path().is_file() {
                found.push((entry.path(), ext.to_string()));
            }
        }
    }
    found.sort();
    found.into_iter().next()
}

pub fn decrypt_cached(
    input: &Path,
    decrypted_dir: &Path,
) -> Result<(PathBuf, DecryptOutcome), CryptoError> {
    let canonical = fs::canonicalize(input)?;
    let metadata = fs::metadata(&canonical)?;
    let len = metadata.len();
    let mtime_nanos = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let key = cache_key(&canonical, len, mtime_nanos);

    fs::create_dir_all(decrypted_dir)?;

    if let Some((path, ext)) = find_cached_entry(decrypted_dir, &key) {
        let bytes_written = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let outcome = DecryptOutcome {
            format: ext,
            bytes_written,
            meta: CryptoMeta::default(),
            output_path: path.clone(),
        };
        return Ok((path, outcome));
    }

    let (plain, format, meta) = decrypt_input(&canonical)?;
    let target = decrypted_dir.join(format!("{key}.{format}"));
    write_output_atomic(&target, &plain, true)?;
    let outcome = DecryptOutcome {
        format,
        bytes_written: plain.len() as u64,
        meta,
        output_path: target.clone(),
    };
    Ok((target, outcome))
}
