//! Integration tests for Kugou KGM/KGMA/VPR, Kuwo KWM and Migu MG3D.

use std::fs;
use std::path::Path;

use tempfile::tempdir;
use tuneunseal_core::crypto::{
    decrypt_to_file, decrypt_to_file_overwrite, export_decrypted, CryptoError, CryptoMeta,
};

const TABLE1: [u8; 272] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x01, 0x21, 0x01, 0x61, 0x01, 0x21, 0x01, 0xe1, 0x01, 0x21, 0x01, 0x61, 0x01, 0x21, 0x01,
    0xd2, 0x23, 0x02, 0x02, 0x42, 0x42, 0x02, 0x02, 0xc2, 0xc2, 0x02, 0x02, 0x42, 0x42, 0x02, 0x02,
    0xd3, 0xd3, 0x02, 0x03, 0x63, 0x43, 0x63, 0x03, 0xe3, 0xc3, 0xe3, 0x03, 0x63, 0x43, 0x63, 0x03,
    0x94, 0xb4, 0x94, 0x65, 0x04, 0x04, 0x04, 0x04, 0x84, 0x84, 0x84, 0x84, 0x04, 0x04, 0x04, 0x04,
    0x95, 0x95, 0x95, 0x95, 0x04, 0x05, 0x25, 0x05, 0xe5, 0x85, 0xa5, 0x85, 0xe5, 0x05, 0x25, 0x05,
    0xd6, 0xb6, 0x96, 0xb6, 0xd6, 0x27, 0x06, 0x06, 0xc6, 0xc6, 0x86, 0x86, 0xc6, 0xc6, 0x06, 0x06,
    0xd7, 0xd7, 0x97, 0x97, 0xd7, 0xd7, 0x06, 0x07, 0xe7, 0xc7, 0xe7, 0x87, 0xe7, 0xc7, 0xe7, 0x07,
    0x18, 0x38, 0x18, 0x78, 0x18, 0x38, 0x18, 0xe9, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08,
    0x19, 0x19, 0x19, 0x19, 0x19, 0x19, 0x19, 0x19, 0x08, 0x09, 0x29, 0x09, 0x69, 0x09, 0x29, 0x09,
    0xda, 0x3a, 0x1a, 0x3a, 0x5a, 0x3a, 0x1a, 0x3a, 0xda, 0x2b, 0x0a, 0x0a, 0x4a, 0x4a, 0x0a, 0x0a,
    0xdb, 0xdb, 0x1b, 0x1b, 0x5b, 0x5b, 0x1b, 0x1b, 0xdb, 0xdb, 0x0a, 0x0b, 0x6b, 0x4b, 0x6b, 0x0b,
    0x9c, 0xbc, 0x9c, 0x7c, 0x1c, 0x3c, 0x1c, 0x7c, 0x9c, 0xbc, 0x9c, 0x6d, 0x0c, 0x0c, 0x0c, 0x0c,
    0x9d, 0x9d, 0x9d, 0x9d, 0x1d, 0x1d, 0x1d, 0x1d, 0x9d, 0x9d, 0x9d, 0x9d, 0x0c, 0x0d, 0x2d, 0x0d,
    0xde, 0xbe, 0x9e, 0xbe, 0xde, 0x3e, 0x1e, 0x3e, 0xde, 0xbe, 0x9e, 0xbe, 0xde, 0x2f, 0x0e, 0x0e,
    0xdf, 0xdf, 0x9f, 0x9f, 0xdf, 0xdf, 0x1f, 0x1f, 0xdf, 0xdf, 0x9f, 0x9f, 0xdf, 0xdf, 0x0e, 0x0f,
    0x00, 0x20, 0x00, 0x60, 0x00, 0x20, 0x00, 0xe0, 0x00, 0x20, 0x00, 0x60, 0x00, 0x20, 0x00, 0xf1,
];

