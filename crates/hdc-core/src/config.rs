//! Configuração persistente compartilhada entre CLI e GUI.

use std::fs;

use serde::{Deserialize, Serialize};

use crate::categories::CategoryKind;
use crate::paths;

/// Modo da limpeza agendada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ScheduleMode {
    /// Scan agendado gera relatório e notifica; usuário aprova no app.
    Notify,
    /// Limpa automaticamente apenas achados de risco "seguro" (lixeira).
    AutoSafe,
}

/// Configuração do agendamento semanal.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleConfig {
    pub enabled: bool,
    pub mode: ScheduleMode,
    /// Dia da semana (0 = domingo, 6 = sábado — convenção do launchd).
    pub weekday: u8,
    /// Hora do dia (0–23).
    pub hour: u8,
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        ScheduleConfig {
            enabled: false,
            mode: ScheduleMode::Notify,
            weekday: 0,
            hour: 9,
        }
    }
}

/// Configuração global do app.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub schedule: ScheduleConfig,
    /// Padrões glob ignorados em todo scan (ex.: `~/projeto/**`, `**/.venv`).
    #[serde(default)]
    pub ignore_patterns: Vec<String>,
    /// Limiar de "arquivo grande" em MB.
    #[serde(default = "default_large_file_mb")]
    pub large_file_mb: u64,
    /// Dias sem acesso para "arquivo antigo".
    #[serde(default = "default_old_file_days")]
    pub old_file_days: u64,
    /// Dias sem modificação para marcar projeto como "parado".
    #[serde(default = "default_stale_days")]
    pub stale_project_days: u64,
    /// Categorias usadas pelo agendador (e padrão de novos scans).
    #[serde(default = "default_categories")]
    pub categories: Vec<CategoryKind>,
    /// Idioma da interface (ex.: "en", "zh-CN"); None = seguir o sistema.
    #[serde(default)]
    pub locale: Option<String>,
}

fn default_large_file_mb() -> u64 {
    500
}
fn default_old_file_days() -> u64 {
    365
}
fn default_stale_days() -> u64 {
    90
}
fn default_categories() -> Vec<CategoryKind> {
    CategoryKind::DEFAULT_ENABLED.to_vec()
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            schedule: ScheduleConfig::default(),
            ignore_patterns: Vec::new(),
            large_file_mb: default_large_file_mb(),
            old_file_days: default_old_file_days(),
            stale_project_days: default_stale_days(),
            categories: default_categories(),
            locale: None,
        }
    }
}

impl AppConfig {
    /// Carrega a config do disco; retorna defaults se não existir ou falhar.
    pub fn load() -> Self {
        let Some(path) = paths::config_path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    /// Persiste a config no disco.
    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = paths::config_path() else {
            return Ok(());
        };
        let json = serde_json::to_string_pretty(self).expect("serialização da config");
        fs::write(path, json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_sobrevive_roundtrip() {
        let mut cfg = AppConfig::default();
        cfg.schedule.enabled = true;
        cfg.schedule.weekday = 3;
        cfg.schedule.hour = 22;
        cfg.ignore_patterns = vec!["~/segredo/**".into(), "**/.venv".into()];
        let json = serde_json::to_string(&cfg).unwrap();
        let back: AppConfig = serde_json::from_str(&json).unwrap();
        assert!(back.schedule.enabled);
        assert_eq!(back.schedule.weekday, 3);
        assert_eq!(back.schedule.hour, 22);
        assert_eq!(back.ignore_patterns.len(), 2);
        assert_eq!(back.stale_project_days, 90);
    }

    #[test]
    fn config_parcial_usa_defaults() {
        let back: AppConfig = serde_json::from_str(
            r#"{"schedule":{"enabled":true,"mode":"auto-safe","weekday":1,"hour":8}}"#,
        )
        .unwrap();
        assert_eq!(back.large_file_mb, 500);
        assert_eq!(back.old_file_days, 365);
        assert!(back.ignore_patterns.is_empty());
        assert_eq!(back.schedule.mode, ScheduleMode::AutoSafe);
    }
}
