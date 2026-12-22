//! Integration tests for format detection, export naming, atomic output and
//! the decrypted-file cache. Uses classic KWM fixtures as the test container.

use std::fs;
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use tempfile::tempdir;
use tuneunseal_core::crypto::{
    decrypt_cached, decrypt_to_file, decrypt_to_file_overwrite, detect_encrypted_format,
    export_decrypted, is_encrypted_extension, is_encrypted_path, CryptoError, CryptoMeta,
    DecryptOutcome, EncryptedFormat,
};

const KWM_MAGIC: &[u8; 16] = b"yeelion-kuwo-tme";
const KWM_PREDEFINED: &[u8; 32] = b"MoOtOiTvINGwd2E6n0E1i7L5t2IoOoNk";

fn kwm_mask(key_u64: u64) -> [u8; 32] {
    let key_str = key_u64.to_string();
    let raw = key_str.as_bytes();
    let mut padded = [0u8; 32];
    for i in 0..32 {
        padded[i] = raw[i % raw.len()];
    }
    let mut mask = [0u8; 32];
    for i in 0..32 {
        mask[i] = KWM_PREDEFINED[i] ^ padded[i];
    }
    mask
}

/// Build a classic KWM file whose decrypted audio starts with ID3 (mp3).
fn kwm_mp3(plain_len: usize) -> (Vec<u8>, Vec<u8>) {
    let key = 12345678901234567890u64;
    let mut plain = Vec::from(&b"ID3\x04\x00\x00\x00\x00\x00\x0A"[..]);
    plain.extend((0..plain_len as u32).map(|i| ((i * 19 + 7) & 0xff) as u8));
    let mut file = vec![0u8; 0x400];
    file[..16].copy_from_slice(KWM_MAGIC);
    file[0x10..0x14].copy_from_slice(&1u32.to_le_bytes());
    file[0x18..0x20].copy_from_slice(&key.to_le_bytes());
    let mask = kwm_mask(key);
    file.extend(plain.iter().enumerate().map(|(i, &b)| b ^ mask[i % 32]));
    (file, plain)
}

fn dir_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

// ---------------------------------------------------------------- extension / format detection

#[test]
fn encrypted_extensions_are_recognized() {
    let yes = [
        "ncm", "qmc0", "qmc2", "qmc3", "qmc4", "qmc6", "qmc8", "qmcflac", "qmcogg", "mflac",
        "mflac0", "mflac1", "mflac2", "mflac3", "mflac4", "mflac5", "mflac6", "mflac7", "mflac8",
        "mgg", "mgg0", "mgg1", "mgg2", "kgm", "kgma", "vpr", "kwm", "mg3d",
    ];
    for ext in yes {
        assert!(is_encrypted_extension(ext), "expected supported: {ext}");
        assert!(
            is_encrypted_path(Path::new(&format!("song.{ext}"))),
            "expected supported path: song.{ext}"
        );
        // Uppercase extension is normalized.
        assert!(is_encrypted_path(Path::new(&format!("song.{}", ext.to_uppercase()))));
    }
    let no = [
        "mp3", "flac", "ogg", "wav", "m4a", "aac", "ape", "kgg", "kwm2", "mgg3", "mflac9",
        "mflaca", "txt", "", "ncm.bak",
    ];
    for ext in no {
        assert!(!is_encrypted_extension(ext), "expected unsupported: {ext}");
    }
    assert!(!is_encrypted_path(Path::new("song")));
    assert!(!is_encrypted_path(Path::new("song.txt")));
}

