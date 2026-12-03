//! Caminhos de dados compartilhados entre CLI e app Tauri.
//!
//! Tudo vive sob o mesmo diretório de aplicação para que o agendador
//! (CLI), o app (GUI) e a linha de comando vejam a mesma config,
//! histórico e relatórios pendentes.

use std::fs;
use std::path::PathBuf;

/// Identificador único — igual ao `identifier` do tauri.conf.json.
const QUALIFIER: &str = "dev";
const ORGANIZATION: &str = "honestdiskcleaner";
const APPLICATION: &str = "app";

fn project_dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from(QUALIFIER, ORGANIZATION, APPLICATION)
}

/// Diretório de dados do app (criado se necessário).
/// macOS: `~/Library/Application Support/dev.honestdiskcleaner.app`.
pub fn data_dir() -> Option<PathBuf> {
    let dir = project_dirs().map(|p| p.data_dir().to_path_buf())?;
    fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

pub fn config_path() -> Option<PathBuf> {
    Some(data_dir()?.join("config.json"))
}

pub fn history_path() -> Option<PathBuf> {
    Some(data_dir()?.join("history.jsonl"))
}

/// Relatório de scan agendado aguardando aprovação do usuário no app.
pub fn pending_report_path() -> Option<PathBuf> {
    Some(data_dir()?.join("pending-report.json"))
}

/// Plist do LaunchAgent responsável pela execução agendada (macOS).
#[cfg(target_os = "macos")]
pub fn launch_agent_path() -> Option<PathBuf> {
    let home = directories::BaseDirs::new()?.home_dir().to_path_buf();
    Some(
        home.join("Library/LaunchAgents")
            .join("dev.honestdiskcleaner.scheduler.plist"),
    )
}

/// Fora do macOS não existe LaunchAgent.
#[cfg(not(target_os = "macos"))]
pub fn launch_agent_path() -> Option<PathBuf> {
    None
}

/// Label do LaunchAgent (também usado em `launchctl`).
pub const LAUNCH_AGENT_LABEL: &str = "dev.honestdiskcleaner.scheduler";
