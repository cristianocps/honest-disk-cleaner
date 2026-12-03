//! Agendamento semanal via LaunchAgent do macOS.
//!
//! `install` escreve um plist em `~/Library/LaunchAgents` que executa
//! `hdc schedule run` no dia/hora configurados. `run` é o ponto de entrada
//! executado pelo launchd: varre, e conforme o modo notifica para aprovação
//! ou limpa automaticamente os achados seguros.
//!
//! Fora do macOS, `install`/`uninstall` retornam erro e `run_scheduled`
//! executa o scan normalmente (sem notificação de sistema).

use std::fs;
use std::path::PathBuf;

#[cfg(target_os = "macos")]
use std::process::Command;

use crate::clean::clean_items;
use crate::config::{AppConfig, ScheduleMode};
use crate::error::{Error, Result};
use crate::history::{self, CleanSource, CleanupRecord};
use crate::notify::notify;
use crate::paths;
use crate::report::Risk;
use crate::scanner::{ScanOptions, Scanner};

/// Status atual do agendamento.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleStatus {
    pub installed: bool,
    pub plist_path: Option<PathBuf>,
    pub binary: Option<PathBuf>,
}

/// Instala (ou atualiza) o LaunchAgent com base na config atual.
/// Fora do macOS retorna `Error::Config` (agendamento é exclusivo do macOS).
#[cfg(not(target_os = "macos"))]
pub fn install(_config: &AppConfig) -> Result<ScheduleStatus> {
    Err(Error::Config(
        "agendamento semanal é suportado apenas no macOS (LaunchAgent)".into(),
    ))
}

#[cfg(target_os = "macos")]
pub fn install(config: &AppConfig) -> Result<ScheduleStatus> {
    let plist_path = paths::launch_agent_path()
        .ok_or_else(|| Error::Config("não foi possível localizar ~/Library/LaunchAgents".into()))?;
    let binary = std::env::current_exe().map_err(|e| Error::Config(e.to_string()))?;

    if let Some(parent) = plist_path.parent() {
        fs::create_dir_all(parent).map_err(|e| Error::Config(e.to_string()))?;
    }

    let plist = render_plist(&binary, config.schedule.weekday, config.schedule.hour);
    fs::write(&plist_path, plist).map_err(|e| Error::Config(e.to_string()))?;

    // Recarrega o agent (ignora erro se ainda não estava carregado).
    let _ = bootout(&plist_path);
    let status = Command::new("launchctl")
        .args(["bootstrap", "gui"])
        .arg(format!(
            "{}/{}",
            unsafe { libc_getuid() },
            plist_path.display()
        ))
        .output();

    // Fallback: `launchctl load` (mais tolerante a variações de macOS).
    if status.map(|s| !s.status.success()).unwrap_or(true) {
        let _ = Command::new("launchctl")
            .args(["load"])
            .arg(&plist_path)
            .output();
    }

    Ok(ScheduleStatus {
        installed: true,
        plist_path: Some(plist_path),
        binary: Some(binary),
    })
}

/// Remove o LaunchAgent. Fora do macOS retorna `Error::Config`.
#[cfg(not(target_os = "macos"))]
pub fn uninstall() -> Result<ScheduleStatus> {
    Err(Error::Config(
        "agendamento semanal é suportado apenas no macOS (LaunchAgent)".into(),
    ))
}

#[cfg(target_os = "macos")]
pub fn uninstall() -> Result<ScheduleStatus> {
    let Some(plist_path) = paths::launch_agent_path() else {
        return Ok(ScheduleStatus {
            installed: false,
            plist_path: None,
            binary: None,
        });
    };
    if plist_path.exists() {
        let _ = bootout(&plist_path);
        let _ = Command::new("launchctl")
            .args(["unload"])
            .arg(&plist_path)
            .output();
        fs::remove_file(&plist_path).map_err(|e| Error::Config(e.to_string()))?;
    }
    Ok(ScheduleStatus {
        installed: false,
        plist_path: Some(plist_path),
        binary: None,
    })
}

/// Consulta se o agent está instalado (fora do macOS: nunca instalado).
pub fn status() -> ScheduleStatus {
    #[cfg(not(target_os = "macos"))]
    {
        ScheduleStatus {
            installed: false,
            plist_path: None,
            binary: std::env::current_exe().ok(),
        }
    }
    #[cfg(target_os = "macos")]
    {
        status_macos()
    }
}