#[test]
fn detect_format_uses_magic_and_extension() {
    let dir = tempdir().unwrap();
    let write = |name: &str, bytes: &[u8]| {
        let p = dir.path().join(name);
        fs::write(&p, bytes).unwrap();
        p
    };

    // Extension-based for formats without a magic (QMC, MG3D).
    assert_eq!(
        detect_encrypted_format(&write("a.qmc0", b"whatever")),
        Some(EncryptedFormat::Qmc)
    );
    assert_eq!(
        detect_encrypted_format(&write("a.mflac0", b"whatever")),
        Some(EncryptedFormat::Qmc)
    );
    assert_eq!(
        detect_encrypted_format(&write("a.mgg2", b"whatever")),
        Some(EncryptedFormat::Qmc)
    );
    assert_eq!(
        detect_encrypted_format(&write("a.mg3d", b"whatever")),
        Some(EncryptedFormat::Mg3d)
    );

    // Magic-based even with a neutral extension.
    let mut ncm = vec![0u8; 32];
    ncm[..8].copy_from_slice(b"CTENFDAM");
    assert_eq!(
        detect_encrypted_format(&write("ncm.bin", &ncm)),
        Some(EncryptedFormat::Ncm)
    );

    let mut kgm = vec![0u8; 64];
    kgm[..16].copy_from_slice(&[
        0x7C, 0xD5, 0x32, 0xEB, 0x86, 0x02, 0x7F, 0x4B, 0xA8, 0xAF, 0xA6, 0x8E, 0x0F, 0xFF, 0x99,
        0x14,
    ]);
    assert_eq!(
        detect_encrypted_format(&write("kgm.bin", &kgm)),
        Some(EncryptedFormat::Kgm)
    );
    assert_eq!(
        detect_encrypted_format(&write("kgm.kgm", &kgm)),
        Some(EncryptedFormat::Kgm)
    );

    let mut vpr = vec![0u8; 64];
    vpr[..16].copy_from_slice(&[
        0x05, 0x28, 0xBC, 0x96, 0xE9, 0xE4, 0x5A, 0x43, 0x91, 0xAA, 0xBD, 0xD0, 0x7A, 0xF5, 0x36,
        0x31,
    ]);
    assert_eq!(
        detect_encrypted_format(&write("vpr.bin", &vpr)),
        Some(EncryptedFormat::Vpr)
    );

    let mut kwm = vec![0u8; 64];
    kwm[..16].copy_from_slice(KWM_MAGIC);
    assert_eq!(
        detect_encrypted_format(&write("kwm.bin", &kwm)),
        Some(EncryptedFormat::Kwm)
    );
    let mut kwm2 = vec![0u8; 64];
    kwm2[..16].copy_from_slice(b"yeelion-kuwo\0\0\0\0");
    assert_eq!(
        detect_encrypted_format(&write("kwm2.bin", &kwm2)),
        Some(EncryptedFormat::Kwm)
    );

    // KGM v5 `.kgg` is unsupported even if it reuses the KGM header magic.
    assert_eq!(detect_encrypted_format(&write("song.kgg", &kgm)), None);

    // Unknown content with unknown extension.
    assert_eq!(detect_encrypted_format(&write("plain.txt", b"hello")), None);
    assert_eq!(detect_encrypted_format(&write("empty", b"")), None);
    assert_eq!(
        detect_encrypted_format(&dir.path().join("does-not-exist.ncm")),
        None
    );
}

// ---------------------------------------------------------------- decrypt_to_file / overwrite

#[test]
fn decrypt_to_file_creates_parents_and_refuses_existing_output() {
    let dir = tempdir().unwrap();
    let (file, plain) = kwm_mp3(800);
    let input = dir.path().join("song.kwm");
    fs::write(&input, &file).unwrap();

    // Nested non-existent parent directory is created.
    let out = dir.path().join("a/b/c/song.mp3");
    let outcome: DecryptOutcome = decrypt_to_file(&input, &out).unwrap();
    assert_eq!(outcome.format, "mp3");
    assert_eq!(outcome.bytes_written, plain.len() as u64);
    assert_eq!(outcome.meta, CryptoMeta::default());
    assert_eq!(outcome.output_path, out);
    assert_eq!(fs::read(&out).unwrap(), plain);
    // Only input + final output exist in the tree (no temp residue).
    assert_eq!(dir_names(&dir.path().join("a/b/c")), vec!["song.mp3".to_string()]);

    // Existing output is not overwritten.
    fs::write(&out, b"KEEP ME").unwrap();
    let err = decrypt_to_file(&input, &out).unwrap_err();
    assert!(matches!(err, CryptoError::OutputExists(ref p) if p == &out), "got {err:?}");
    assert_eq!(fs::read(&out).unwrap(), b"KEEP ME");
    assert_eq!(dir_names(&dir.path().join("a/b/c")), vec!["song.mp3".to_string()]);

    // Overwrite variant replaces it.
    let outcome = decrypt_to_file_overwrite(&input, &out).unwrap();
    assert_eq!(outcome.output_path, out);
    assert_eq!(fs::read(&out).unwrap(), plain);
    assert_eq!(fs::read(&input).unwrap(), file);
    assert_eq!(dir_names(&dir.path().join("a/b/c")), vec!["song.mp3".to_string()]);
}