const TABLE2: [u8; 272] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x01, 0x23, 0x01, 0x67, 0x01, 0x23, 0x01, 0xef, 0x01, 0x23, 0x01, 0x67, 0x01, 0x23, 0x01,
    0xdf, 0x21, 0x02, 0x02, 0x46, 0x46, 0x02, 0x02, 0xce, 0xce, 0x02, 0x02, 0x46, 0x46, 0x02, 0x02,
    0xde, 0xde, 0x02, 0x03, 0x65, 0x47, 0x65, 0x03, 0xed, 0xcf, 0xed, 0x03, 0x65, 0x47, 0x65, 0x03,
    0x9d, 0xbf, 0x9d, 0x63, 0x04, 0x04, 0x04, 0x04, 0x8c, 0x8c, 0x8c, 0x8c, 0x04, 0x04, 0x04, 0x04,
    0x9c, 0x9c, 0x9c, 0x9c, 0x04, 0x05, 0x27, 0x05, 0xeb, 0x8d, 0xaf, 0x8d, 0xeb, 0x05, 0x27, 0x05,
    0xdb, 0xbd, 0x9f, 0xbd, 0xdb, 0x25, 0x06, 0x06, 0xca, 0xca, 0x8e, 0x8e, 0xca, 0xca, 0x06, 0x06,
    0xda, 0xda, 0x9e, 0x9e, 0xda, 0xda, 0x06, 0x07, 0xe9, 0xcb, 0xe9, 0x8f, 0xe9, 0xcb, 0xe9, 0x07,
    0x19, 0x3b, 0x19, 0x7f, 0x19, 0x3b, 0x19, 0xe7, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08,
    0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x08, 0x09, 0x2b, 0x09, 0x6f, 0x09, 0x2b, 0x09,
    0xd7, 0x39, 0x1b, 0x39, 0x5f, 0x39, 0x1b, 0x39, 0xd7, 0x29, 0x0a, 0x0a, 0x4e, 0x4e, 0x0a, 0x0a,
    0xd6, 0xd6, 0x1a, 0x1a, 0x5e, 0x5e, 0x1a, 0x1a, 0xd6, 0xd6, 0x0a, 0x0b, 0x6d, 0x4f, 0x6d, 0x0b,
    0x95, 0xb7, 0x95, 0x7b, 0x1d, 0x3f, 0x1d, 0x7b, 0x95, 0xb7, 0x95, 0x6b, 0x0c, 0x0c, 0x0c, 0x0c,
    0x94, 0x94, 0x94, 0x94, 0x1c, 0x1c, 0x1c, 0x1c, 0x94, 0x94, 0x94, 0x94, 0x0c, 0x0d, 0x2f, 0x0d,
    0xd3, 0xb5, 0x97, 0xb5, 0xd3, 0x3d, 0x1f, 0x3d, 0xd3, 0xb5, 0x97, 0xb5, 0xd3, 0x2d, 0x0e, 0x0e,
    0xd2, 0xd2, 0x96, 0x96, 0xd2, 0xd2, 0x1e, 0x1e, 0xd2, 0xd2, 0x96, 0x96, 0xd2, 0xd2, 0x0e, 0x0f,
    0x00, 0x22, 0x00, 0x66, 0x00, 0x22, 0x00, 0xee, 0x00, 0x22, 0x00, 0x66, 0x00, 0x22, 0x00, 0xfe,
];

const TABLEV2: [u8; 272] = [
    0xb8, 0xd5, 0x3d, 0xb2, 0xe9, 0xaf, 0x78, 0x8c, 0x83, 0x33, 0x71, 0x51, 0x76, 0xa0, 0xcd, 0x37,
    0x2f, 0x3e, 0x35, 0x8d, 0xa9, 0xbe, 0x98, 0xb7, 0xe7, 0x8c, 0x22, 0xce, 0x5a, 0x61, 0xdf, 0x68,
    0x69, 0x89, 0xfe, 0xa5, 0xb6, 0xde, 0xa9, 0x77, 0xfc, 0xc8, 0xbd, 0xbd, 0xe5, 0x6d, 0x3e, 0x5a,
    0x36, 0xef, 0x69, 0x4e, 0xbe, 0xe1, 0xe9, 0x66, 0x1c, 0xf3, 0xd9, 0x02, 0xb6, 0xf2, 0x12, 0x9b,
    0x44, 0xd0, 0x6f, 0xb9, 0x35, 0x89, 0xb6, 0x46, 0x6d, 0x73, 0x82, 0x06, 0x69, 0xc1, 0xed, 0xd7,
    0x85, 0xc2, 0x30, 0xdf, 0xa2, 0x62, 0xbe, 0x79, 0x2d, 0x62, 0x62, 0x3d, 0x0d, 0x7e, 0xbe, 0x48,
    0x89, 0x23, 0x02, 0xa0, 0xe4, 0xd5, 0x75, 0x51, 0x32, 0x02, 0x53, 0xfd, 0x16, 0x3a, 0x21, 0x3b,
    0x16, 0x0f, 0xc3, 0xb2, 0xbb, 0xb3, 0xe2, 0xba, 0x3a, 0x3d, 0x13, 0xec, 0xf6, 0x01, 0x45, 0x84,
    0xa5, 0x70, 0x0f, 0x93, 0x49, 0x0c, 0x64, 0xcd, 0x31, 0xd5, 0xcc, 0x4c, 0x07, 0x01, 0x9e, 0x00,
    0x1a, 0x23, 0x90, 0xbf, 0x88, 0x1e, 0x3b, 0xab, 0xa6, 0x3e, 0xc4, 0x73, 0x47, 0x10, 0x7e, 0x3b,
    0x5e, 0xbc, 0xe3, 0x00, 0x84, 0xff, 0x09, 0xd4, 0xe0, 0x89, 0x0f, 0x5b, 0x58, 0x70, 0x4f, 0xfb,
    0x65, 0xd8, 0x5c, 0x53, 0x1b, 0xd3, 0xc8, 0xc6, 0xbf, 0xef, 0x98, 0xb0, 0x50, 0x4f, 0x0f, 0xea,
    0xe5, 0x83, 0x58, 0x8c, 0x28, 0x2c, 0x84, 0x67, 0xcd, 0xd0, 0x9e, 0x47, 0xdb, 0x27, 0x50, 0xca,
    0xf4, 0x63, 0x63, 0xe8, 0x97, 0x7f, 0x1b, 0x4b, 0x0c, 0xc2, 0xc1, 0x21, 0x4c, 0xcc, 0x58, 0xf5,
    0x94, 0x52, 0xa3, 0xf3, 0xd3, 0xe0, 0x68, 0xf4, 0x00, 0x23, 0xf3, 0x5e, 0x0a, 0x7b, 0x93, 0xdd,
    0xab, 0x12, 0xb2, 0x13, 0xe8, 0x84, 0xd7, 0xa7, 0x9f, 0x0f, 0x32, 0x4c, 0x55, 0x1d, 0x04, 0x36,
    0x52, 0xdc, 0x03, 0xf3, 0xf9, 0x4e, 0x42, 0xe9, 0x3d, 0x61, 0xef, 0x7c, 0xb6, 0xb3, 0x93, 0x50,
];

