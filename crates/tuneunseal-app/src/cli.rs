//! Command-line parsing and headless `decrypt` execution.

use std::path::PathBuf;
use tuneunseal_core::crypto;

pub const HELP_TEXT: &str = "TuneUnseal 0.1.0 — 跨平台桌面音乐播放器

用法:
  tuneunseal                              启动桌面应用
  tuneunseal --help | -h                  显示本帮助
  tuneunseal --version | -V               显示版本号
  tuneunseal decrypt <输入文件> [--out <目录>]
                                          解密本地已下载的加密音乐并导出原始音频
                                          （未指定 --out 时导出到输入文件所在目录）

支持的加密格式:
  .ncm（网易云音乐）
  .qmc0/.qmc3/.qmc6/.qmcflac/.qmcogg、.mflac*/.mgg*（QQ 音乐）
  .kgm/.kgma/.vpr（酷狗）、.kwm（酷我）、.mg3d（咪咕）

退出码:
  0  成功；1  解密或 IO 错误；2  参数错误

环境变量:
  TUNEUNSEAL_UPDATE_URL                   覆盖自动更新清单地址
";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CliAction {
    Gui,
    Help,
    Version,
    Decrypt { input: PathBuf, out_dir: Option<PathBuf> },
}

/// Parse command-line arguments (excluding argv[0]).
pub fn parse_args(args: &[String]) -> Result<CliAction, String> {
    let Some(first) = args.first().map(String::as_str) else {
        return Ok(CliAction::Gui);
    };
    match first {
        "--help" | "-h" => Ok(CliAction::Help),
        "--version" | "-V" => Ok(CliAction::Version),
        "decrypt" => parse_decrypt(&args[1..]),
        other => Err(format!("未知参数：{other}")),
    }
}

fn parse_decrypt(args: &[String]) -> Result<CliAction, String> {
    let mut input: Option<PathBuf> = None;
    let mut out_dir: Option<PathBuf> = None;
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--out" || arg == "-o" {
            let Some(value) = args.get(i + 1) else {
                return Err("--out 需要一个输出目录参数".into());
            };
            if out_dir.is_some() {
                return Err("--out 只能指定一次".into());
            }
            out_dir = Some(PathBuf::from(value));
            i += 2;
        } else if let Some(value) = arg.strip_prefix("--out=") {
            if out_dir.is_some() {
                return Err("--out 只能指定一次".into());
            }
            if value.is_empty() {
                return Err("--out 需要一个输出目录参数".into());
            }
            out_dir = Some(PathBuf::from(value));
            i += 1;
        } else if arg.starts_with('-') {
            return Err(format!("未知选项：{arg}"));
        } else if input.is_none() {
            input = Some(PathBuf::from(arg));
            i += 1;
        } else {
            return Err(format!("多余的位置参数：{arg}"));
        }
    }
    let Some(input) = input else {
        return Err("decrypt 缺少输入文件".into());
    };
    Ok(CliAction::Decrypt { input, out_dir })
}

/// Execute the headless decrypt command. Returns the process exit code.
pub fn run_decrypt(input: &std::path::Path, out_dir: Option<&std::path::Path>) -> i32 {
    match crypto::export_decrypted(input, out_dir) {
        Ok(outcome) => {
            println!("{}", outcome.output_path.display());
            0
        }
        Err(err) => {
            eprintln!("解密失败：{err}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_gui_help_version() {
        assert_eq!(parse_args(&[]), Ok(CliAction::Gui));
        assert_eq!(parse_args(&v(&["--help"])), Ok(CliAction::Help));
        assert_eq!(parse_args(&v(&["-h"])), Ok(CliAction::Help));
        assert_eq!(parse_args(&v(&["--version"])), Ok(CliAction::Version));
        assert_eq!(parse_args(&v(&["-V"])), Ok(CliAction::Version));
        assert_eq!(parse_args(&v(&["--bogus"])).is_err(), true);
    }

    #[test]
    fn parses_decrypt_variants() {
        assert_eq!(
            parse_args(&v(&["decrypt", "a.ncm"])),
            Ok(CliAction::Decrypt {
                input: PathBuf::from("a.ncm"),
                out_dir: None
            })
        );
        assert_eq!(
            parse_args(&v(&["decrypt", "a.ncm", "--out", "out"])),
            Ok(CliAction::Decrypt {
                input: PathBuf::from("a.ncm"),
                out_dir: Some(PathBuf::from("out"))
            })
        );
        assert_eq!(
            parse_args(&v(&["decrypt", "--out=out", "a.mflac"])),
            Ok(CliAction::Decrypt {
                input: PathBuf::from("a.mflac"),
                out_dir: Some(PathBuf::from("out"))
            })
        );
        assert!(parse_args(&v(&["decrypt"])).is_err());
        assert!(parse_args(&v(&["decrypt", "a.ncm", "--out"])).is_err());
        assert!(parse_args(&v(&["decrypt", "a.ncm", "--bad"])).is_err());
        assert!(parse_args(&v(&["decrypt", "a.ncm", "b.ncm"])).is_err());
        assert!(parse_args(&v(&["decrypt", "a", "--out", "x", "--out", "y"])).is_err());
    }
}
