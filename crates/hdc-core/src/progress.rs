use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

/// Fase atual do scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ScanPhase {
    /// Detectando raízes e preparando regras.
    Preparing,
    /// Caminhando a árvore de diretórios.
    Walking,
    /// Agregando tamanhos dos achados.
    Sizing,
    /// Hash de duplicatas.
    Hashing,
    /// Finalizado.
    Done,
}

/// Evento de progresso emitido durante o scan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressEvent {
    pub phase: ScanPhase,
    /// Caminho atualmente processado (amostra para UI).
    pub current_path: Option<String>,
    /// Diretórios visitados até agora.
    pub dirs_visited: u64,
    /// Arquivos visitados até agora.
    pub files_visited: u64,
    /// Achados acumulados.
    pub findings: u64,
}

impl ProgressEvent {
    pub fn new(phase: ScanPhase) -> Self {
        ProgressEvent {
            phase,
            current_path: None,
            dirs_visited: 0,
            files_visited: 0,
            findings: 0,
        }
    }
}

/// Destino dos eventos de progresso (callback para Tauri, indicatif no CLI, ou no-op).
pub trait ProgressSink: Send + Sync {
    fn emit(&self, event: &ProgressEvent);
}

impl<F: Fn(&ProgressEvent) + Send + Sync> ProgressSink for F {
    fn emit(&self, event: &ProgressEvent) {
        self(event)
    }
}

/// Sink que descarta eventos — padrão quando progresso não interessa.
pub struct NoopSink;
impl ProgressSink for NoopSink {
    fn emit(&self, _: &ProgressEvent) {}
}

/// Progresso compartilhado com contadores atômicos + suporte a cancelamento.
pub struct Progress {
    sink: Box<dyn ProgressSink>,
    pub dirs_visited: std::sync::atomic::AtomicU64,
    pub files_visited: std::sync::atomic::AtomicU64,
    pub findings: std::sync::atomic::AtomicU64,
    phase: std::sync::Mutex<ScanPhase>,
    cancelled: AtomicBool,
    /// Intervalo de emissão (a cada N diretórios) para não inundar a UI.
    emit_every: u64,
}

impl Default for Progress {
    fn default() -> Self {
        Self::noop()
    }
}

impl Progress {
    pub fn new(sink: impl ProgressSink + 'static) -> Self {
        Progress {
            sink: Box::new(sink),
            dirs_visited: Default::default(),
            files_visited: Default::default(),
            findings: Default::default(),
            phase: std::sync::Mutex::new(ScanPhase::Preparing),
            cancelled: AtomicBool::new(false),
            emit_every: 64,
        }
    }

    pub fn noop() -> Self {
        Self::new(NoopSink)
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    pub fn set_phase(&self, phase: ScanPhase) {
        *self.phase.lock().unwrap() = phase;
        self.emit(None);
    }

    pub fn inc_dir(&self, current: Option<String>) {
        let n = self.dirs_visited.fetch_add(1, Ordering::Relaxed) + 1;
        if n % self.emit_every == 0 {
            self.emit(current);
        }
    }

    /// Igual a `inc_dir`, mas só constrói o caminho quando o evento é de fato
    /// emitido — evita uma alocação de String por diretório no caminho quente.
    pub fn inc_dir_lazy(&self, current: impl FnOnce() -> Option<String>) {
        let n = self.dirs_visited.fetch_add(1, Ordering::Relaxed) + 1;
        if n % self.emit_every == 0 {
            self.emit(current());
        }
    }

    pub fn inc_files(&self, n: u64) {
        self.files_visited.fetch_add(n, Ordering::Relaxed);
    }

    pub fn inc_findings(&self) {
        self.findings.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_findings_n(&self, n: u64) {
        self.findings.fetch_add(n, Ordering::Relaxed);
    }

    pub fn emit(&self, current: Option<String>) {
        let phase = *self.phase.lock().unwrap();
        self.sink.emit(&ProgressEvent {
            phase,
            current_path: current,
            dirs_visited: self.dirs_visited.load(Ordering::Relaxed),
            files_visited: self.files_visited.load(Ordering::Relaxed),
            findings: self.findings.load(Ordering::Relaxed),
        });
    }
}

impl Clone for Progress {
    fn clone(&self) -> Self {
        // Progresso é compartilhado via Arc no scanner; Clone só existe para sinks noop.
        Self::noop()
    }
}

pub type SharedProgress = Arc<Progress>;
