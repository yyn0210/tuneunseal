//! Append-only JSON-lines audit log for plugin host activity.
//!
//! Every HTTP request, file operation, secret/config access, install,
//! uninstall, grant change and CLI dispatch records one line under
//! `<data_dir>/plugin-audit.log`. The log rotates at 2 MiB to
//! `plugin-audit.log.1` (one backup kept). Values of secrets and file
//! contents are never written to the log.

use crate::model::now_ms;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

/// Rotate the audit log once it exceeds this size.
pub const MAX_AUDIT_LOG_BYTES: u64 = 2 * 1024 * 1024;
/// Maximum number of distinct audit entries returned by recent queries.
pub const DEFAULT_AUDIT_LIMIT: usize = 200;
const MAX_FIELD_CHARS: usize = 512;

/// One audit log line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEntry {
    pub ts_ms: u64,
    pub plugin_id: String,
    /// Event category: `http`, `file_read`, `file_write`, `file_list`,
    /// `config_get`, `secret_get`, `install`, `uninstall`, `grants`, `cli`.
    pub event: String,
    /// Host, path, config key, command name or plugin id.
    pub target: String,
    /// Decision/outcome: `allow`, `ask_allowed`, `deny`, `blocked`, `error`, `ok`.
    pub decision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl AuditEntry {
    pub fn new(
        plugin_id: impl Into<String>,
        event: impl Into<String>,
        target: impl Into<String>,
        decision: impl Into<String>,
    ) -> Self {
        Self {
            ts_ms: now_ms(),
            plugin_id: plugin_id.into(),
            event: event.into(),
            target: truncate_field(&target.into()),
            decision: decision.into(),
            detail: None,
        }
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(truncate_field(&detail.into()));
        self
    }
}

fn truncate_field(text: &str) -> String {
    if text.chars().count() <= MAX_FIELD_CHARS {
        return text.to_string();
    }
    let mut out: String = text.chars().take(MAX_FIELD_CHARS).collect();
    out.push('…');
    out
}

/// File-backed audit log; cheap to clone and safe to share across threads.
#[derive(Clone, Debug)]
pub struct AuditLog {
    data_dir: PathBuf,
}

impl AuditLog {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
        }
    }

    pub fn log_path(&self) -> PathBuf {
        self.data_dir.join("plugin-audit.log")
    }

    fn backup_path(&self) -> PathBuf {
        self.data_dir.join("plugin-audit.log.1")
    }

    /// Append one entry. Logging errors are ignored: auditing must never
    /// break a plugin operation, and the caller has no recovery action.
    pub fn record(&self, entry: AuditEntry) {
        let _ = self.append(&entry);
    }

    fn append(&self, entry: &AuditEntry) -> std::io::Result<()> {
        fs::create_dir_all(&self.data_dir)?;
        let path = self.log_path();
        if let Ok(meta) = fs::metadata(&path) {
            if meta.len() >= MAX_AUDIT_LOG_BYTES {
                let backup = self.backup_path();
                let _ = fs::remove_file(&backup);
                let _ = fs::rename(&path, backup);
            }
        }
        let line = serde_json::to_string(entry)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;
        writeln!(file, "{line}")?;
        Ok(())
    }

    /// Read up to `limit` most recent parseable entries (oldest first).
    /// Corrupt lines are skipped.
    pub fn recent(&self, limit: usize) -> Vec<AuditEntry> {
        let limit = if limit == 0 {
            DEFAULT_AUDIT_LIMIT
        } else {
            limit.min(2000)
        };
        let path = self.log_path();
        let Ok(text) = fs::read_to_string(&path) else {
            return Vec::new();
        };
        let mut entries: Vec<AuditEntry> = text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .filter_map(|line| serde_json::from_str::<AuditEntry>(line).ok())
            .collect();
        if entries.len() > limit {
            entries.drain(0..entries.len() - limit);
        }
        entries
    }

    /// Remove the current and backup log files (used by tests/maintenance).
    pub fn clear(&self) {
        let _ = fs::remove_file(self.log_path());
        let _ = fs::remove_file(self.backup_path());
    }

    pub fn is_empty(&self) -> bool {
        match fs::metadata(self.log_path()) {
            Ok(meta) => meta.len() == 0,
            Err(_) => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn audit_appends_and_reads_recent() {
        let dir = TempDir::new().unwrap();
        let log = AuditLog::new(dir.path());
        assert!(log.is_empty());
        for i in 0..5 {
            log.record(AuditEntry::new(
                "demo",
                "http",
                format!("example.com/{i}"),
                "allow",
            ));
        }
        let recent = log.recent(3);
        assert_eq!(recent.len(), 3);
        assert_eq!(recent[0].target, "example.com/2");
        assert_eq!(recent[2].target, "example.com/4");
        assert!(log.recent(10).iter().all(|e| e.plugin_id == "demo"));
    }

    #[test]
    fn audit_skips_corrupt_lines_and_truncates_fields() {
        let dir = TempDir::new().unwrap();
        let log = AuditLog::new(dir.path());
        log.record(AuditEntry::new("p", "file_read", "x".repeat(900), "allow"));
        {
            let path = log.log_path();
            let mut file = OpenOptions::new().append(true).open(&path).unwrap();
            writeln!(file, "not json").unwrap();
        }
        let entries = log.recent(10);
        assert_eq!(entries.len(), 1);
        assert!(entries[0].target.chars().count() <= MAX_FIELD_CHARS + 1);
    }
}
