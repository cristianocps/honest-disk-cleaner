use serde::{Deserialize, Serialize};

/// Categoria de achados exibida para o usuário.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CategoryKind {
    /// Artefatos de build/dependências de projetos de desenvolvimento.
    DevArtifacts,
    /// Caches de gerenciadores de pacotes (npm, cargo, pip, …).
    PackageCaches,
    /// Caches do sistema operacional e de aplicativos.
    SystemCaches,
    /// Lixeira do sistema.
    Trash,
    /// Arquivos grandes (opt-in).
    LargeFiles,
    /// Arquivos antigos sem acesso recente (opt-in).
    OldFiles,
    /// Arquivos duplicados (opt-in).
    Duplicates,
    /// Artefatos de runtimes de container (Docker/Podman): cache de build,
    /// imagens sem uso e containers parados. Limpeza via CLI do runtime.
    Containers,
    /// Caches dentro de distros WSL2 (somente Windows).
    Wsl,
}

impl CategoryKind {
    pub const ALL: [CategoryKind; 9] = [
        CategoryKind::DevArtifacts,
        CategoryKind::PackageCaches,
        CategoryKind::SystemCaches,
        CategoryKind::Trash,
        CategoryKind::LargeFiles,
        CategoryKind::OldFiles,
        CategoryKind::Duplicates,
        CategoryKind::Containers,
        CategoryKind::Wsl,
    ];

    /// Categorias habilitadas por padrão (duplicatas/grandes/antigos são opt-in por performance).
    /// Containers/WSL só produzem achados quando o runtime existe na máquina.
    pub const DEFAULT_ENABLED: [CategoryKind; 6] = [
        CategoryKind::DevArtifacts,
        CategoryKind::PackageCaches,
        CategoryKind::SystemCaches,
        CategoryKind::Trash,
        CategoryKind::Containers,
        CategoryKind::Wsl,
    ];

    pub fn id(self) -> &'static str {
        match self {
            CategoryKind::DevArtifacts => "dev-artifacts",
            CategoryKind::PackageCaches => "package-caches",
            CategoryKind::SystemCaches => "system-caches",
            CategoryKind::Trash => "trash",
            CategoryKind::LargeFiles => "large-files",
            CategoryKind::OldFiles => "old-files",
            CategoryKind::Duplicates => "duplicates",
            CategoryKind::Containers => "containers",
            CategoryKind::Wsl => "wsl",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "dev-artifacts" => Some(CategoryKind::DevArtifacts),
            "package-caches" => Some(CategoryKind::PackageCaches),
            "system-caches" => Some(CategoryKind::SystemCaches),
            "trash" => Some(CategoryKind::Trash),
            "large-files" => Some(CategoryKind::LargeFiles),
            "old-files" => Some(CategoryKind::OldFiles),
            "duplicates" => Some(CategoryKind::Duplicates),
            "containers" => Some(CategoryKind::Containers),
            "wsl" => Some(CategoryKind::Wsl),
            _ => None,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            CategoryKind::DevArtifacts => "Artefatos de desenvolvimento",
            CategoryKind::PackageCaches => "Caches de gerenciadores de pacotes",
            CategoryKind::SystemCaches => "Caches do sistema",
            CategoryKind::Trash => "Lixeira",
            CategoryKind::LargeFiles => "Arquivos grandes",
            CategoryKind::OldFiles => "Arquivos antigos",
            CategoryKind::Duplicates => "Duplicatas",
            CategoryKind::Containers => "Containers (Docker/Podman)",
            CategoryKind::Wsl => "Caches do WSL",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            CategoryKind::DevArtifacts => {
                "node_modules, target, venv, dist e outros diretórios regeneráveis de projetos."
            }
            CategoryKind::PackageCaches => {
                "Caches locais de npm, pnpm, yarn, pip, cargo, go, maven e afins."
            }
            CategoryKind::SystemCaches => "Caches de aplicativos e do sistema operacional.",
            CategoryKind::Trash => "Itens na lixeira do sistema.",
            CategoryKind::LargeFiles => "Arquivos acima do limite de tamanho configurado.",
            CategoryKind::OldFiles => "Arquivos sem acesso há mais tempo que o limite configurado.",
            CategoryKind::Duplicates => "Arquivos com conteúdo idêntico (hash blake3).",
            CategoryKind::Containers => {
                "Cache de build, imagens sem uso e containers parados do Docker/Podman."
            }
            CategoryKind::Wsl => {
                "Caches de usuário e do apt dentro das distros WSL2 (somente Windows)."
            }
        }
    }

    /// Se a categoria é lenta e portanto opt-in por padrão.
    pub fn is_opt_in(self) -> bool {
        matches!(
            self,
            CategoryKind::LargeFiles | CategoryKind::OldFiles | CategoryKind::Duplicates
        )
    }
}

/// Metadados de uma categoria no relatório.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub kind: CategoryKind,
    pub title: String,
    pub description: String,
}

impl From<CategoryKind> for Category {
    fn from(kind: CategoryKind) -> Self {
        Category {
            kind,
            title: kind.title().to_string(),
            description: kind.description().to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_roundtrip() {
        for kind in CategoryKind::ALL {
            assert_eq!(CategoryKind::from_id(kind.id()), Some(kind));
        }
    }

    #[test]
    fn opt_in_categories_match_plan() {
        assert!(CategoryKind::Duplicates.is_opt_in());
        assert!(CategoryKind::LargeFiles.is_opt_in());
        assert!(CategoryKind::OldFiles.is_opt_in());
        assert!(!CategoryKind::DevArtifacts.is_opt_in());
    }
}