const VPRKEY: [u8; 17] = [
    0x25, 0xdf, 0xe8, 0xa6, 0x75, 0x1e, 0x75, 0x0e, 0x2f, 0x80, 0xf3, 0x2d, 0xb8, 0xb6, 0xe3, 0x11,
    0x00,
];


// ---------------------------------------------------------------- KGM test cipher

const KGM_MAGIC: [u8; 16] = [
    0x7C, 0xD5, 0x32, 0xEB, 0x86, 0x02, 0x7F, 0x4B, 0xA8, 0xAF, 0xA6, 0x8E, 0x0F, 0xFF, 0x99, 0x14,
];
const VPR_MAGIC: [u8; 16] = [
    0x05, 0x28, 0xBC, 0x96, 0xE9, 0xE4, 0x5A, 0x43, 0x91, 0xAA, 0xBD, 0xD0, 0x7A, 0xF5, 0x36, 0x31,
];

fn mask_base(mut offset: usize) -> u8 {
    let mut value = 0u8;
    while offset >= 0x11 {
        value ^= TABLE1[offset % 272];
        offset >>= 4;
        value ^= TABLE2[offset % 272];
        offset >>= 4;
    }
    value
}

fn xor_lower_half(x: u8) -> u8 {
    x ^ ((x & 0x0f) << 4)
}

/// Inverse of the KGM/VPR byte transform (all operations are XOR + self-inverse f).
fn kgm_encrypt_audio(plain: &[u8], file_key17: &[u8; 17], is_vpr: bool) -> Vec<u8> {
    plain
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let mask = TABLEV2[i % 272] ^ mask_base(i >> 4);
            let mut target = p;
            if is_vpr {
                target ^= VPRKEY[i % 17];
            }
            let x = xor_lower_half(target);
            x ^ mask ^ file_key17[i % 17]
        })
        .collect()
}

fn build_kgm(is_vpr: bool, file_key: &[u8; 16], plain: &[u8], header_extra: usize) -> Vec<u8> {
    let header_len = 0x3c + header_extra;
    let mut out = vec![0u8; header_len];
    out[..16].copy_from_slice(if is_vpr { &VPR_MAGIC } else { &KGM_MAGIC });
    out[0x10..0x14].copy_from_slice(&(header_len as u32).to_le_bytes());
    out[0x14..0x18].copy_from_slice(&3u32.to_le_bytes());
    out[0x18..0x1c].copy_from_slice(&1u32.to_le_bytes());
    out[0x1c..0x2c].copy_from_slice(file_key);
    for (i, b) in out[0x2c..0x3c].iter_mut().enumerate() {
        *b = (i as u8).wrapping_mul(7);
    }
    for i in 0..header_extra {
        out[0x3c + i] = (i as u8).wrapping_mul(13).wrapping_add(5);
    }
    let mut fk17 = [0u8; 17];
    fk17[..16].copy_from_slice(file_key);
    out.extend_from_slice(&kgm_encrypt_audio(plain, &fk17, is_vpr));
    out
}

fn mp3_plain(len: usize) -> Vec<u8> {
    let mut v = Vec::from(&b"ID3\x04\x00\x00\x00\x00\x00\x0A"[..]);
    v.extend((0..len as u32).map(|i| ((i * 17 + 9) & 0xff) as u8));
    v
}

