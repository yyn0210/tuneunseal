//! LRC lyrics parsing and active-line lookup.

/// One timestamped lyric line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LyricLine {
    pub timestamp_ms: u64,
    pub text: String,
}

/// Parsed synced lyrics.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lyrics {
    pub lines: Vec<LyricLine>,
}

pub const LYRIC_OFFSET_STEP_MS: i64 = 500;
pub const LYRIC_OFFSET_MIN_MS: i64 = -10_000;
pub const LYRIC_OFFSET_MAX_MS: i64 = 10_000;

pub fn clamp_lyric_offset(offset_ms: i64) -> i64 {
    offset_ms.clamp(LYRIC_OFFSET_MIN_MS, LYRIC_OFFSET_MAX_MS)
}

impl Lyrics {
    pub fn parse(lrc: &str) -> Self {
        Self {
            lines: parse_lrc(lrc),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Index of the line that should be highlighted at `position_ms`.
    pub fn active_line_at(&self, position_ms: u64) -> Option<usize> {
        if self.lines.is_empty() {
            return None;
        }
        let count = self.lines.partition_point(|line| line.timestamp_ms <= position_ms);
        if count == 0 {
            None
        } else {
            Some(count - 1)
        }
    }

    /// Like [`Lyrics::active_line_at`] with a per-track offset.
    ///
    /// A positive offset delays lyrics: the lookup uses `position_ms - offset_ms`.
    pub fn active_line_at_with_offset(&self, position_ms: u64, offset_ms: i64) -> Option<usize> {
        let effective = position_ms as i128 - offset_ms as i128;
        if effective < 0 {
            return None;
        }
        let effective = effective.min(u64::MAX as i128) as u64;
        self.active_line_at(effective)
    }
}

/// Parse LRC text into time-sorted lines. Lines with time tags but no text are ignored.
pub fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    let mut out: Vec<(u64, usize, String)> = Vec::new();
    let mut order = 0usize;
    for raw_line in lrc.lines() {
        let line = raw_line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() {
            continue;
        }
        let mut rest = line;
        let mut stamps: Vec<u64> = Vec::new();
        // Consume leading [..] tags; keep only timestamp tags and ignore metadata tags.
        while let Some(stripped) = rest.strip_prefix('[') {
            let Some(end) = stripped.find(']') else {
                break;
            };
            let inner = &stripped[..end];
            match parse_timestamp(inner) {
                Some(ms) => stamps.push(ms),
                None => {
                    if !looks_like_timestamp(inner) {
                        // Unknown bracket tag at the start (e.g. [ti:...]) is metadata.
                    }
                }
            }
            rest = &stripped[end + 1..];
        }
        let text = rest.trim();
        if stamps.is_empty() || text.is_empty() {
            continue;
        }
        for ts in stamps {
            out.push((ts, order, text.to_string()));
            order += 1;
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    out.into_iter()
        .map(|(timestamp_ms, _, text)| LyricLine { timestamp_ms, text })
        .collect()
}

fn looks_like_timestamp(inner: &str) -> bool {
    inner.contains(':') && inner.chars().next().is_some_and(|c| c.is_ascii_digit())
}

/// Parse `mm:ss`, `mm:ss.xx` or `mm:ss.xxx` into milliseconds.
fn parse_timestamp(inner: &str) -> Option<u64> {
    let (minutes, rest) = inner.split_once(':')?;
    if minutes.is_empty() || !minutes.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let minutes: u64 = minutes.parse().ok()?;
    let (secs, frac) = match rest.split_once('.') {
        Some((s, f)) => (s, Some(f)),
        None => (rest, None),
    };
    if secs.is_empty() || secs.len() > 2 || !secs.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let secs: u64 = secs.parse().ok()?;
    if secs > 59 {
        return None;
    }
    let ms = match frac {
        None => 0,
        Some(f) => {
            if f.is_empty() || f.len() > 3 || !f.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let mut value: u64 = f.parse().ok()?;
            for _ in f.len()..3 {
                value *= 10;
            }
            value
        }
    };
    Some(minutes * 60_000 + secs * 1_000 + ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multiple_timestamps_and_sorts() {
        let lrc = "[ti:Test]\n[00:10.50][00:20.125]Chorus\n[00:01.00]Intro\n[00:05]Verse\n[00:07.500]   \n[ar:Artist]\n";
        let lyrics = Lyrics::parse(lrc);
        let got: Vec<(u64, &str)> = lyrics
            .lines
            .iter()
            .map(|l| (l.timestamp_ms, l.text.as_str()))
            .collect();
        assert_eq!(
            got,
            vec![
                (1_000, "Intro"),
                (5_000, "Verse"),
                (10_500, "Chorus"),
                (20_125, "Chorus"),
            ]
        );
    }

    #[test]
    fn active_line_boundaries() {
        let lyrics = Lyrics::parse("[00:01.00]A\n[00:02.50]B\n[00:04.00]C");
        assert_eq!(lyrics.active_line_at(0), None);
        assert_eq!(lyrics.active_line_at(999), None);
        assert_eq!(lyrics.active_line_at(1_000), Some(0));
        assert_eq!(lyrics.active_line_at(2_499), Some(0));
        assert_eq!(lyrics.active_line_at(2_500), Some(1));
        assert_eq!(lyrics.active_line_at(4_000), Some(2));
        assert_eq!(lyrics.active_line_at(1_000_000), Some(2));
    }

    #[test]
    fn plain_text_and_missing_tags_yield_empty() {
        let lyrics = Lyrics::parse("[ti:Only metadata]\nplain line\n[00:00.00]\n");
        assert!(lyrics.is_empty());
        assert_eq!(lyrics.active_line_at(100), None);
    }

    #[test]
    fn same_timestamp_keeps_source_order() {
        let lyrics = Lyrics::parse("[00:01.00]first\n[00:01.000]second");
        assert_eq!(lyrics.lines[0].text, "first");
        assert_eq!(lyrics.lines[1].text, "second");
        assert_eq!(lyrics.active_line_at(1_000), Some(1));
    }

    #[test]
    fn malformed_timestamps_are_ignored() {
        let lyrics = Lyrics::parse("[00:61.00]bad\n[xx:yy]bad2\n[00:01.1234]bad3\n[00:02.00]ok");
        assert_eq!(lyrics.lines.len(), 1);
        assert_eq!(lyrics.lines[0].text, "ok");
        assert_eq!(lyrics.lines[0].timestamp_ms, 2_000);
    }

    #[test]
    fn offset_shifts_active_line_and_clamps() {
        let lyrics = Lyrics::parse("[00:01.00]A\n[00:03.00]B\n[00:05.00]C");
        assert_eq!(lyrics.active_line_at_with_offset(1_000, 0), Some(0));
        // Positive offset delays lyrics: at 3s with +1s we still see line A.
        assert_eq!(lyrics.active_line_at_with_offset(3_000, 1_000), Some(0));
        assert_eq!(lyrics.active_line_at_with_offset(4_000, 1_000), Some(1));
        // Negative offset advances lyrics: at 2s with -1s we show the 3s line.
        assert_eq!(lyrics.active_line_at_with_offset(2_000, -1_000), Some(1));
        assert_eq!(lyrics.active_line_at_with_offset(500, 1_000), None);
        assert_eq!(clamp_lyric_offset(99_000), LYRIC_OFFSET_MAX_MS);
        assert_eq!(clamp_lyric_offset(-99_000), LYRIC_OFFSET_MIN_MS);
    }
}
