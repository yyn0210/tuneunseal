//! End-to-end CLI tests using the built `tuneunseal` binary.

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
    assert!(!text.contains("decrypt"), "{text}");
    assert!(!text.contains("解密"), "{text}");

    let short = run(&["-h"]);
    assert!(short.status.success());
    let text = String::from_utf8_lossy(&short.stdout);
    assert!(text.contains("tuneunseal"), "{text}");
    assert!(!text.contains("decrypt"), "{text}");
    assert!(!text.contains("解密"), "{text}");

    let version = run(&["--version"]);
    assert!(version.status.success());
    let text = String::from_utf8_lossy(&version.stdout);
    assert!(text.trim() == "tuneunseal 0.6.0", "unexpected version output: {text:?}");
}

#[test]
fn unknown_args_exit_two() {
    let unknown = run(&["--definitely-unknown"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(!unknown.stderr.is_empty());

    let decrypt = run(&["decrypt"]);
    assert_eq!(decrypt.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&decrypt.stderr);
    assert!(stderr.contains("decrypt"), "{stderr}");

    let decrypt_with_file = run(&["decrypt", "song.ncm"]);
    assert_eq!(decrypt_with_file.status.code(), Some(2));
}
