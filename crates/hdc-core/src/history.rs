//! Histórico de limpezas — um registro JSONL por execução, compartilhado
//! entre CLI, agendador e app.

use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::clean::CleanMode;
use crate::paths;

/// Origem da limpeza.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CleanSource {
    Manual,
    Scheduled,
}

/// Registro de uma execução de limpeza.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupRecord {
    pub timestamp: DateTime<Utc>,
    pub source: CleanSource,
    pub mode: CleanMode,
    pub items: usize,
    pub succeeded: usize,
    pub bytes_freed: u64,
}

impl CleanupRecord {
    pub fn new(
        source: CleanSource,
        mode: CleanMode,
        outcomes: &[crate::clean::CleanOutcome],
    ) -> Self {
        let ok: Vec<_> = outcomes.iter().filter(|o| o.ok).collect();
        CleanupRecord {
            timestamp: Utc::now(),
            source,
            mode,
            items: outcomes.len(),
            succeeded: ok.len(),
            bytes_freed: ok.iter().map(|o| o.size_bytes).sum(),
        }
    }
}

/// Acrescenta um registro ao histórico (falha silenciosa — nunca quebra a limpeza).
pub fn append_record(record: &CleanupRecord) {
    let Some(path) = paths::history_path() else {
        return;
    };
    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    if let Ok(json) = serde_json::to_string(record) {
        let _ = writeln!(file, "{json}");
    }
}

/// Lê o histórico inteiro (mais antigo → mais recente).
pub fn read_history() -> Vec<CleanupRecord> {
    let Some(path) = paths::history_path() else {
        return Vec::new();
    };
    let Ok(file) = fs::File::open(path) else {
        return Vec::new();
    };
    BufReader::new(file)
        .lines()
        .map_while(std::result::Result::ok)
        .filter_map(|line| serde_json::from_str(&line).ok())
        .collect()
}

/// Total liberado em todo o histórico.
pub fn total_freed(records: &[CleanupRecord]) -> u64 {
    records
        .iter()
        .filter(|r| r.mode != CleanMode::DryRun)
        .map(|r| r.bytes_freed)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clean::CleanOutcome;

    #[test]
    fn record_resume_outcomes() {
        let outcomes = vec![
            CleanOutcome {
                path: "/a".into(),
                size_bytes: 100,
                ok: true,
                error: None,
                mode: CleanMode::Trash,
            },
            CleanOutcome {
                path: "/b".into(),
                size_bytes: 50,
                ok: false,
                error: Some("falhou".into()),
                mode: CleanMode::Trash,
            },
        ];
        let rec = CleanupRecord::new(CleanSource::Manual, CleanMode::Trash, &outcomes);
        assert_eq!(rec.items, 2);
        assert_eq!(rec.succeeded, 1);
        assert_eq!(rec.bytes_freed, 100);
    }

    #[test]
    fn total_freed_ignora_dry_run() {
        let mk = |mode, bytes| CleanupRecord {
            timestamp: Utc::now(),
            source: CleanSource::Manual,
            mode,
            items: 1,
            succeeded: 1,
            bytes_freed: bytes,
        };
        let records = vec![
            mk(CleanMode::Trash, 100),
            mk(CleanMode::DryRun, 999),
            mk(CleanMode::Permanent, 50),
        ];
        assert_eq!(total_freed(&records), 150);
    }
}