fn flac_plain(len: usize) -> Vec<u8> {
    let mut v = Vec::from(&b"fLaC\x00\x00\x00\x22"[..]);
    v.extend((0..len as u32).map(|i| ((i * 13 + 3) & 0xff) as u8));
    v
}

fn ogg_plain(len: usize) -> Vec<u8> {
    let mut v = Vec::from(&b"OggS\x00\x02\x00\x00\x00\x00\x00\x00"[..]);
    v.extend((0..len as u32).map(|i| ((i * 7 + 1) & 0xff) as u8));
    v
}

fn dir_entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

// ---------------------------------------------------------------- KGM / KGMA / VPR tests

#[test]
fn kgm_mp3_roundtrip_and_meta_default() {
    let dir = tempdir().unwrap();
    let plain = mp3_plain(9000); // crosses multiple table offsets
    let key = *b"0123456789abcdef";
    let file = build_kgm(false, &key, &plain, 0);
    let input = dir.path().join("track.kgm");
    fs::write(&input, &file).unwrap();
    let out = dir.path().join("track.mp3");
    let outcome = decrypt_to_file(&input, &out).unwrap();
    assert_eq!(outcome.format, "mp3");
    assert_eq!(outcome.bytes_written, plain.len() as u64);
    assert_eq!(outcome.output_path, out);
    assert_eq!(outcome.meta, CryptoMeta::default());
    assert_eq!(fs::read(&out).unwrap(), plain);
    assert_eq!(fs::read(&input).unwrap(), file);
}

#[test]
fn kgma_flac_roundtrip_with_extra_header() {
    let dir = tempdir().unwrap();
    let plain = flac_plain(6000);
    let key = [0xA5u8; 16];
    // header_len = 0x100, audio begins at 0x100 (bytes 0x3c..0x100 are junk).
    let file = build_kgm(false, &key, &plain, 0x100 - 0x3c);
    let input = dir.path().join("lossless.kgma");
    fs::write(&input, &file).unwrap();
    let outcome = export_decrypted(&input, Some(dir.path())).unwrap();
    assert_eq!(outcome.format, "flac");
    assert_eq!(outcome.output_path, dir.path().join("lossless.flac"));
    assert_eq!(fs::read(&outcome.output_path).unwrap(), plain);
}

#[test]
fn vpr_ogg_roundtrip() {
    let dir = tempdir().unwrap();
    let plain = ogg_plain(7000);
    let key = [0x3Cu8; 16];
    let file = build_kgm(true, &key, &plain, 0x20);
    let input = dir.path().join("voice.vpr");
    fs::write(&input, &file).unwrap();
    let out = dir.path().join("voice.ogg");
    let outcome = decrypt_to_file(&input, &out).unwrap();
    assert_eq!(outcome.format, "ogg");
    assert_eq!(fs::read(&out).unwrap(), plain);
}

#[test]
fn kgm_magic_errors_and_truncation() {
    let key = [0x42u8; 16];
    let plain = mp3_plain(100);

    // Bad magic (kgm).
    let mut file = build_kgm(false, &key, &plain, 0);
    file[0] ^= 0xFF;
    let dir = tempdir().unwrap();
    let input = dir.path().join("bad.kgm");
    fs::write(&input, &file).unwrap();
    let out = dir.path().join("bad.mp3");
    let err = decrypt_to_file(&input, &out).unwrap_err();
    assert!(matches!(err, CryptoError::InvalidFormat { .. }), "got {err:?}");
    assert!(!out.exists());
    assert_eq!(dir_entries(dir.path()), vec!["bad.kgm".to_string()]);
    assert_eq!(fs::read(&input).unwrap(), file);

    // VPR extension but KGM magic -> VPR magic mismatch.
    let mut vpr = build_kgm(true, &key, &plain, 0);
    vpr[..16].copy_from_slice(&KGM_MAGIC);
    let input = dir.path().join("bad.vpr");
    fs::write(&input, &vpr).unwrap();
    let err = decrypt_to_file(&input, &dir.path().join("badvpr.ogg")).unwrap_err();
    assert!(matches!(err, CryptoError::InvalidFormat { .. }), "got {err:?}");

    // File shorter than the 0x3c header (but magic intact) -> truncated.
    let file = build_kgm(false, &key, &plain, 0);
    let input = dir.path().join("short.kgm");
    fs::write(&input, &file[..0x20]).unwrap();
    let err = decrypt_to_file(&input, &dir.path().join("short.mp3")).unwrap_err();
    assert!(matches!(err, CryptoError::Truncated(_)), "got {err:?}");
}

