//! Integration tests for NCM decryption and NCM-backed export paths.

use std::fs;
use std::path::Path;

use aes::Aes128;
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use cipher::block_padding::Pkcs7;
use cipher::{BlockModeEncrypt, KeyInit};
use ecb::Encryptor;
use ncm2mp3_core::crypto::NcmStreamCipher;
use tempfile::tempdir;
use tuneunseal_core::crypto::{
    decrypt_to_file, export_decrypted, CryptoError, DecryptOutcome,
};

type Aes128EcbEnc = Encryptor<Aes128>;

const CORE_KEY: [u8; 16] = *b"hzHRAmso5kInbaxW";
const META_KEY: [u8; 16] = *b"#14ljk_!\\]&0U<'(";

fn aes_encrypt(key: &[u8; 16], plaintext: &[u8]) -> Vec<u8> {
    Aes128EcbEnc::new(key.into()).encrypt_padded_vec::<Pkcs7>(plaintext)
}

fn build_ncm(
    rc4_key: &[u8],
    audio: &[u8],
    metadata_json: &str,
    cover: Option<&[u8]>,
    frame_padding: &[u8],
) -> Vec<u8> {
    let mut key_plain = Vec::new();
    key_plain.extend_from_slice(b"neteasecloudmusic");
    key_plain.extend_from_slice(rc4_key);
    let mut key_segment = aes_encrypt(&CORE_KEY, &key_plain);
    for byte in &mut key_segment {
        *byte ^= 0x64;
    }

    let mut meta_plain = Vec::new();
    meta_plain.extend_from_slice(b"music:");
    meta_plain.extend_from_slice(metadata_json.as_bytes());
    let meta_aes = aes_encrypt(&META_KEY, &meta_plain);
    let meta_b64 = BASE64.encode(&meta_aes);

    // The real format prefixes the base64 ciphertext with a 22-byte ASCII tag
    // before XOR obfuscating the entire metadata segment (0x63).
    let mut meta_segment = Vec::new();
    meta_segment.extend_from_slice(b"163 key(Don't modify):");
    meta_segment.extend_from_slice(meta_b64.as_bytes());
    for byte in &mut meta_segment {
        *byte ^= 0x63;
    }

    let cipher = NcmStreamCipher::new(rc4_key);
    let mut audio_enc = audio.to_vec();
    cipher.apply(&mut audio_enc, 0);

    let mut out = Vec::new();
    out.extend_from_slice(b"CTENFDAM");
    out.extend_from_slice(&[0, 0]); // gap
    out.extend_from_slice(&(key_segment.len() as u32).to_le_bytes());
    out.extend_from_slice(&key_segment);
    out.extend_from_slice(&(meta_segment.len() as u32).to_le_bytes());
    out.extend_from_slice(&meta_segment);
    out.extend_from_slice(&[0u8; 5]); // crc32 + image version

    let image = cover.unwrap_or_default();
    let frame_len = image.len() + frame_padding.len();
    out.extend_from_slice(&(frame_len as u32).to_le_bytes());
    out.extend_from_slice(&(image.len() as u32).to_le_bytes());
    out.extend_from_slice(image);
    out.extend_from_slice(frame_padding);

    out.extend_from_slice(&audio_enc);
    out
}

fn mp3_audio() -> Vec<u8> {
    let mut audio = Vec::from(&b"ID3\x04\x00\x00\x00\x00\x00\x0A"[..]);
    audio.extend((0..20_000u32).map(|i| (i.wrapping_mul(37) ^ (i >> 3)) as u8));
    audio
}

fn flac_audio() -> Vec<u8> {
    let mut audio = Vec::from(&b"fLaC\x00\x00\x00\x22"[..]);
    audio.extend((0..33_000u32).map(|i| (i.wrapping_mul(13).wrapping_add(7)) as u8));
    audio
}

const JPEG_COVER: &[u8] = &[
    0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0x01, 0x01, 0x00, 0x00, 0x01,
    0x00, 0x01, 0x00, 0x00, 0xFF, 0xD9,
];

fn metadata_json(title: &str, artists: &[&str], album: &str, format: &str) -> String {
    let artists: Vec<String> = artists
        .iter()
        .enumerate()
        .map(|(i, name)| format!("[\"{name}\", {}]", i + 1))
        .collect();
    format!(
        r#"{{"musicName": "{title}", "artist": [{}], "album": "{album}", "format": "{format}", "bitrate": 320000, "duration": 234000}}"#,
        artists.join(", ")
    )
}

