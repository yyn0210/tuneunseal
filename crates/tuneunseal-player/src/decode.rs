//! Audio format detection and Rodio decoder construction.
//!
//! Rodio's Symphonia backend identifies the real container/codec from the
//! stream itself.  The extension mapping here mainly provides a fast format
//! hint, and covers every extension listed in the playback specification.

use rodio::{Decoder, Source};
use std::fmt;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};

/// Decoder type returned by [`open_decoder`].
pub type AudioDecoder = Decoder<BufReader<File>>;

/// File formats covered by the playback specification and their extensions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AudioFormat {
    Mp3,
    Flac,
    Wav,
    Ogg,
    /// AAC in an MP4/M4A container.
    Mp4,
    /// Raw AAC (ADTS); support depends on the decoders enabled in Rodio.
    Aac,
    Aiff,
    /// Apple Lossless (usually carried in an M4A container).
    Alac,
    /// Matroska audio; enabled by `symphonia-mkv`.
    Mkv,
}

impl AudioFormat {
    /// Maps an extension (with or without a leading dot) to a format.
    pub fn from_extension(extension: &str) -> Option<Self> {
        let ext = extension
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase();
        match ext.as_str() {
            "mp3" | "mp2" | "mp1" => Some(Self::Mp3),
            "flac" => Some(Self::Flac),
            "wav" | "wave" => Some(Self::Wav),
            "ogg" | "oga" => Some(Self::Ogg),
            "m4a" | "m4b" | "m4p" | "m4r" | "mp4" => Some(Self::Mp4),
            "aac" => Some(Self::Aac),
            "aif" | "aiff" | "aifc" => Some(Self::Aiff),
            "alac" => Some(Self::Alac),
            "mka" | "mkv" => Some(Self::Mkv),
            _ => None,
        }
    }

    /// Maps a file path's extension to a format.
    pub fn from_path(path: &Path) -> Option<Self> {
        path.extension()
            .and_then(|ext| ext.to_str())
            .and_then(Self::from_extension)
    }

    /// Human-readable format name.
    pub fn label(self) -> &'static str {
        match self {
            Self::Mp3 => "MP3",
            Self::Flac => "FLAC",
            Self::Wav => "WAV",
            Self::Ogg => "OGG Vorbis",
            Self::Mp4 => "AAC/M4A",
            Self::Aac => "AAC",
            Self::Aiff => "AIFF",
            Self::Alac => "ALAC",
            Self::Mkv => "Matroska",
        }
    }

    /// Rodio format hint passed to the decoder builder, when useful.
    fn hint(self, path: &Path) -> Option<&'static str> {
        match self {
            Self::Mp3 => Some("mp3"),
            Self::Flac => Some("flac"),
            Self::Wav => Some("wav"),
            Self::Ogg => Some("ogg"),
            Self::Aac => Some("aac"),
            Self::Mkv => Some("mka"),
            Self::Aiff => match path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.to_ascii_lowercase())
                .as_deref()
            {
                Some("aif") => Some("aif"),
                Some("aifc") => Some("aifc"),
                _ => Some("aiff"),
            },
            Self::Mp4 => match path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.to_ascii_lowercase())
                .as_deref()
            {
                Some("m4a") | Some("m4b") | Some("m4p") | Some("m4r") => Some("m4a"),
                _ => Some("mp4"),
            },
            // ALAC normally lives in an MP4 container; let content probing pick
            // the container/codec instead of handing it a misleading hint.
            Self::Alac => None,
        }
    }
}

/// Maps a path to a known audio format by extension.
pub fn format_for_path(path: &Path) -> Option<AudioFormat> {
    AudioFormat::from_path(path)
}

/// Error returned while opening or constructing a decoder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// The path does not exist.
    Missing(PathBuf),
    /// The path exists but is not a regular file.
    NotAFile(PathBuf),
    /// The file has zero bytes.
    Empty(PathBuf),
    /// The file could not be opened or inspected.
    Io { path: PathBuf, message: String },
    /// No enabled Rodio decoder recognized the content.
    Unsupported { path: PathBuf, message: String },
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(path) => write!(f, "音频文件不存在：{}", path.display()),
            Self::NotAFile(path) => write!(f, "音频路径不是普通文件：{}", path.display()),
            Self::Empty(path) => write!(f, "音频文件为空：{}", path.display()),
            Self::Io { path, message } => {
                write!(f, "打开音频文件失败：{}（{}）", path.display(), message)
            }
            Self::Unsupported { path, message } => {
                write!(f, "音频解码失败：{}（{}）", path.display(), message)
            }
        }
    }
}

impl std::error::Error for DecodeError {}

fn build_decoder(
    path: &Path,
    hint: Option<&str>,
) -> Result<AudioDecoder, rodio::decoder::DecoderError> {
    let file = File::open(path)
        .map_err(|error| rodio::decoder::DecoderError::IoError(error.to_string()))?;
    let byte_len = file
        .metadata()
        .map_err(|error| rodio::decoder::DecoderError::IoError(error.to_string()))?
        .len();
    let mut builder = Decoder::builder()
        .with_data(BufReader::new(file))
        .with_byte_len(byte_len)
        .with_seekable(true);
    if let Some(hint) = hint {
        builder = builder.with_hint(hint);
    }
    builder.build()
}