#[test]
fn kgm_header_length_bounds_are_enforced() {
    let key = [0x42u8; 16];
    let plain = mp3_plain(200);
    let base = build_kgm(false, &key, &plain, 0x20);
    let file_len = base.len();

    let bad_lengths: Vec<u32> = vec![
        0,
        0x10,
        0x3b,
        file_len as u32,
        file_len as u32 + 1,
        u32::MAX,
    ];
    for bad in bad_lengths {
        let mut file = base.clone();
        file[0x10..0x14].copy_from_slice(&bad.to_le_bytes());
        let dir = tempdir().unwrap();
        let input = dir.path().join("badlen.kgm");
        fs::write(&input, &file).unwrap();
        let out = dir.path().join("badlen.mp3");
        let err = decrypt_to_file(&input, &out).unwrap_err();
        assert!(
            matches!(err, CryptoError::InvalidFormat { .. }),
            "header_len={bad:#x}: got {err:?}"
        );
        assert!(!out.exists());
        assert_eq!(dir_entries(dir.path()), vec!["badlen.kgm".to_string()]);
        assert_eq!(fs::read(&input).unwrap(), file);
    }
}

#[test]
fn kgm_wrong_file_key_fails_sniff_without_residue() {
    let key = *b"correct-key-1234";
    let plain = flac_plain(500);
    let mut file = build_kgm(false, &key, &plain, 0);
    file[0x1c] ^= 0x01; // corrupt file_key byte 0
    let dir = tempdir().unwrap();
    let input = dir.path().join("wrong.kgm");
    fs::write(&input, &file).unwrap();
    let out = dir.path().join("wrong.flac");
    let err = decrypt_to_file(&input, &out).unwrap_err();
    assert!(matches!(err, CryptoError::InvalidFormat { .. }), "got {err:?}");
    assert!(!out.exists());
    assert_eq!(dir_entries(dir.path()), vec!["wrong.kgm".to_string()]);
    assert_eq!(fs::read(&input).unwrap(), file);
}

// ---------------------------------------------------------------- KWM tests

const KWM_MAGIC_1: [u8; 16] = *b"yeelion-kuwo-tme";
const KWM_MAGIC_2: [u8; 16] = *b"yeelion-kuwo\0\0\0\0";
const KWM_PREDEFINED: &[u8; 32] = b"MoOtOiTvINGwd2E6n0E1i7L5t2IoOoNk";

fn kwm_mask(key_u64: u64) -> [u8; 32] {
    let key_str = key_u64.to_string();
    let raw = key_str.as_bytes();
    let mut padded = [0u8; 32];
    if raw.len() >= 32 {
        padded.copy_from_slice(&raw[..32]);
    } else {
        for i in 0..32 {
            padded[i] = raw[i % raw.len()];
        }
    }
    let mut mask = [0u8; 32];
    for i in 0..32 {
        mask[i] = KWM_PREDEFINED[i] ^ padded[i];
    }
    mask
}

fn build_kwm(magic: &[u8; 16], key_u64: u64, version: u32, plain: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; 0x400];
    out[..16].copy_from_slice(magic);
    out[0x10..0x14].copy_from_slice(&version.to_le_bytes());
    out[0x18..0x20].copy_from_slice(&key_u64.to_le_bytes());
    let mask = kwm_mask(key_u64);
    out.extend(plain.iter().enumerate().map(|(i, &b)| b ^ mask[i % 32]));
    out
}

#[test]
fn kwm_mp3_roundtrip_with_tme_magic() {
    let dir = tempdir().unwrap();
    let plain = mp3_plain(5000);
    let file = build_kwm(&KWM_MAGIC_1, 12345678901234567890, 1, &plain);
    let input = dir.path().join("kuwo.kwm");
    fs::write(&input, &file).unwrap();
    let out = dir.path().join("kuwo.mp3");
    let outcome = decrypt_to_file(&input, &out).unwrap();
    assert_eq!(outcome.format, "mp3");
    assert_eq!(outcome.bytes_written, plain.len() as u64);
    assert_eq!(outcome.meta, CryptoMeta::default());
    assert_eq!(fs::read(&out).unwrap(), plain);
    assert_eq!(fs::read(&input).unwrap(), file);
}

#[test]
fn kwm_flac_roundtrip_with_zero_magic_and_short_key_padding() {
    let dir = tempdir().unwrap();
    let plain = flac_plain(4096);
    // key=7 => decimal "7" padded cyclically to 32 bytes.
    let file = build_kwm(&KWM_MAGIC_2, 7, 0, &plain);
    let input = dir.path().join("pad.kwm");
    fs::write(&input, &file).unwrap();
    let outcome = export_decrypted(&input, None).unwrap();
    assert_eq!(outcome.format, "flac");
    assert_eq!(outcome.output_path, dir.path().join("pad.decrypted.flac"));
    assert_eq!(fs::read(&outcome.output_path).unwrap(), plain);
}