#[cfg(target_os = "macos")]
fn status_macos() -> ScheduleStatus {
    let plist_path = paths::launch_agent_path();
    ScheduleStatus {
        installed: plist_path.as_ref().map(|p| p.exists()).unwrap_or(false),
        plist_path,
        binary: std::env::current_exe().ok(),
    }
}

#[cfg(target_os = "macos")]
fn bootout(plist_path: &std::path::Path) -> std::io::Result<std::process::Output> {
    Command::new("launchctl")
        .args(["bootout", "gui"])
        .arg(format!(
            "{}/{}",
            unsafe { libc_getuid() },
            plist_path.display()
        ))
        .output()
}

#[cfg(target_os = "macos")]
unsafe fn libc_getuid() -> u32 {
    unsafe { libc::getuid() }
}

/// Renderiza o plist do LaunchAgent com StartCalendarInterval semanal.
#[cfg(target_os = "macos")]
fn render_plist(binary: &std::path::Path, weekday: u8, hour: u8) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{label}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{binary}</string>
        <string>schedule</string>
        <string>run</string>
        <string>--quiet</string>
    </array>
    <key>StartCalendarInterval</key>
    <dict>
        <key>Weekday</key>
        <integer>{weekday}</integer>
        <key>Hour</key>
        <integer>{hour}</integer>
        <key>Minute</key>
        <integer>0</integer>
    </dict>
    <key>RunAtLoad</key>
    <false/>
    <key>StandardOutPath</key>
    <string>/tmp/hdc-scheduler.log</string>
    <key>StandardErrorPath</key>
    <string>/tmp/hdc-scheduler.log</string>
</dict>
</plist>
"#,
        label = paths::LAUNCH_AGENT_LABEL,
        binary = binary.display(),
        weekday = weekday,
        hour = hour,
    )
}

/// Ponto de entrada executado pelo launchd (e testável via `hdc schedule run`).
///
/// - Modo `notify`: salva relatório pendente + notifica para aprovação no app.
/// - Modo `auto-safe`: limpa só achados de risco seguro (lixeira), registra
///   histórico e notifica o total liberado.
pub fn run_scheduled() -> Result<()> {
    let config = AppConfig::load();

    let options = ScanOptions {
        categories: config.categories.clone(),
        exclude_paths: Vec::new(),
        ignore_patterns: config.ignore_patterns.clone(),
        large_file_threshold_bytes: config.large_file_mb * 1024 * 1024,
        old_file_days: config.old_file_days,
        stale_project_days: config.stale_project_days,
        ..Default::default()
    };

    let report = Scanner::new(options).scan()?;

    if report.findings.is_empty() {
        notify(
            "Fucking Honest Disk Cleaner",
            "Scan agendado concluído — nada para limpar. Disco em dia.",
        );
        return Ok(());
    }

    match config.schedule.mode {
        ScheduleMode::Notify => {
            if let Some(path) = paths::pending_report_path() {
                let json = serde_json::to_string_pretty(&report)
                    .map_err(|e| Error::Config(e.to_string()))?;
                fs::write(path, json).map_err(|e| Error::Config(e.to_string()))?;
            }
            notify(
                "Fucking Honest Disk Cleaner",
                &format!(
                    "Scan agendado: {} recuperáveis em {} itens. Abra o app para aprovar.",
                    humansize::format_size(report.total_bytes, humansize::BINARY),
                    report.findings.len(),
                ),
            );
        }
        ScheduleMode::AutoSafe => {
            let safe: Vec<_> = report
                .findings
                .iter()
                .filter(|f| f.risk == Risk::Safe)
                .cloned()
                .collect();
            if safe.is_empty() {
                return Ok(());
            }
            let outcomes = clean_items(&safe, crate::clean::CleanMode::Trash);
            let record = CleanupRecord::new(
                CleanSource::Scheduled,
                crate::clean::CleanMode::Trash,
                &outcomes,
            );
            history::append_record(&record);
            notify(
                "Fucking Honest Disk Cleaner",
                &format!(
                    "Limpeza agendada: {} liberados ({} itens seguros, na lixeira).",
                    humansize::format_size(record.bytes_freed, humansize::BINARY),
                    record.succeeded,
                ),
            );
        }
    }

    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn plist_contem_label_e_calendario() {
        let plist = render_plist(std::path::Path::new("/usr/local/bin/hdc"), 3, 22);
        assert!(plist.contains(paths::LAUNCH_AGENT_LABEL));
        assert!(plist.contains("<key>Weekday</key>\n        <integer>3</integer>"));
        assert!(plist.contains("<integer>22</integer>"));
        assert!(plist.contains("schedule"));
    }
}