#[test]
fn overwrite_refuses_to_clobber_the_source_file() {
    let dir = tempdir().unwrap();
    let (file, _plain) = kwm_mp3(300);
    let input = dir.path().join("song.kwm");
    fs::write(&input, &file).unwrap();
    let err = decrypt_to_file_overwrite(&input, &input).unwrap_err();
    assert!(matches!(err, CryptoError::Other(_) | CryptoError::OutputExists(_)), "got {err:?}");
    assert_eq!(fs::read(&input).unwrap(), file);
    assert_eq!(dir_names(dir.path()), vec!["song.kwm".to_string()]);
}

// ---------------------------------------------------------------- export naming

#[test]
fn export_default_naming_and_collision_suffixes() {
    let dir = tempdir().unwrap();
    let (file, plain) = kwm_mp3(500);
    let input = dir.path().join("my song.kwm");
    fs::write(&input, &file).unwrap();

    let o1 = export_decrypted(&input, None).unwrap();
    assert_eq!(o1.output_path, dir.path().join("my song.decrypted.mp3"));
    assert_eq!(o1.format, "mp3");
    assert_eq!(fs::read(&o1.output_path).unwrap(), plain);

    let o2 = export_decrypted(&input, None).unwrap();
    assert_eq!(o2.output_path, dir.path().join("my song.decrypted-1.mp3"));
    assert_eq!(fs::read(&o2.output_path).unwrap(), plain);
    assert_eq!(fs::read(&o1.output_path).unwrap(), plain);

    let o3 = export_decrypted(&input, None).unwrap();
    assert_eq!(o3.output_path, dir.path().join("my song.decrypted-2.mp3"));

    let mut names = dir_names(dir.path());
    names.sort();
    assert_eq!(
        names,
        vec![
            "my song.decrypted-1.mp3".to_string(),
            "my song.decrypted-2.mp3".to_string(),
            "my song.decrypted.mp3".to_string(),
            "my song.kwm".to_string(),
        ]
    );
    // Source never changed.
    assert_eq!(fs::read(&input).unwrap(), file);
}

#[test]
fn export_to_directory_creates_it_and_numbers_collisions() {
    let dir = tempdir().unwrap();
    let (file, plain) = kwm_mp3(500);
    let input = dir.path().join("track.kwm");
    fs::write(&input, &file).unwrap();
    let out_dir = dir.path().join("exports/nested");

    let o1 = export_decrypted(&input, Some(&out_dir)).unwrap();
    assert_eq!(o1.output_path, out_dir.join("track.mp3"));
    assert_eq!(fs::read(&o1.output_path).unwrap(), plain);

    let o2 = export_decrypted(&input, Some(&out_dir)).unwrap();
    assert_eq!(o2.output_path, out_dir.join("track-1.mp3"));
    let o3 = export_decrypted(&input, Some(&out_dir)).unwrap();
    assert_eq!(o3.output_path, out_dir.join("track-2.mp3"));
    assert_eq!(
        dir_names(&out_dir),
        vec![
            "track-1.mp3".to_string(),
            "track-2.mp3".to_string(),
            "track.mp3".to_string()
        ]
    );
}

#[test]
fn failed_exports_leave_no_partial_files_or_directories() {
    let dir = tempdir().unwrap();
    let bad = dir.path().join("broken.kwm");
    let mut bytes = vec![0xAAu8; 0x500];
    bytes[..16].copy_from_slice(b"not-a-kwm-magic!");
    fs::write(&bad, &bytes).unwrap();

    // Output inside a new nested directory must not be created at all.
    let out = dir.path().join("fresh/dir/out.mp3");
    let err = decrypt_to_file(&bad, &out).unwrap_err();
    assert!(matches!(err, CryptoError::InvalidFormat { .. }), "got {err:?}");
    assert!(!out.exists());
    assert!(!dir.path().join("fresh").exists());
    assert_eq!(dir_names(dir.path()), vec!["broken.kwm".to_string()]);
    assert_eq!(fs::read(&bad).unwrap(), bytes);

    // Export into a fresh directory must not leave the directory/file behind.
    let out_dir = dir.path().join("export-fresh");
    let err = export_decrypted(&bad, Some(&out_dir)).unwrap_err();
    assert!(matches!(err, CryptoError::InvalidFormat { .. }), "got {err:?}");
    assert!(!out_dir.exists());

    // Default export into the source directory leaves only the source.
    let err = export_decrypted(&bad, None).unwrap_err();
    assert!(matches!(err, CryptoError::InvalidFormat { .. }), "got {err:?}");
    assert_eq!(dir_names(dir.path()), vec!["broken.kwm".to_string()]);
}