#[test]
fn kwm_roundtrip_with_max_u64_key_and_no_version_field() {
    let plain = ogg_plain(1024);
    // u64::MAX = 20 decimal digits, padded to 32 by cyclic repetition.
    let file = build_kwm(&KWM_MAGIC_1, u64::MAX, 0, &plain);
    let dir = tempdir().unwrap();
    let input = dir.path().join("max.kwm");
    fs::write(&input, &file).unwrap();
    let out = dir.path().join("max.ogg");
    let outcome = decrypt_to_file(&input, &out).unwrap();
    assert_eq!(outcome.format, "ogg");
    assert_eq!(fs::read(&out).unwrap(), plain);
}

#[test]
fn kwm_magic_and_length_errors_have_no_residue() {
    let plain = mp3_plain(300);

    // Bad magic.
    let mut file = build_kwm(&KWM_MAGIC_1, 42, 1, &plain);
    file[0] = b'X';
    let dir = tempdir().unwrap();
    let input = dir.path().join("bad.kwm");
    fs::write(&input, &file).unwrap();
    let out = dir.path().join("bad.mp3");
    let err = decrypt_to_file(&input, &out).unwrap_err();
    assert!(matches!(err, CryptoError::InvalidFormat { .. }), "got {err:?}");
    assert!(!out.exists());
    assert_eq!(dir_entries(dir.path()), vec!["bad.kwm".to_string()]);
    assert_eq!(fs::read(&input).unwrap(), file);

    // File shorter than 0x400.
    let file = build_kwm(&KWM_MAGIC_1, 42, 1, &plain);
    let input = dir.path().join("short.kwm");
    fs::write(&input, &file[..0x3ff]).unwrap();
    let err = decrypt_to_file(&input, &dir.path().join("short.mp3")).unwrap_err();
    assert!(matches!(err, CryptoError::Truncated(_)), "got {err:?}");
    assert!(!dir.path().join("short.mp3").exists());

    // Exactly 0x400 bytes: header only, empty audio area.
    let input = dir.path().join("empty.kwm");
    fs::write(&input, &file[..0x400]).unwrap();
    let err = decrypt_to_file(&input, &dir.path().join("empty.mp3")).unwrap_err();
    assert!(matches!(err, CryptoError::Truncated(_)), "got {err:?}");
    assert!(!dir.path().join("empty.mp3").exists());
}

#[test]
fn kwm_v2_needs_ekey_and_is_unsupported() {
    let plain = mp3_plain(300);
    let file = build_kwm(&KWM_MAGIC_1, 42, 2, &plain);
    let dir = tempdir().unwrap();
    let input = dir.path().join("v2.kwm");
    fs::write(&input, &file).unwrap();
    let out = dir.path().join("v2.mp3");
    let err = decrypt_to_file(&input, &out).unwrap_err();
    assert!(matches!(err, CryptoError::UnsupportedFormat(_)), "got {err:?}");
    assert!(!out.exists());
    assert_eq!(dir_entries(dir.path()), vec!["v2.kwm".to_string()]);
}

#[test]
fn kwm_wrong_key_fails_sniff_without_output() {
    let plain = flac_plain(1024);
    let mut file = build_kwm(&KWM_MAGIC_1, 1234567890, 1, &plain);
    // Replace the key with a different u64 so the derived mask changes.
    file[0x18..0x20].copy_from_slice(&9876543210u64.to_le_bytes());
    let dir = tempdir().unwrap();
    let input = dir.path().join("wrong.kwm");
    fs::write(&input, &file).unwrap();
    let out = dir.path().join("wrong.flac");
    let err = decrypt_to_file(&input, &out).unwrap_err();
    assert!(matches!(err, CryptoError::InvalidFormat { .. }), "got {err:?}");
    assert!(!out.exists());
    assert_eq!(dir_entries(dir.path()), vec!["wrong.kwm".to_string()]);
}

// ---------------------------------------------------------------- MG3D tests

const MG3D_KEY: &[u8; 32] = b"A1B2C3D4E5F60718293A4B5C6D7E8F90";

fn wav_plain(data_len: usize) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes()); // PCM
    v.extend_from_slice(&1u16.to_le_bytes()); // channels
    v.extend_from_slice(&44100u32.to_le_bytes()); // sample rate
    v.extend_from_slice(&88200u32.to_le_bytes()); // byte rate
    v.extend_from_slice(&2u16.to_le_bytes()); // block align
    v.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    v.extend_from_slice(b"data");
    v.extend_from_slice(&(data_len as u32).to_le_bytes());
    v.extend((0..data_len as u32).map(|i| ((i * 5 + 3) & 0xff) as u8));
    v
}

// Key lives in the data region (offset >= 0x2c) so the RIFF header stays valid.
const MG3D_KEY_OFFSET: usize = 0x60;

