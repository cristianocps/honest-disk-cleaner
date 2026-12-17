//! Backend Tauri: expõe hdc-core ao frontend via comandos e eventos.

#[cfg(target_os = "macos")]
mod bookmarks;

use std::sync::{Arc, Mutex};

use hdc_core::{
    AppConfig, CategoryKind, CleanMode, CleanOutcome, CleanSource, CleanupRecord, DiskMapNode,
    Finding, Progress, Report, ScanOptions, Scanner, history, schedule,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

/// Estado global: progresso do scan em andamento (para cancelamento).
struct ScanState(Mutex<Option<Arc<Progress>>>);

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScanRequest {
    roots: Vec<String>,
    categories: Vec<String>,
    exclude_paths: Vec<String>,
    large_file_threshold_bytes: Option<u64>,
    old_file_days: Option<u64>,
    duplicate_min_bytes: Option<u64>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct CategoryInfo {
    id: &'static str,
    title: &'static str,
    description: &'static str,
    default_enabled: bool,
    opt_in: bool,
}

#[tauri::command]
fn get_categories() -> Vec<CategoryInfo> {
    CategoryKind::ALL
        .iter()
        .map(|k| CategoryInfo {
            id: k.id(),
            title: k.title(),
            description: k.description(),
            default_enabled: CategoryKind::DEFAULT_ENABLED.contains(k),
            opt_in: k.is_opt_in(),
        })
        .collect()
}

#[tauri::command]
fn get_default_roots() -> Vec<String> {
    hdc_core::scanner::default_roots()
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

#[tauri::command]
async fn start_scan(
    app: AppHandle,
    state: State<'_, ScanState>,
    request: ScanRequest,
) -> Result<Report, String> {
    let config = AppConfig::load();
    // Sem categorias explícitas no request, usa as categorias persistidas
    // nas configurações (o usuário pode desligar caches de pacotes, lixeira…).
    let categories: Vec<CategoryKind> = if request.categories.is_empty() {
        if config.categories.is_empty() {
            CategoryKind::DEFAULT_ENABLED.to_vec()
        } else {
            config.categories.clone()
        }
    } else {
        request
            .categories
            .iter()
            .map(|id| {
                CategoryKind::from_id(id).ok_or_else(|| format!("categoria desconhecida: {id}"))
            })
            .collect::<Result<_, _>>()?
    };

    let options = ScanOptions {
        roots: request.roots.into_iter().map(Into::into).collect(),
        categories,
        exclude_paths: request.exclude_paths.into_iter().map(Into::into).collect(),
        large_file_threshold_bytes: request
            .large_file_threshold_bytes
            .unwrap_or(config.large_file_mb * 1024 * 1024),
        old_file_days: request.old_file_days.unwrap_or(config.old_file_days),
        duplicate_min_bytes: request.duplicate_min_bytes.unwrap_or(1024 * 1024),
        ignore_patterns: config.ignore_patterns,
        stale_project_days: config.stale_project_days,
    };

    // Progresso: emite eventos "scan-progress" para a janela.
    let app_for_events = app.clone();
    let progress = Arc::new(Progress::new(move |ev: &hdc_core::ProgressEvent| {
        let _ = app_for_events.emit("scan-progress", ev);
    }));

    // Registra para cancelamento (substituindo scan anterior, se houver).
    {
        let mut guard = state.0.lock().map_err(|_| "estado de scan corrompido")?;
        if let Some(old) = guard.replace(progress.clone()) {
            old.cancel();
        }
    }

    let result = tauri::async_runtime::spawn_blocking(move || {
        Scanner::new(options).with_progress(progress).scan()
    })
    .await
    .map_err(|e| e.to_string())?;

    // Limpa o slot de progresso ao final.
    let _ = state.0.lock().map(|mut g| *g = None);

    match &result {
        Ok(report) => {
            let _ = app.emit("scan-complete", report.total_bytes);
        }
        Err(e) => {
            let _ = app.emit("scan-error", e.to_string());
        }
    }
    result.map_err(|e| e.to_string())
}

#[tauri::command]
fn cancel_scan(state: State<'_, ScanState>) -> Result<(), String> {
    let guard = state.0.lock().map_err(|_| "estado de scan corrompido")?;
    if let Some(p) = guard.as_ref() {
        p.cancel();
    }
    Ok(())
}

#[tauri::command]
async fn clean_selected(
    app: AppHandle,
    findings: Vec<Finding>,
    mode: String,
) -> Result<Vec<CleanOutcome>, String> {
    let mode = match mode.as_str() {
        "dry-run" => CleanMode::DryRun,
        "trash" => CleanMode::Trash,
        "permanent" => CleanMode::Permanent,
        other => return Err(format!("modo inválido: {other}")),
    };
    // Cada item concluído emite "clean-progress" — a GUI anima item a item.
    let app_for_events = app.clone();
    let outcomes = tauri::async_runtime::spawn_blocking(move || {
        hdc_core::clean_items_with_progress(&findings, mode, |outcome| {
            let _ = app_for_events.emit("clean-progress", outcome);
        })
    })
    .await
    .map_err(|e| e.to_string())?;
    if mode != CleanMode::DryRun {
        history::append_record(&CleanupRecord::new(CleanSource::Manual, mode, &outcomes));
    }
    Ok(outcomes)
}

// ------------------------------------------------------------------
// Config, agendamento, histórico, ignorados, aprovação pendente, treemap
// ------------------------------------------------------------------

#[tauri::command]
fn get_config() -> AppConfig {
    AppConfig::load()
}

#[tauri::command]
fn save_config(config: AppConfig) -> Result<(), String> {
    config.save().map_err(|e| e.to_string())
}

#[tauri::command]
fn install_schedule(config: AppConfig) -> Result<schedule::ScheduleStatus, String> {
    // App Sandbox (Mac App Store) não permite escrever LaunchAgents.
    if cfg!(feature = "mas") {
        return Err("agendamento indisponível na versão da Mac App Store".into());
    }
    config.save().map_err(|e| e.to_string())?;
    schedule::install(&config).map_err(|e| e.to_string())
}

#[tauri::command]
fn uninstall_schedule() -> Result<schedule::ScheduleStatus, String> {
    let mut config = AppConfig::load();
    config.schedule.enabled = false;
    let _ = config.save();
    schedule::uninstall().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_schedule_status() -> schedule::ScheduleStatus {
    schedule::status()
}

#[tauri::command]
fn get_history() -> Vec<hdc_core::CleanupRecord> {
    history::read_history()
}

/// Padrões de ignore persistidos (para a tela de configurações).
#[tauri::command]
fn add_ignore_pattern(pattern: String) -> Result<Vec<String>, String> {
    let mut config = AppConfig::load();
    if !config.ignore_patterns.contains(&pattern) {
        config.ignore_patterns.push(pattern);
        config.save().map_err(|e| e.to_string())?;
    }
    Ok(config.ignore_patterns)
}

#[tauri::command]
fn remove_ignore_pattern(pattern: String) -> Result<Vec<String>, String> {
    let mut config = AppConfig::load();
    config.ignore_patterns.retain(|p| p != &pattern);
    config.save().map_err(|e| e.to_string())?;
    Ok(config.ignore_patterns)
}

/// Relatório deixado por uma execução agendada aguardando aprovação.
#[tauri::command]
fn get_pending_report() -> Option<Report> {
    let path = hdc_core::paths::pending_report_path()?;
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

#[tauri::command]
fn clear_pending_report() -> Result<(), String> {
    if let Some(path) = hdc_core::paths::pending_report_path() {
        if path.exists() {
            std::fs::remove_file(path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Nós do mapa de disco (filhos de `dir` com tamanho agregado).
#[tauri::command]
async fn get_disk_map(dir: String, top: Option<usize>) -> Result<Vec<DiskMapNode>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        hdc_core::children_sizes(std::path::Path::new(&dir), top.unwrap_or(18))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

/// `true` quando compilado com `--features mas` (build da Mac App Store).
/// A GUI usa isso para esconder o agendamento e exigir concessão de pastas.
#[tauri::command]
fn is_mas_build() -> bool {
    cfg!(feature = "mas")
}

/// Persiste um security-scoped bookmark para uma pasta concedida via
/// NSOpenPanel. Chamar imediatamente após a escolha (acesso da sessão ativo).
#[tauri::command]
fn grant_scan_root(path: String) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        bookmarks::grant_root(std::path::Path::new(&path))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        Ok(())
    }
}

/// Restaura o acesso às pastas concedidas em sessões anteriores e retorna
/// os caminhos válidos.
#[tauri::command]
fn restore_scan_roots() -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        bookmarks::restore_roots()
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(ScanState(Mutex::new(None)))
        .invoke_handler(tauri::generate_handler![
            get_categories,
            get_default_roots,
            start_scan,
            cancel_scan,
            clean_selected,
            get_config,
            save_config,
            install_schedule,
            uninstall_schedule,
            get_schedule_status,
            get_history,
            add_ignore_pattern,
            remove_ignore_pattern,
            get_pending_report,
            clear_pending_report,
            get_disk_map,
            is_mas_build,
            grant_scan_root,
            restore_scan_roots,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao executar o Honest Disk Cleaner");
}