#[test]
fn unsupported_kgg_and_kwm_v2_report_readable_errors() {
    let dir = tempdir().unwrap();

    // `.kgg` is unsupported even though its extension is recognized by nobody.
    let kgg = dir.path().join("song.kgg");
    let mut kgg_bytes = vec![0u8; 0x80];
    kgg_bytes[..16].copy_from_slice(&[
        0x7C, 0xD5, 0x32, 0xEB, 0x86, 0x02, 0x7F, 0x4B, 0xA8, 0xAF, 0xA6, 0x8E, 0x0F, 0xFF, 0x99,
        0x14,
    ]);
    fs::write(&kgg, &kgg_bytes).unwrap();
    let err = decrypt_to_file(&kgg, &dir.path().join("song.kgg.out")).unwrap_err();
    assert!(matches!(err, CryptoError::UnsupportedFormat(_)), "got {err:?}");
    let msg = err.to_string();
    assert!(msg.contains("kgg") || msg.contains("KGG"), "message: {msg}");
    assert!(!dir.path().join("song.kgg.out").exists());

    // KWM header claiming version 2 (requires an external ekey) -> unsupported.
    let mut kwm = vec![0u8; 0x500];
    kwm[..16].copy_from_slice(KWM_MAGIC);
    kwm[0x10..0x14].copy_from_slice(&2u32.to_le_bytes());
    let v2 = dir.path().join("v2.kwm");
    fs::write(&v2, &kwm).unwrap();
    let err = decrypt_to_file(&v2, &dir.path().join("v2.mp3")).unwrap_err();
    assert!(matches!(err, CryptoError::UnsupportedFormat(_)), "got {err:?}");
    let msg = err.to_string();
    assert!(msg.contains("KWM v2") || msg.contains("ekey"), "message: {msg}");
    assert!(!dir.path().join("v2.mp3").exists());
}

// ---------------------------------------------------------------- cached decrypt

fn is_cache_name(name: &str, ext: &str) -> bool {
    match name.strip_suffix(&format!(".{ext}")) {
        Some(key) => key.len() == 16 && key.bytes().all(|b| b.is_ascii_hexdigit()),
        None => false,
    }
}