fn dir_entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn ncm_roundtrip_mp3_with_metadata_and_cover() {
    let dir = tempdir().unwrap();
    let audio = mp3_audio();
    let json = metadata_json("测试歌曲", &["歌手甲", "歌手乙"], "测试专辑", "mp3");
    let ncm = build_ncm(b"test-rc4-key-material-0123456789", &audio, &json, Some(JPEG_COVER), &[]);
    let input = dir.path().join("song.ncm");
    fs::write(&input, &ncm).unwrap();

    let outcome: DecryptOutcome = export_decrypted(&input, None).unwrap();
    assert_eq!(outcome.format, "mp3");
    assert_eq!(outcome.bytes_written, audio.len() as u64);
    assert_eq!(outcome.output_path, dir.path().join("song.decrypted.mp3"));
    assert_eq!(fs::read(&outcome.output_path).unwrap(), audio);
    assert_eq!(outcome.meta.title.as_deref(), Some("测试歌曲"));
    assert_eq!(outcome.meta.artist.as_deref(), Some("歌手甲;歌手乙"));
    assert_eq!(outcome.meta.album.as_deref(), Some("测试专辑"));
    assert_eq!(outcome.meta.cover.as_deref(), Some(JPEG_COVER));
    // Source is untouched.
    assert_eq!(fs::read(&input).unwrap(), ncm);
}

#[test]
fn ncm_roundtrip_flac_with_padded_cover_frame() {
    let dir = tempdir().unwrap();
    let audio = flac_audio();
    let json = metadata_json("无损曲目", &["Single Artist"], "Lossless", "flac");
    let padding = vec![0xAAu8; 4096];
    let ncm = build_ncm(
        b"another-ncm-key-material",
        &audio,
        &json,
        Some(JPEG_COVER),
        &padding,
    );
    let input = dir.path().join("lossless.ncm");
    fs::write(&input, &ncm).unwrap();

    let out = dir.path().join("nested/dir/lossless.flac");
    let outcome = decrypt_to_file(&input, &out).unwrap();
    assert_eq!(outcome.format, "flac");
    assert_eq!(outcome.bytes_written, audio.len() as u64);
    assert_eq!(outcome.output_path, out);
    assert_eq!(fs::read(&out).unwrap(), audio);
    assert_eq!(outcome.meta.cover.as_deref(), Some(JPEG_COVER));
    assert_eq!(outcome.meta.artist.as_deref(), Some("Single Artist"));
}

#[test]
fn ncm_roundtrip_without_metadata_or_cover() {
    let dir = tempdir().unwrap();
    let audio = mp3_audio();
    // Empty metadata segment (len == 0), no cover frame image.
    // Build manually because build_ncm always writes JSON metadata.
    let rc4_key = b"no-meta-key";
    let mut key_plain = Vec::from(&b"neteasecloudmusic"[..]);
    key_plain.extend_from_slice(rc4_key);
    let mut key_segment = aes_encrypt(&CORE_KEY, &key_plain);
    for b in &mut key_segment {
        *b ^= 0x64;
    }
    let cipher = NcmStreamCipher::new(rc4_key);
    let mut audio_enc = audio.clone();
    cipher.apply(&mut audio_enc, 0);

    let mut ncm = Vec::new();
    ncm.extend_from_slice(b"CTENFDAM");
    ncm.extend_from_slice(&[0, 0]);
    ncm.extend_from_slice(&(key_segment.len() as u32).to_le_bytes());
    ncm.extend_from_slice(&key_segment);
    ncm.extend_from_slice(&0u32.to_le_bytes()); // empty metadata
    ncm.extend_from_slice(&[0u8; 5]);
    ncm.extend_from_slice(&0u32.to_le_bytes()); // cover frame len = 0
    ncm.extend_from_slice(&0u32.to_le_bytes()); // image len = 0
    ncm.extend_from_slice(&audio_enc);

    let input = dir.path().join("plain.ncm");
    fs::write(&input, &ncm).unwrap();
    let out = dir.path().join("plain.mp3");
    let outcome = decrypt_to_file(&input, &out).unwrap();
    assert_eq!(outcome.format, "mp3");
    assert_eq!(fs::read(&out).unwrap(), audio);
    assert_eq!(outcome.meta.title, None);
    assert_eq!(outcome.meta.artist, None);
    assert_eq!(outcome.meta.album, None);
    assert_eq!(outcome.meta.cover, None);
}

