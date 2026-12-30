//! End-to-end CLI tests using the built `tuneunseal` binary.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Isolated application data directory so tests never read plugins from the
/// real user profile.
struct TempDataDir(PathBuf);

impl TempDataDir {
    fn new() -> Self {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "tuneunseal-cli-test-{}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp data dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDataDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_tuneunseal"))
}

fn run(data_dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(bin())
        .env("TUNEUNSEAL_DATA_DIR", data_dir)
        .args(args)
        .output()
        .expect("run tuneunseal")
}

#[test]
fn help_and_version_exit_zero() {
    let data = TempDataDir::new();
    let help = run(data.path(), &["--help"]);
    assert!(help.status.success());
    let text = String::from_utf8_lossy(&help.stdout);
    assert!(text.contains("tuneunseal"), "{text}");
    assert!(!text.contains("decrypt"), "{text}");
    assert!(!text.contains("解密"), "{text}");

    let short = run(data.path(), &["-h"]);
    assert!(short.status.success());
    let text = String::from_utf8_lossy(&short.stdout);
    assert!(text.contains("tuneunseal"), "{text}");
    assert!(!text.contains("decrypt"), "{text}");
    assert!(!text.contains("解密"), "{text}");

    let version = run(data.path(), &["--version"]);
    assert!(version.status.success());
    let text = String::from_utf8_lossy(&version.stdout);
    assert!(text.trim() == "tuneunseal 0.6.1", "unexpected version output: {text:?}");
}

#[test]
fn unknown_args_exit_two() {
    let data = TempDataDir::new();
    let unknown = run(data.path(), &["--definitely-unknown"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(!unknown.stderr.is_empty());

    let decrypt = run(data.path(), &["decrypt"]);
    assert_eq!(decrypt.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&decrypt.stderr);
    assert!(stderr.contains("decrypt"), "{stderr}");

    let decrypt_with_file = run(data.path(), &["decrypt", "song.ncm"]);
    assert_eq!(decrypt_with_file.status.code(), Some(2));
}