fn build_mg3d(wav: &[u8], key: &[u8; 32], key_offset: usize) -> Vec<u8> {
    assert!(wav.len() >= 0x280);
    let mut enc: Vec<u8> = wav
        .iter()
        .enumerate()
        .map(|(i, &b)| b.wrapping_add(key[i % 32]))
        .collect();
    enc[key_offset..key_offset + 32].copy_from_slice(key);
    enc
}

/// Expected plaintext: original WAV with the 32-byte key slot decrypted to
/// zero (because both the embedded key and the padding key are 32-aligned).
fn expected_mg3d_plain(wav: &[u8], key_offset: usize) -> Vec<u8> {
    let mut p = wav.to_vec();
    p[key_offset..key_offset + 32].fill(0);
    p
}

#[test]
fn mg3d_wav_roundtrip() {
    let dir = tempdir().unwrap();
    let wav = wav_plain(0x400);
    let enc = build_mg3d(&wav, MG3D_KEY, MG3D_KEY_OFFSET);
    let input = dir.path().join("migu.mg3d");
    fs::write(&input, &enc).unwrap();
    let out = dir.path().join("migu.wav");
    let outcome = decrypt_to_file(&input, &out).unwrap();
    assert_eq!(outcome.format, "wav");
    assert_eq!(outcome.bytes_written, enc.len() as u64);
    assert_eq!(outcome.meta, CryptoMeta::default());
    assert_eq!(fs::read(&out).unwrap(), expected_mg3d_plain(&wav, MG3D_KEY_OFFSET));
    assert_eq!(fs::read(&input).unwrap(), enc);
}

#[test]
fn mg3d_skips_non_hex_lowercase_and_invalid_candidates() {
    let dir = tempdir().unwrap();
    let wav = wav_plain(0x400);
    let real_key = *MG3D_KEY;
    // Real key at a later aligned slot (0x220).
    let key_offset = 0x220;
    let mut enc = build_mg3d(&wav, &real_key, key_offset);
    // 0x40: non-hex uppercase letters (not all 0-9A-F); 0x60: lowercase hex;
    // 0x80: uppercase hex but decrypts to a header that is not RIFF/WAVE.
    // (These slots sit after the WAV fields that the probe validates; slot
    // 0x20 is left as genuine ciphertext so the probe stays valid.)
    enc[0x40..0x60].fill(b'Z');
    enc[0x60..0x80].fill(b'a');
    enc[0x80..0xa0].copy_from_slice(b"0123456789ABCDEF0123456789ABCDEF");
    let expected: Vec<u8> = enc
        .iter()
        .enumerate()
        .map(|(i, &b)| b.wrapping_sub(real_key[i % 32]))
        .collect();
    assert_eq!(&expected[..4], b"RIFF");
    assert_eq!(&expected[8..12], b"WAVE");

    let input = dir.path().join("skip.mg3d");
    fs::write(&input, &enc).unwrap();
    let outcome = export_decrypted(&input, None).unwrap();
    assert_eq!(outcome.format, "wav");
    assert_eq!(outcome.output_path, dir.path().join("skip.decrypted.wav"));
    assert_eq!(fs::read(&outcome.output_path).unwrap(), expected);
}

#[test]
fn mg3d_too_short_is_truncated_error() {
    let dir = tempdir().unwrap();
    for len in [0usize, 16, 0x27f] {
        let file = vec![0u8; len];
        let input = dir.path().join(format!("short-{len}.mg3d"));
        fs::write(&input, &file).unwrap();
        let out = dir.path().join(format!("short-{len}.wav"));
        let err = decrypt_to_file(&input, &out).unwrap_err();
        assert!(matches!(err, CryptoError::Truncated(_)), "len={len}: got {err:?}");
        assert!(!out.exists());
        assert_eq!(fs::read(&input).unwrap(), file);
    }
}

