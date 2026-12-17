//! Honest Disk Cleaner — núcleo de scan, categorização e limpeza segura.
//!
//! A mesma engine é consumida pelo CLI (`hdc-cli`) e pelo app Tauri.

pub mod categories;
pub mod clean;
pub mod config;
pub mod containers;
pub mod diskmap;
pub mod error;
pub mod history;
pub mod notify;
pub mod paths;
pub mod progress;
pub mod report;
pub mod rules;
pub mod safety;
pub mod scanner;
pub mod schedule;
pub mod wsl;

pub use categories::{Category, CategoryKind};
pub use clean::{CleanMode, CleanOutcome, clean_items, clean_items_with_progress};
pub use config::{AppConfig, ScheduleConfig, ScheduleMode};
pub use diskmap::{DiskMapNode, children_sizes};
pub use error::Error;
pub use history::{CleanSource, CleanupRecord};
pub use progress::{Progress, ProgressEvent, ProgressSink, ScanPhase};
pub use report::{Finding, Report, Risk};
pub use scanner::{ScanOptions, Scanner, build_ignore_set};
