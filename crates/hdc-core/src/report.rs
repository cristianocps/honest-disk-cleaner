use std::collections::BTreeMap;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::categories::{Category, CategoryKind};

/// Nível de risco de um achado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Risk {
    /// Regenerável/trivialmente recuperável — seguro remover.
    Safe,
    /// Provavelmente seguro, mas vale uma olhada.
    Review,
    /// Requer atenção — remoção pode ter efeitos colaterais.
    Caution,
}

impl Risk {
    pub fn label(self) -> &'static str {
        match self {
            Risk::Safe => "Seguro",
            Risk::Review => "Revisar",
            Risk::Caution => "Cautela",
        }
    }
}

/// Um achado individual: um caminho com tamanho agregado.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    /// Caminho absoluto do item (diretório ou arquivo).
    pub path: PathBuf,
    /// Categoria à qual pertence.
    pub category: CategoryKind,
    /// Tamanho total em bytes (agregado para diretórios).
    pub size_bytes: u64,
    /// Quantidade de arquivos contidos (1 para arquivos simples).
    pub file_count: u64,
    /// Risco associado à remoção.
    pub risk: Risk,
    /// Descrição curta do porquê foi detectado (ex.: regra que casou).
    pub reason: String,
    /// Identificador estável do tipo de achado (id da regra ou do alvo
    /// absoluto, ex.: "node-modules", "pnpm-store"). Usado pela GUI para
    /// ícones e por automações; `None` em relatórios antigos.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Para duplicatas: grupo de hash compartilhado.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duplicate_group: Option<u64>,
    /// Último acesso conhecido (quando relevante: grandes/antigos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_accessed: Option<DateTime<Utc>>,
    /// Dias sem modificação do projeto ao qual o artefato pertence
    /// (apenas dev-artifacts; `None` quando não aplicável).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stale_days: Option<u64>,
}

impl Finding {
    pub fn new(
        path: PathBuf,
        category: CategoryKind,
        size_bytes: u64,
        file_count: u64,
        risk: Risk,
        reason: impl Into<String>,
    ) -> Self {
        Finding {
            path,
            category,
            size_bytes,
            file_count,
            risk,
            reason: reason.into(),
            kind: None,
            duplicate_group: None,
            last_accessed: None,
            stale_days: None,
        }
    }

    /// Atribui o identificador estável do tipo de achado.
    pub fn with_kind(mut self, kind: impl Into<String>) -> Self {
        self.kind = Some(kind.into());
        self
    }

    /// Marca o achado como pertencente a um projeto parado há `days` dias.
    pub fn with_stale_days(mut self, days: u64) -> Self {
        self.stale_days = Some(days);
        self
    }
}

/// Resumo agregado de uma categoria.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategorySummary {
    pub category: Category,
    pub total_bytes: u64,
    pub item_count: usize,
    pub file_count: u64,
}

/// Relatório completo de um scan — consumido por CLI (JSON) e Tauri.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    /// Raízes varridas.
    pub roots: Vec<PathBuf>,
    /// Momento do scan.
    pub scanned_at: DateTime<Utc>,
    /// Achados individuais, ordenados por tamanho decrescente.
    pub findings: Vec<Finding>,
    /// Resumo por categoria (ordenado por tamanho decrescente).
    pub summaries: Vec<CategorySummary>,
    /// Total geral recuperável.
    pub total_bytes: u64,
}

impl Report {
    pub fn from_findings(roots: Vec<PathBuf>, mut findings: Vec<Finding>) -> Self {
        findings.sort_by(|a, b| {
            b.size_bytes
                .cmp(&a.size_bytes)
                .then_with(|| a.path.cmp(&b.path))
        });

        let mut by_category: BTreeMap<CategoryKind, (u64, usize, u64)> = BTreeMap::new();
        for f in &findings {
            let entry = by_category.entry(f.category).or_default();
            entry.0 += f.size_bytes;
            entry.1 += 1;
            entry.2 += f.file_count;
        }

        let mut summaries: Vec<CategorySummary> = by_category
            .into_iter()
            .map(
                |(kind, (total_bytes, item_count, file_count))| CategorySummary {
                    category: Category::from(kind),
                    total_bytes,
                    item_count,
                    file_count,
                },
            )
            .collect();
        summaries.sort_by_key(|s| std::cmp::Reverse(s.total_bytes));

        let total_bytes = findings.iter().map(|f| f.size_bytes).sum();

        Report {
            roots,
            scanned_at: Utc::now(),
            findings,
            summaries,
            total_bytes,
        }
    }

    pub fn filter_category(&self, kind: CategoryKind) -> Vec<&Finding> {
        self.findings
            .iter()
            .filter(|f| f.category == kind)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(path: &str, cat: CategoryKind, size: u64) -> Finding {
        Finding::new(PathBuf::from(path), cat, size, 1, Risk::Safe, "teste")
    }

    #[test]
    fn report_agrega_e_ordena() {
        let report = Report::from_findings(
            vec![PathBuf::from("/tmp")],
            vec![
                finding("/a", CategoryKind::DevArtifacts, 100),
                finding("/b", CategoryKind::DevArtifacts, 300),
                finding("/c", CategoryKind::Trash, 50),
            ],
        );

        assert_eq!(report.total_bytes, 450);
        assert_eq!(report.findings[0].path, PathBuf::from("/b"));
        assert_eq!(report.summaries.len(), 2);
        assert_eq!(
            report.summaries[0].category.kind,
            CategoryKind::DevArtifacts
        );
        assert_eq!(report.summaries[0].total_bytes, 400);
        assert_eq!(report.summaries[0].item_count, 2);
    }
}
