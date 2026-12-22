//! End-to-end CLI tests using the built `tuneunseal` binary.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_tuneunseal"))
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new(bin()).args(args).output().expect("run tuneunseal")
}

#[test]
fn help_and_version_exit_zero() {
    let help = run(&["--help"]);
    assert!(help.status.success());
    let text = String::from_utf8_lossy(&help.stdout);
    assert!(text.contains("tuneunseal"), "{text}");
    assert!(text.contains("decrypt"), "{text}");
    assert!(text.contains("--out"), "{text}");

    let short = run(&["-h"]);
    assert!(short.status.success());

    let version = run(&["--version"]);
    assert!(version.status.success());
    let text = String::from_utf8_lossy(&version.stdout);
    assert!(text.trim() == "tuneunseal 0.1.0", "unexpected version output: {text:?}");
}

#[test]
fn unknown_args_and_bad_usage_exit_two() {
    let unknown = run(&["--definitely-unknown"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(!unknown.stderr.is_empty());

    let missing = run(&["decrypt"]);
    assert_eq!(missing.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&missing.stderr);
    assert!(stderr.contains("decrypt"), "{stderr}");

    let bad_option = run(&["decrypt", "song.ncm", "--out"]);
    assert_eq!(bad_option.status.code(), Some(2));
}

#[test]
fn decrypt_missing_or_invalid_file_exits_one() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.ncm");
    let out = run(&["decrypt", missing.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!stderr.trim().is_empty());

    let bogus = dir.path().join("bogus.ncm");
    fs::write(&bogus, b"not really an ncm file").unwrap();
    let out = run(&["decrypt", bogus.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert!(fs::read(&bogus).unwrap() == b"not really an ncm file");
    assert!(!dir.path().join("bogus.decrypted.mp3").exists());
}

#[test]
fn decrypt_mg3d_writes_original_wav() {
    let dir = tempfile::tempdir().unwrap();
    let out_dir = dir.path().join("exported");
    let key: [u8; 32] = *b"0123456789ABCDEF0123456789ABCDEF";

    // Build a valid mono 16-bit WAV.
    let sample_rate = 8_000u32;
    let frames = 400u32;
    let data_len = frames * 2;
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..frames {
        let v = ((i as f32 / sample_rate as f32 * 440.0 * std::f32::consts::TAU).sin() * 6000.0) as i16;
        wav.extend_from_slice(&v.to_le_bytes());
    }
    // The MG3D key slot at 0x40..0x60 decrypts to zeros; keep the "plain" WAV valid there.
    wav[0x40..0x60].fill(0);
    let original = wav.clone();

    let mut encrypted: Vec<u8> = wav
        .iter()
        .enumerate()
        .map(|(i, b)| b.wrapping_add(key[i % 32]))
        .collect();
    encrypted[0x40..0x60].copy_from_slice(&key);
    let input = dir.path().join("sample.mg3d");
    fs::write(&input, &encrypted).unwrap();

    let output = run(&[
        "decrypt",
        input.to_str().unwrap(),
        "--out",
        out_dir.to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let printed = PathBuf::from(stdout.trim());
    assert_eq!(printed, out_dir.join("sample.wav"), "printed path: {stdout:?}");
    let exported = fs::read(&printed).unwrap();
    assert_eq!(exported, original);
    assert_eq!(fs::read(&input).unwrap(), encrypted, "source must not be modified");
}

#[test]
fn decrypt_rejects_unsupported_extension() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("plain.mp3");
    fs::write(&input, b"not encrypted").unwrap();
    let output = run(&["decrypt", input.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.trim().is_empty());
}
