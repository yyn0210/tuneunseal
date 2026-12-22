//! Plain-audio format sniffing from decrypted header bytes.

const WMA_HEADER: [u8; 16] = [
    0x30, 0x26, 0xb2, 0x75, 0x8e, 0x66, 0xcf, 0x11, 0xa6, 0xd9, 0x00, 0xaa, 0x00, 0x62, 0xce, 0x6c,
];

fn starts_with(data: &[u8], prefix: &[u8]) -> bool {
    data.len() >= prefix.len() && &data[..prefix.len()] == prefix
}

/// Best-effort audio format detection from plaintext bytes.
///
/// Returns one of `mp3`, `flac`, `ogg`, `m4a`, `wav`, `wma`, `aac`, `aiff`,
/// `dff`, or `None` when the header does not match a known audio signature.
pub fn sniff_audio_ext(data: &[u8]) -> Option<&'static str> {
    if starts_with(data, b"ID3") {
        return Some("mp3");
    }
    if starts_with(data, b"fLaC") {
        return Some("flac");
    }
    if starts_with(data, b"OggS") {
        return Some("ogg");
    }
    if data.len() >= 8 && &data[4..8] == b"ftyp" {
        return Some("m4a");
    }
    if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WAVE" {
        return Some("wav");
    }
    if data.len() >= 16 && data[..16] == WMA_HEADER {
        return Some("wma");
    }
    // ADTS AAC must be tested before the generic MPEG frame sync below,
    // because 0xFF 0xF1 also satisfies the MP3 sync-word test.
    if data.len() >= 2 && data[0] == 0xFF && (data[1] & 0xF6) == 0xF0 {
        // Layer bits must be 00 for ADTS; guard against MP3 frames.
        if data[1] & 0x06 == 0 {
            return Some("aac");
        }
    }
    if data.len() >= 2 && data[0] == 0xFF && (data[1] & 0xE0) == 0xE0 {
        return Some("mp3");
    }
    if starts_with(data, b"FRM8") {
        return Some("dff");
    }
    if data.len() >= 12 && &data[..4] == b"FORM" {
        if &data[8..12] == b"AIFF" || &data[8..12] == b"AIFC" {
            return Some("aiff");
        }
    }
    None
}