#[test]
fn decrypt_cached_creates_dir_reuses_entry_and_invalidates_on_change() {
    let dir = tempdir().unwrap();
    let (file, plain) = kwm_mp3(600);
    let input = dir.path().join("song.kwm");
    fs::write(&input, &file).unwrap();
    let cache = dir.path().join("cache/decrypted");

    // First call creates the cache directory and writes <16hex>.mp3.
    let (path1, out1) = decrypt_cached(&input, &cache).unwrap();
    assert!(cache.is_dir());
    assert_eq!(path1.parent(), Some(cache.as_path()));
    let name1 = path1.file_name().unwrap().to_str().unwrap().to_string();
    assert!(is_cache_name(&name1, "mp3"), "name={name1}");
    assert_eq!(out1.output_path, path1);
    assert_eq!(out1.format, "mp3");
    assert_eq!(out1.bytes_written, plain.len() as u64);
    assert_eq!(out1.meta, CryptoMeta::default());
    assert_eq!(fs::read(&path1).unwrap(), plain);
    assert_eq!(fs::read(&input).unwrap(), file);

    // Second call reuses the existing cache entry and derives format from the
    // extension with default metadata.
    let (path2, out2) = decrypt_cached(&input, &cache).unwrap();
    assert_eq!(path2, path1);
    assert_eq!(out2.output_path, path1);
    assert_eq!(out2.format, "mp3");
    assert_eq!(out2.bytes_written, plain.len() as u64);
    assert_eq!(out2.meta, CryptoMeta::default());
    assert_eq!(dir_names(&cache), vec![name1.clone()]);

    // Cached entry survives and is reused even if the input has become invalid
    // while path/length/mtime are unchanged (proves reuse, not re-decryption).
    let original = fs::read(&input).unwrap();
    let meta_before = fs::metadata(&input).unwrap();
    let modified_before = meta_before.modified().unwrap();
    // (We cannot preserve mtime through std alone; instead verify cache file
    // is untouched by the second call via its mtime, then modify the input.)
    let cache_mtime_before = fs::metadata(&path1).unwrap().modified().unwrap();
    sleep(Duration::from_millis(20));
    let (path2b, _) = decrypt_cached(&input, &cache).unwrap();
    assert_eq!(path2b, path1);
    assert_eq!(fs::metadata(&path1).unwrap().modified().unwrap(), cache_mtime_before);

    // Changing the input content (and thus mtime) yields a different key/path.
    let mut changed = original.clone();
    let last = changed.len() - 1;
    changed[last] ^= 0xFF;
    fs::write(&input, &changed).unwrap();
    sleep(Duration::from_millis(20));
    let (path3, out3) = decrypt_cached(&input, &cache).unwrap();
    assert_ne!(path3, path1);
    assert!(is_cache_name(path3.file_name().unwrap().to_str().unwrap(), "mp3"));
    assert_eq!(out3.format, "mp3");
    // Both entries coexist in the cache directory.
    let names = dir_names(&cache);
    assert_eq!(names.len(), 2, "names={names:?}");
    assert!(names.contains(&name1));
    // The new entry decrypts the changed input (ciphertext differs in the
    // final audio byte, so plaintext differs there too).
    let mask = kwm_mask(12345678901234567890);
    let changed_expected: Vec<u8> = changed[0x400..]
        .iter()
        .enumerate()
        .map(|(i, &b)| b ^ mask[i % 32])
        .collect();
    assert_eq!(fs::read(&path3).unwrap(), changed_expected);
    // Sanity: no stale temp files in the cache dir.
    assert!(names.iter().all(|n| !n.contains("tmp")), "names={names:?}");
    let _ = meta_before;
    let _ = modified_before;
}

#[test]
fn decrypt_cached_accepts_same_length_different_mtime() {
    let dir = tempdir().unwrap();
    let (file, _plain) = kwm_mp3(400);
    let input = dir.path().join("same-len.kwm");
    fs::write(&input, &file).unwrap();
    let cache = dir.path().join("cache");

    let (path1, _) = decrypt_cached(&input, &cache).unwrap();
    // Rewrite with the same length (but the mapped ciphertext differs) to bump
    // only the mtime while the file length stays the same.
    let mut flipped = file.clone();
    // Flip an audio byte while keeping the ID3 header intact so decryption still works.
    flipped[0x420] ^= 0x01;
    sleep(Duration::from_millis(20));
    fs::write(&input, &flipped).unwrap();
    let (path2, _) = decrypt_cached(&input, &cache).unwrap();
    assert_ne!(path1, path2, "same length but different mtime must change cache key");
    let mask = kwm_mask(12345678901234567890);
    let expected: Vec<u8> = flipped[0x400..]
        .iter()
        .enumerate()
        .map(|(i, &b)| b ^ mask[i % 32])
        .collect();
    assert_eq!(fs::read(&path2).unwrap(), expected);
}

#[test]
fn decrypt_cached_failure_leaves_no_entry_or_temp() {
    let dir = tempdir().unwrap();
    let bad = dir.path().join("bad.kwm");
    let mut bytes = vec![0u8; 0x500];
    bytes[..16].copy_from_slice(b"broken-bad-magic");
    fs::write(&bad, &bytes).unwrap();
    let cache = dir.path().join("cache");

    let err = decrypt_cached(&bad, &cache).unwrap_err();
    assert!(matches!(err, CryptoError::InvalidFormat { .. }), "got {err:?}");
    assert!(cache.is_dir());
    assert!(dir_names(&cache).is_empty(), "cache must stay empty on failure");
    assert_eq!(dir_names(dir.path()), vec!["bad.kwm".to_string(), "cache".to_string()]);
    assert_eq!(fs::read(&bad).unwrap(), bytes);
}