#[test]
fn mg3d_no_valid_key_returns_key_not_found_without_output() {
    let dir = tempdir().unwrap();
    // 1) All-zero file: no uppercase hex candidates at all.
    let zeros = vec![0u8; 0x300];
    // 2) All 'A' bytes: every candidate is uppercase hex, but decryption gives
    //    a zero header, not RIFF/WAVE.
    let all_a = vec![b'A'; 0x300];
    // 3) Valid RIFF/WAVE but fmt chunk size 20 (not in {16,18,40}).
    let mut wav = wav_plain(0x400);
    wav[0x10..0x14].copy_from_slice(&20u32.to_le_bytes());
    let bad_fmt = build_mg3d(&wav, MG3D_KEY, MG3D_KEY_OFFSET);
    // 4) Valid fmt but non-printable first chunk name after fmt.
    let mut wav = wav_plain(0x400);
    wav[0x24..0x28].copy_from_slice(&[0x01, 0x02, 0x03, 0x04]);
    let bad_chunk = build_mg3d(&wav, MG3D_KEY, MG3D_KEY_OFFSET);
    // 5) Printable first chunk but the following chunk (within 0x100) has a
    //    non-printable name: pretend data_len=0x10 so second chunk lands at 0x3c.
    let mut wav = wav_plain(0x400);
    wav[0x28..0x2c].copy_from_slice(&0x10u32.to_le_bytes());
    wav[0x3c..0x40].copy_from_slice(&[0x00, 0x00, 0x00, 0x00]);
    let bad_second = build_mg3d(&wav, MG3D_KEY, MG3D_KEY_OFFSET);

    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("zeros", zeros),
        ("all-a", all_a),
        ("bad-fmt", bad_fmt),
        ("bad-chunk", bad_chunk),
        ("bad-second", bad_second),
    ];
    for (name, file) in cases {
        let input = dir.path().join(format!("{name}.mg3d"));
        fs::write(&input, &file).unwrap();
        let out = dir.path().join(format!("{name}.wav"));
        let err = decrypt_to_file(&input, &out).unwrap_err();
        assert!(
            matches!(err, CryptoError::KeyNotFound(_)),
            "{name}: got {err:?}"
        );
        assert!(!out.exists(), "{name}: output must not exist");
        assert_eq!(fs::read(&input).unwrap(), file, "{name}: source unchanged");
    }
    let mut names = dir_entries(dir.path());
    names.sort();
    let expected: Vec<String> = ["all-a", "bad-chunk", "bad-fmt", "bad-second", "zeros"]
        .iter()
        .map(|n| format!("{n}.mg3d"))
        .collect();
    let mut expected = expected;
    expected.sort();
    assert_eq!(names, expected);
}

#[test]
fn mg3d_supports_fmt_sizes_18_and_40() {
    for fmt_size in [18usize, 40usize] {
        let dir = tempdir().unwrap();
        // Construct: RIFF/WAVE/fmt + fmt_size + fmt payload + "data" + payload.
        let data_len = 0x300usize;
        let mut buf = Vec::new();
        let fmt_payload_len = fmt_size; // bytes following the chunk size field
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&((4 + 8 + fmt_payload_len + 8 + data_len) as u32).to_le_bytes());
        buf.extend_from_slice(b"WAVEfmt ");
        buf.extend_from_slice(&(fmt_size as u32).to_le_bytes());
        buf.extend((0..fmt_payload_len).map(|i| (i as u8).wrapping_mul(3)));
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&(data_len as u32).to_le_bytes());
        buf.extend((0..data_len as u32).map(|i| ((i * 5 + 3) & 0xff) as u8));
        assert!(buf.len() >= 0x280);
        // The key slot lives in the data chunk, past the 40-byte fmt chunk.
        let key_offset = 0x60;
        assert!(key_offset >= 0x14 + fmt_size);
        let enc = build_mg3d(&buf, MG3D_KEY, key_offset);
        let input = dir.path().join(format!("fmt{fmt_size}.mg3d"));
        fs::write(&input, &enc).unwrap();
        let out = dir.path().join(format!("fmt{fmt_size}.wav"));
        let outcome = decrypt_to_file(&input, &out).unwrap();
        assert_eq!(outcome.format, "wav", "fmt={fmt_size}");
        assert_eq!(
            fs::read(&out).unwrap(),
            expected_mg3d_plain(&buf, key_offset),
            "fmt={fmt_size}"
        );
    }
}

#[test]
fn overwrite_path_replaces_existing_output_only_on_success() {
    let dir = tempdir().unwrap();
    let plain = mp3_plain(512);
    let file = build_kwm(&KWM_MAGIC_1, 99, 1, &plain);
    let input = dir.path().join("song.kwm");
    fs::write(&input, &file).unwrap();
    let out = dir.path().join("song.mp3");
    fs::write(&out, b"OLD OUTPUT").unwrap();

    // Non-overwriting API refuses to touch existing output.
    let err = decrypt_to_file(&input, &out).unwrap_err();
    assert!(matches!(err, CryptoError::OutputExists(_)), "got {err:?}");
    assert_eq!(fs::read(&out).unwrap(), b"OLD OUTPUT");

    // Overwrite API replaces it with decrypted bytes.
    let outcome = decrypt_to_file_overwrite(&input, &out).unwrap();
    assert_eq!(outcome.output_path, out);
    assert_eq!(fs::read(&out).unwrap(), plain);
    assert_eq!(fs::read(&input).unwrap(), file);

    // Failed overwrite leaves the pre-existing output untouched.
    let bad = dir.path().join("bad.kwm");
    let mut broken = build_kwm(&KWM_MAGIC_1, 99, 1, &plain);
    broken[0] = 0;
    fs::write(&bad, &broken).unwrap();
    let err = decrypt_to_file_overwrite(&bad, &out).unwrap_err();
    assert!(matches!(err, CryptoError::InvalidFormat { .. }), "got {err:?}");
    assert_eq!(fs::read(&out).unwrap(), plain);
}