/// Opens an audio file and constructs a seekable Rodio decoder.
///
/// The extension supplies a format hint when known.  If probing with that hint
/// fails, the builder is retried without one so content detection still gets a
/// chance for mislabelled files.
pub fn open_decoder(path: impl AsRef<Path>) -> Result<AudioDecoder, DecodeError> {
    let path = path.as_ref();
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(DecodeError::Missing(path.to_path_buf()));
        }
        Err(error) => {
            return Err(DecodeError::Io {
                path: path.to_path_buf(),
                message: error.to_string(),
            });
        }
    };
    if !metadata.is_file() {
        return Err(DecodeError::NotAFile(path.to_path_buf()));
    }
    if metadata.len() == 0 {
        return Err(DecodeError::Empty(path.to_path_buf()));
    }

    let hint = format_for_path(path).and_then(|format| format.hint(path));
    match build_decoder(path, hint) {
        Ok(decoder) => Ok(decoder),
        Err(first_error) => {
            if hint.is_none() {
                return Err(DecodeError::Unsupported {
                    path: path.to_path_buf(),
                    message: first_error.to_string(),
                });
            }
            match build_decoder(path, None) {
                Ok(decoder) => Ok(decoder),
                Err(second_error) => Err(DecodeError::Unsupported {
                    path: path.to_path_buf(),
                    message: second_error.to_string(),
                }),
            }
        }
    }
}

/// Opens a decoder and reads a few frames to verify that it produces finite
/// samples.  Useful as an eager validation step for files whose container is
/// recognized but whose payload is truncated or corrupt.
pub fn open_decoder_checked(path: impl AsRef<Path>) -> Result<AudioDecoder, DecodeError> {
    let path = path.as_ref();
    let mut decoder = open_decoder(path)?;
    let mut checked = 0usize;
    for _ in 0..256 {
        match decoder.next() {
            Some(sample) if sample.is_finite() => checked += 1,
            Some(_) => {
                return Err(DecodeError::Unsupported {
                    path: path.to_path_buf(),
                    message: "解码结果包含非有限样本".into(),
                });
            }
            None => break,
        }
    }
    if checked == 0 {
        return Err(DecodeError::Unsupported {
            path: path.to_path_buf(),
            message: "音频流中没有可解码的样本".into(),
        });
    }
    decoder
        .try_seek(std::time::Duration::ZERO)
        .map_err(|error| DecodeError::Unsupported {
            path: path.to_path_buf(),
            message: error.to_string(),
        })?;
    Ok(decoder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_mapping_covers_spec_formats() {
        assert_eq!(AudioFormat::from_extension(".MP3"), Some(AudioFormat::Mp3));
        assert_eq!(AudioFormat::from_extension("flac"), Some(AudioFormat::Flac));
        assert_eq!(AudioFormat::from_extension("wav"), Some(AudioFormat::Wav));
        assert_eq!(AudioFormat::from_extension("ogg"), Some(AudioFormat::Ogg));
        assert_eq!(AudioFormat::from_extension("oga"), Some(AudioFormat::Ogg));
        assert_eq!(AudioFormat::from_extension("m4a"), Some(AudioFormat::Mp4));
        assert_eq!(AudioFormat::from_extension("mp4"), Some(AudioFormat::Mp4));
        assert_eq!(AudioFormat::from_extension("aac"), Some(AudioFormat::Aac));
        assert_eq!(AudioFormat::from_extension("aiff"), Some(AudioFormat::Aiff));
        assert_eq!(AudioFormat::from_extension("aif"), Some(AudioFormat::Aiff));
        assert_eq!(AudioFormat::from_extension("alac"), Some(AudioFormat::Alac));
        assert_eq!(AudioFormat::from_extension("xyz"), None);
        assert_eq!(
            format_for_path(Path::new("C:/music/track.FLAC")),
            Some(AudioFormat::Flac)
        );
    }

    #[test]
    fn missing_file_reports_a_readable_error() {
        let path = std::env::temp_dir().join("tuneunseal-does-not-exist-9f8a7b.mp3");
        let error = open_decoder(&path).err().expect("missing file must fail");
        assert!(matches!(error, DecodeError::Missing(_)));
        assert!(error.to_string().contains("不存在"));
    }

    #[test]
    fn non_audio_file_reports_unsupported() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fake.mp3");
        fs::write(&path, b"this is plain text, not an audio stream").unwrap();
        let error = open_decoder(&path).err().expect("non-audio must fail");
        assert!(
            matches!(error, DecodeError::Unsupported { .. }),
            "{error:?}"
        );
        assert!(error.to_string().contains("解码失败"));
    }

    #[test]
    fn empty_file_reports_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("empty.wav");
        fs::write(&path, b"").unwrap();
        assert!(matches!(
            open_decoder(&path).err(),
            Some(DecodeError::Empty(_))
        ));
    }
}
