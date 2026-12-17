//! Execução de limpeza: lixeira por padrão, permanente opt-in, dry-run disponível.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::report::Finding;
use crate::safety;

/// Modo de remoção.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CleanMode {
    /// Apenas simula — nada é removido.
    DryRun,
    /// Move para a lixeira do sistema (padrão seguro).
    Trash,
    /// Remove permanentemente (opt-in explícito).
    Permanent,
}

/// Resultado da tentativa de limpeza de um item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanOutcome {
    pub path: PathBuf,
    pub size_bytes: u64,
    pub ok: bool,
    /// Mensagem de erro quando `ok == false`.
    pub error: Option<String>,
    /// Modo efetivamente aplicado.
    pub mode: CleanMode,
}

/// Limpa os achados selecionados. Itens protegidos são sempre recusados.
pub fn clean_items(findings: &[Finding], mode: CleanMode) -> Vec<CleanOutcome> {
    clean_items_with_progress(findings, mode, |_| {})
}

/// Igual a `clean_items`, mas chama `on_item` após cada item concluído —
/// usado pela GUI para animar o progresso item a item.
pub fn clean_items_with_progress(
    findings: &[Finding],
    mode: CleanMode,
    on_item: impl Fn(&CleanOutcome),
) -> Vec<CleanOutcome> {
    findings
        .iter()
        .map(|f| {
            let outcome = clean_one(f, mode);
            on_item(&outcome);
            outcome
        })
        .collect()
}

fn clean_one(finding: &Finding, mode: CleanMode) -> CleanOutcome {
    let base = CleanOutcome {
        path: finding.path.clone(),
        size_bytes: finding.size_bytes,
        ok: true,
        error: None,
        mode,
    };

    // Caminhos virtuais (containers/WSL) são resolvidos via CLI do runtime —
    // nunca passam pelo filesystem nem pela checagem de caminhos protegidos.
    let path_str = finding.path.to_string_lossy();
    if path_str.starts_with(crate::containers::VIRTUAL_PREFIX)
        || path_str.starts_with(crate::wsl::VIRTUAL_PREFIX)
    {
        return clean_virtual(&path_str, base);
    }

    if let Err(e) = safety::ensure_removable(&finding.path) {
        return CleanOutcome {
            ok: false,
            error: Some(e.to_string()),
            ..base
        };
    }

    match mode {
        CleanMode::DryRun => base,
        CleanMode::Trash => {
            if !finding.path.exists() {
                return CleanOutcome {
                    ok: false,
                    error: Some("caminho não existe".into()),
                    ..base
                };
            }
            match trash::delete(&finding.path) {
                Ok(()) => base,
                Err(e) => CleanOutcome {
                    ok: false,
                    error: Some(Error::Trash(e.to_string()).to_string()),
                    ..base
                },
            }
        }
        CleanMode::Permanent => match remove_permanent(&finding.path) {
            Ok(()) => base,
            Err(e) => CleanOutcome {
                ok: false,
                error: Some(e.to_string()),
                ..base
            },
        },
    }
}

/// Containers/WSL não têm "lixeira" — tanto Trash quanto Permanent executam a
/// limpeza nativa do runtime (`prune` / `rm` dentro da distro). Dry-run segue
/// sem efeito colateral.
fn clean_virtual(path: &str, base: CleanOutcome) -> CleanOutcome {
    if base.mode == CleanMode::DryRun {
        return base;
    }
    let result = if path.starts_with(crate::containers::VIRTUAL_PREFIX) {
        crate::containers::clean_virtual(path)
    } else {
        crate::wsl::clean_virtual(path)
    };
    match result {
        Ok(()) => base,
        Err(e) => CleanOutcome {
            ok: false,
            error: Some(e.to_string()),
            ..base
        },
    }
}

fn remove_permanent(path: &std::path::Path) -> Result<()> {
    let meta = std::fs::symlink_metadata(path).map_err(Error::io(path))?;
    if meta.is_dir() && !meta.is_symlink() {
        std::fs::remove_dir_all(path).map_err(Error::io(path))
    } else {
        std::fs::remove_file(path).map_err(Error::io(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::categories::CategoryKind;
    use crate::report::Risk;
    use std::fs;

    fn finding_for(path: PathBuf) -> Finding {
        Finding::new(path, CategoryKind::DevArtifacts, 10, 1, Risk::Safe, "teste")
    }

    #[test]
    fn dry_run_nao_remove() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("node_modules");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("x.js"), "x").unwrap();

        let out = clean_items(&[finding_for(dir.clone())], CleanMode::DryRun);
        assert!(out[0].ok);
        assert!(dir.exists(), "dry-run não pode remover nada");
    }

    #[test]
    fn caminho_protegido_recusado() {
        let out = clean_items(
            &[finding_for(PathBuf::from("/System"))],
            CleanMode::Permanent,
        );
        assert!(!out[0].ok);
        assert!(out[0].error.as_deref().unwrap().contains("protegido"));
    }

    #[test]
    fn permanente_remove_arquivo() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("grande.bin");
        fs::write(&file, vec![0u8; 16]).unwrap();

        let out = clean_items(&[finding_for(file.clone())], CleanMode::Permanent);
        assert!(out[0].ok);
        assert!(!file.exists());
    }

    #[test]
    fn permanente_remove_diretorio() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("target");
        fs::create_dir_all(dir.join("debug")).unwrap();
        fs::write(dir.join("debug/a.o"), "obj").unwrap();

        let out = clean_items(&[finding_for(dir.clone())], CleanMode::Permanent);
        assert!(out[0].ok);
        assert!(!dir.exists());
    }
}
