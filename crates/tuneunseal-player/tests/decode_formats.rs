//! Acceptance A1 format coverage: construct a Rodio decoder for each required
//! container and extract real PCM samples from the repository fixtures.

use rodio::Source;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tuneunseal_player::decode::{open_decoder, open_decoder_checked, AudioFormat, DecodeError};

const REQUIRED: [(&str, AudioFormat); 5] = [
    ("music.mp3", AudioFormat::Mp3),
    ("music.flac", AudioFormat::Flac),
    ("beep.wav", AudioFormat::Wav),
    ("beep3.ogg", AudioFormat::Ogg),
    ("music.m4a", AudioFormat::Mp4),
];

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("audio")
        .join(name)
}

#[test]
fn required_formats_construct_decoders_and_yield_finite_samples() {
    for (name, expected_format) in REQUIRED {
        let path = fixture(name);
        assert!(
            path.is_file(),
            "missing fixture {} (expected at {})",
            name,
            path.display()
        );
        assert_eq!(AudioFormat::from_path(&path), Some(expected_format));

        let mut decoder = open_decoder(&path)
            .unwrap_or_else(|error| panic!("{name}: failed to open decoder: {error}"));
        assert!(decoder.channels().get() > 0, "{name}: channels");
        assert!(decoder.sample_rate().get() > 0, "{name}: sample rate");

        let duration = decoder
            .total_duration()
            .unwrap_or_else(|| panic!("{name}: missing total duration"));
        assert!(duration > Duration::ZERO, "{name}: duration {duration:?}");

        let mut decoded = 0usize;
        let mut nonzero = 0usize;
        for _ in 0..16_384 {
            match decoder.next() {
                Some(sample) => {
                    assert!(sample.is_finite(), "{name}: non-finite sample");
                    if sample != 0.0 {
                        nonzero += 1;
                    }
                    decoded += 1;
                }
                None => break,
            }
        }
        assert!(decoded >= 2_048, "{name}: only {decoded} decoded samples");
        assert!(nonzero > 0, "{name}: decoded samples are all silent");
    }
}

#[test]
fn checked_decoder_variant_validates_all_fixtures() {
    for (name, _) in REQUIRED {
        let path = fixture(name);
        let decoder = open_decoder_checked(&path)
            .unwrap_or_else(|error| panic!("{name}: checked open failed: {error}"));
        assert!(decoder.sample_rate().get() > 0);
        assert!(decoder.total_duration().unwrap() > Duration::ZERO);
    }
}

#[test]
fn missing_file_returns_missing_error() {
    let path = fixture("definitely-not-here.mp3");
    let error = open_decoder(&path)
        .err()
        .expect("missing fixture must fail");
    assert!(matches!(error, DecodeError::Missing(_)), "{error:?}");
    assert!(error.to_string().contains("不存在"));
    assert!(error.to_string().contains("definitely-not-here.mp3"));
}

#[test]
fn non_audio_content_returns_unsupported_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("not-really-a-song.mp3");
    fs::write(&path, b"plain text pretending to be an MP3 file").unwrap();
    let error = open_decoder(&path).err().expect("plain text must fail");
    assert!(
        matches!(error, DecodeError::Unsupported { .. }),
        "{error:?}"
    );
    assert!(error.to_string().contains("解码失败"));
}

#[test]
fn wrong_extension_still_uses_content_detection() {
    // A real MP3 with a misleading extension exercises the no-hint retry.
    let original = fixture("music.mp3");
    let dir = tempfile::tempdir().unwrap();
    let renamed = dir.path().join("track.ogg");
    fs::copy(&original, &renamed).unwrap();
    let decoder = open_decoder(&renamed)
        .unwrap_or_else(|error| panic!("mislabeled MP3 should still decode: {error}"));
    assert!(decoder.sample_rate().get() > 0);
    assert!(decoder.total_duration().unwrap() > Duration::ZERO);
}

#[test]
fn directory_and_empty_file_return_readable_errors() {
    let dir = tempfile::tempdir().unwrap();
    let error = open_decoder(dir.path()).err().expect("directory must fail");
    assert!(matches!(error, DecodeError::NotAFile(_)), "{error:?}");

    let empty = dir.path().join("empty.flac");
    fs::write(&empty, b"").unwrap();
    let error = open_decoder(&empty).err().expect("empty file must fail");
    assert!(matches!(error, DecodeError::Empty(_)), "{error:?}");
}

#[test]
fn extension_mapping_includes_all_advertised_names() {
    let cases = [
        ("mp3", AudioFormat::Mp3),
        ("flac", AudioFormat::Flac),
        ("wav", AudioFormat::Wav),
        ("ogg", AudioFormat::Ogg),
        ("oga", AudioFormat::Ogg),
        ("m4a", AudioFormat::Mp4),
        ("mp4", AudioFormat::Mp4),
        ("aac", AudioFormat::Aac),
        ("aiff", AudioFormat::Aiff),
        ("aif", AudioFormat::Aiff),
        ("alac", AudioFormat::Alac),
    ];
    for (extension, expected) in cases {
        assert_eq!(
            AudioFormat::from_extension(extension),
            Some(expected),
            "extension {extension}"
        );
    }
    assert_eq!(AudioFormat::from_extension("txt"), None);
}