#[test]
fn ncm_bad_magic_is_rejected_without_output() {
    let dir = tempdir().unwrap();
    let audio = mp3_audio();
    let json = metadata_json("x", &["y"], "z", "mp3");
    let mut ncm = build_ncm(b"bad-magic-key-material", &audio, &json, None, &[]);
    ncm[0] = b'X';
    let input = dir.path().join("bad.ncm");
    fs::write(&input, &ncm).unwrap();
    let out = dir.path().join("bad.mp3");

    let err = decrypt_to_file(&input, &out).unwrap_err();
    assert!(matches!(err, CryptoError::InvalidFormat { .. }), "got {err:?}");
    assert!(!out.exists());
    assert_eq!(dir_entries(dir.path()), vec!["bad.ncm".to_string()]);
    assert_eq!(fs::read(&input).unwrap(), ncm);
}

#[test]
fn ncm_truncated_headers_are_rejected_without_output() {
    let audio = mp3_audio();
    let json = metadata_json("t", &["a"], "b", "mp3");
    let ncm = build_ncm(b"truncate-key-material", &audio, &json, Some(JPEG_COVER), &[]);
    // Cut inside the magic, key segment, metadata segment and cover frame.
    let cuts = [3usize, 9, 14, 20, 60, ncm.len() - audio.len() - 30, ncm.len() - audio.len() - 1];
    for cut in cuts {
        let dir = tempdir().unwrap();
        let input = dir.path().join("cut.ncm");
        fs::write(&input, &ncm[..cut]).unwrap();
        let out = dir.path().join("cut.mp3");
        let err = decrypt_to_file(&input, &out).unwrap_err();
        assert!(
            matches!(err, CryptoError::Truncated(_) | CryptoError::InvalidFormat { .. }),
            "cut={cut}: unexpected {err:?}"
        );
        assert!(!out.exists(), "cut={cut}: output must not exist");
        assert_eq!(dir_entries(dir.path()), vec!["cut.ncm".to_string()]);
        assert_eq!(fs::read(&input).unwrap(), &ncm[..cut]);
    }
}

#[test]
fn ncm_empty_audio_is_rejected_without_output() {
    let dir = tempdir().unwrap();
    let json = metadata_json("empty", &["none"], "none", "mp3");
    let ncm = build_ncm(b"empty-audio-key", &[], &json, None, &[]);
    let input = dir.path().join("empty.ncm");
    fs::write(&input, &ncm).unwrap();
    let out = dir.path().join("empty.mp3");

    let err = decrypt_to_file(&input, &out).unwrap_err();
    assert!(matches!(err, CryptoError::Truncated(_)), "got {err:?}");
    assert!(!out.exists());
    assert_eq!(dir_entries(dir.path()), vec!["empty.ncm".to_string()]);
    assert_eq!(fs::read(&input).unwrap(), ncm);
}

#[test]
fn ncm_corrupt_metadata_is_rejected() {
    let dir = tempdir().unwrap();
    let audio = mp3_audio();
    let json = metadata_json("m", &["a"], "b", "mp3");
    let mut ncm = build_ncm(b"corrupt-meta-key", &audio, &json, None, &[]);
    // Locate the metadata segment: 10-byte preamble + 4 len + key segment + 4 len.
    let key_len = u32::from_le_bytes(ncm[10..14].try_into().unwrap()) as usize;
    let meta_len_off = 14 + key_len;
    let meta_len = u32::from_le_bytes(ncm[meta_len_off..meta_len_off + 4].try_into().unwrap()) as usize;
    let meta_off = meta_len_off + 4;
    // Flip a byte in the middle of the XOR-ed metadata payload.
    ncm[meta_off + meta_len / 2] ^= 0x01;
    let input = dir.path().join("corrupt.ncm");
    fs::write(&input, &ncm).unwrap();
    let out = dir.path().join("corrupt.mp3");

    let err = decrypt_to_file(&input, &out).unwrap_err();
    assert!(matches!(err, CryptoError::InvalidFormat { .. }), "got {err:?}");
    assert!(!out.exists());
    assert_eq!(dir_entries(dir.path()), vec!["corrupt.ncm".to_string()]);
}

#[test]
fn ncm_decrypt_cached_extracts_metadata_on_first_run() {
    let dir = tempdir().unwrap();
    let audio = flac_audio();
    let json = metadata_json("缓存曲", &["歌手"], "专辑", "flac");
    let ncm = build_ncm(b"cache-ncm-key", &audio, &json, Some(JPEG_COVER), &[]);
    let input = dir.path().join("cached.ncm");
    fs::write(&input, &ncm).unwrap();
    let cache = dir.path().join("decrypted");

    let (path, outcome) = tuneunseal_core::crypto::decrypt_cached(&input, &cache).unwrap();
    assert_eq!(outcome.format, "flac");
    assert!(path.extension().is_some_and(|e| e == "flac"));
    assert_eq!(fs::read(&path).unwrap(), audio);
    assert_eq!(outcome.meta.title.as_deref(), Some("缓存曲"));
    assert_eq!(outcome.output_path, path);
}
