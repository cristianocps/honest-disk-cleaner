//! Catálogo declarativo de regras de detecção.
//!
//! Cada regra casa um nome de diretório/arquivo e, opcionalmente, exige um
//! "marker" (arquivo irmão que confirma o contexto, ex.: `package.json` ao
//! lado de `node_modules`). Isso evita falsos positivos como um diretório
//! chamado `target` em um projeto que não é Rust.

use std::path::Path;

use crate::categories::CategoryKind;
use crate::report::Risk;

/// Uma regra de detecção baseada em nome + marker opcional.
#[derive(Debug, Clone)]
pub struct Rule {
    /// Identificador estável da regra (vira `Finding.kind`; usado pela GUI
    /// para escolher ícone e por automações).
    pub id: &'static str,
    /// Categoria produzida quando a regra casa.
    pub category: CategoryKind,
    /// Nomes exatos de diretório/arquivo que disparam a regra.
    pub names: &'static [&'static str],
    /// Markers: pelo menos um deve existir no diretório PAI (se `marker_in_parent`)
    /// ou dentro do próprio diretório. Vazio = sempre casa.
    pub markers: &'static [&'static str],
    /// Se true, o marker é procurado no pai; se false, dentro do próprio item.
    pub marker_in_parent: bool,
    /// Risco padrão atribuído.
    pub risk: Risk,
    /// Descrição amigável da regra (aparece no relatório).
    pub reason: &'static str,
    /// Se true, a regra só se aplica dentro de diretórios de projeto (não na home diretamente).
    pub requires_project_context: bool,
}

impl Rule {
    /// Verifica se a regra casa com `dir` (cujo nome é `name`).
    pub fn matches(&self, name: &str, dir: &Path, is_project: bool) -> bool {
        if !self.names.contains(&name) {
            return false;
        }
        if self.requires_project_context && !is_project {
            return false;
        }
        if self.markers.is_empty() {
            return true;
        }
        let marker_base = if self.marker_in_parent {
            dir.parent()
        } else {
            Some(dir)
        };
        marker_base
            .map(|base| self.markers.iter().any(|m| base.join(m).exists()))
            .unwrap_or(false)
    }
}

/// Regras de artefatos de desenvolvimento (M1).
pub const DEV_RULES: &[Rule] = &[
    Rule {
        id: "node-modules",
        category: CategoryKind::DevArtifacts,
        names: &["node_modules"],
        markers: &["package.json"],
        marker_in_parent: true,
        risk: Risk::Safe,
        reason: "dependências Node.js (reinstaláveis com npm/pnpm/yarn install)",
        requires_project_context: false,
    },
    Rule {
        id: "rust-target",
        category: CategoryKind::DevArtifacts,
        names: &["target"],
        markers: &["Cargo.toml"],
        marker_in_parent: true,
        risk: Risk::Safe,
        reason: "artefatos de build Rust (regenerados com cargo build)",
        requires_project_context: false,
    },
    Rule {
        id: "python-venv",
        category: CategoryKind::DevArtifacts,
        names: &["venv", ".venv"],
        markers: &["pyproject.toml", "requirements.txt", "setup.py", "Pipfile"],
        marker_in_parent: true,
        risk: Risk::Safe,
        reason: "ambiente virtual Python (recriável)",
        requires_project_context: false,
    },
    Rule {
        id: "python-bytecode",
        category: CategoryKind::DevArtifacts,
        names: &["__pycache__"],
        markers: &[],
        marker_in_parent: true,
        risk: Risk::Safe,
        reason: "bytecode Python cacheado",
        requires_project_context: false,
    },
    Rule {
        id: "frontend-build",
        category: CategoryKind::DevArtifacts,
        names: &[
            "dist",
            "build",
            ".next",
            ".nuxt",
            ".turbo",
            ".parcel-cache",
            "out",
        ],
        markers: &["package.json"],
        marker_in_parent: true,
        risk: Risk::Safe,
        reason: "saída de build frontend (regenerável)",
        requires_project_context: false,
    },
    Rule {
        id: "cocoapods",
        category: CategoryKind::DevArtifacts,
        names: &["Pods"],
        markers: &["Podfile"],
        marker_in_parent: true,
        risk: Risk::Safe,
        reason: "dependências CocoaPods (reinstaláveis com pod install)",
        requires_project_context: false,
    },
    Rule {
        id: "xcode-derived-data",
        category: CategoryKind::DevArtifacts,
        names: &["DerivedData"],
        markers: &[],
        marker_in_parent: true,
        risk: Risk::Review,
        reason: "dados de build do Xcode",
        requires_project_context: false,
    },
    Rule {
        id: "gradle-project-cache",
        category: CategoryKind::DevArtifacts,
        names: &[".gradle"],
        markers: &["build.gradle", "build.gradle.kts", "settings.gradle"],
        marker_in_parent: true,
        risk: Risk::Safe,
        reason: "cache de build Gradle do projeto",
        requires_project_context: false,
    },
    Rule {
        id: "python-tool-cache",
        category: CategoryKind::DevArtifacts,
        names: &[".pytest_cache", ".mypy_cache", ".ruff_cache"],
        markers: &[],
        marker_in_parent: true,
        risk: Risk::Safe,
        reason: "cache de ferramentas Python",
        requires_project_context: false,
    },
    Rule {
        id: "dart-tool",
        category: CategoryKind::DevArtifacts,
        names: &[".dart_tool", ".pub-cache"],
        markers: &["pubspec.yaml"],
        marker_in_parent: true,
        risk: Risk::Safe,
        reason: "artefatos Dart/Flutter do projeto",
        requires_project_context: false,
    },
    Rule {
        id: "php-vendor",
        category: CategoryKind::DevArtifacts,
        names: &["vendor"],
        markers: &["composer.json"],
        marker_in_parent: true,
        risk: Risk::Review,
        reason: "dependências PHP (reinstaláveis com composer install)",
        requires_project_context: false,
    },
    Rule {
        id: "zig-build",
        category: CategoryKind::DevArtifacts,
        names: &[".zig-cache", "zig-out"],
        markers: &["build.zig"],
        marker_in_parent: true,
        risk: Risk::Safe,
        reason: "artefatos de build Zig",
        requires_project_context: false,
    },
];

/// Todas as regras de walk (nome → diretório) conhecidas.
/// Regras de caches absolutos (package managers/sistema) vivem em `rules::absolute`.
pub fn walk_rules() -> &'static [Rule] {
    DEV_RULES
}

/// Caminhos absolutos de caches de gerenciadores de pacotes, resolvidos por OS.
/// Retorna (caminho, id, razão, risco). Só inclui caminhos que existem.
pub fn package_cache_paths() -> Vec<(std::path::PathBuf, &'static str, &'static str, Risk)> {
    let mut out: Vec<(std::path::PathBuf, &'static str, &'static str, Risk)> = Vec::new();
    let Some(dirs) = directories::BaseDirs::new() else {
        return out;
    };
    let home = dirs.home_dir();
    let cache = dirs.cache_dir();
    #[allow(unused_variables)]
    let data = dirs.data_dir();

    let mut push =
        |path: std::path::PathBuf, id: &'static str, reason: &'static str, risk: Risk| {
            if path.is_dir() {
                out.push((path, id, reason, risk));
            }
        };

    // npm / yarn / pnpm
    push(home.join(".npm"), "npm-cache", "cache do npm", Risk::Safe);
    push(
        home.join(".yarn/cache"),
        "yarn-cache",
        "cache do Yarn",
        Risk::Safe,
    );
    #[cfg(target_os = "macos")]
    push(
        home.join("Library/pnpm/store"),
        "pnpm-store",
        "store do pnpm",
        Risk::Safe,
    );
    #[cfg(target_os = "linux")]
    push(
        data.join("pnpm/store"),
        "pnpm-store",
        "store do pnpm",
        Risk::Safe,
    );
    #[cfg(target_os = "windows")]
    push(
        data.join("pnpm-store"),
        "pnpm-store",
        "store do pnpm",
        Risk::Safe,
    );

    // Python: pip / uv / poetry
    push(cache.join("pip"), "pip-cache", "cache do pip", Risk::Safe);
    push(cache.join("uv"), "uv-cache", "cache do uv", Risk::Safe);
    push(
        cache.join("pypoetry"),
        "poetry-cache",
        "cache do Poetry",
        Risk::Safe,
    );

    // Rust: cargo registry + caches do rustc
    push(
        home.join(".cargo/registry"),
        "cargo-registry",
        "registry cache do Cargo",
        Risk::Safe,
    );
    push(
        home.join(".cargo/git"),
        "cargo-git-cache",
        "cache git do Cargo",
        Risk::Safe,
    );
    push(
        cache.join("rustc"),
        "rustc-cache",
        "cache do rustc",
        Risk::Safe,
    );

    // Go
    push(
        home.join("go/pkg/mod"),
        "go-mod-cache",
        "module cache do Go",
        Risk::Safe,
    );

    // JVM: maven / gradle / sbt
    push(
        home.join(".m2/repository"),
        "maven-repository",
        "repositório local Maven",
        Risk::Review,
    );
    push(
        home.join(".gradle/caches"),
        "gradle-cache",
        "cache do Gradle",
        Risk::Safe,
    );
    push(
        home.join(".ivy2/cache"),
        "ivy-cache",
        "cache do Ivy/sbt",
        Risk::Safe,
    );

    // .NET
    push(
        home.join(".nuget/packages"),
        "nuget-cache",
        "cache do NuGet",
        Risk::Safe,
    );

    // Ruby / PHP
    push(
        home.join(".gem"),
        "gem-cache",
        "cache de gems Ruby",
        Risk::Review,
    );
    push(
        home.join(".composer/cache"),
        "composer-cache",
        "cache do Composer",
        Risk::Safe,
    );

    // Homebrew (macOS)
    #[cfg(target_os = "macos")]
    {
        push(
            home.join("Library/Caches/Homebrew"),
            "homebrew-cache",
            "cache do Homebrew",
            Risk::Safe,
        );
    }

    // Deno / Bun
    push(
        cache.join("deno"),
        "deno-cache",
        "cache do Deno",
        Risk::Safe,
    );
    push(
        home.join(".bun/install/cache"),
        "bun-cache",
        "cache do Bun",
        Risk::Safe,
    );

    out
}

/// Caminhos de caches de sistema/aplicativos por OS (lista curada).
/// Retorna (caminho, id, razão, risco).
pub fn system_cache_paths() -> Vec<(std::path::PathBuf, &'static str, &'static str, Risk)> {
    let mut out = Vec::new();
    let Some(dirs) = directories::BaseDirs::new() else {
        return out;
    };
    #[allow(unused_variables)]
    let home = dirs.home_dir();

    #[cfg(target_os = "macos")]
    {
        let caches = home.join("Library/Caches");
        if caches.is_dir() {
            out.push((
                caches,
                "app-caches",
                "caches de aplicativos (~/Library/Caches)",
                Risk::Review,
            ));
        }
        let logs = home.join("Library/Logs");
        if logs.is_dir() {
            out.push((
                logs,
                "app-logs",
                "logs de aplicativos (~/Library/Logs)",
                Risk::Review,
            ));
        }
    }

    #[cfg(target_os = "linux")]
    {
        let cache = dirs.cache_dir().to_path_buf();
        if cache.is_dir() {
            out.push((
                cache,
                "app-caches",
                "caches de aplicativos (~/.cache)",
                Risk::Review,
            ));
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(local) = dirs
            .data_local_dir()
            .parent()
            .map(|_| dirs.data_local_dir())
        {
            let temp = local.join("Temp");
            if temp.is_dir() {
                out.push((temp, "temp-files", "arquivos temporários", Risk::Review));
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn node_modules_casa_com_package_json_no_pai() {
        let tmp = tempfile::tempdir().unwrap();
        let proj = tmp.path().join("meu-projeto");
        let nm = proj.join("node_modules");
        fs::create_dir_all(&nm).unwrap();
        fs::write(proj.join("package.json"), "{}").unwrap();

        let rule = &DEV_RULES[0];
        assert!(rule.matches("node_modules", &nm, true));
    }

    #[test]
    fn node_modules_nao_casa_sem_marker() {
        let tmp = tempfile::tempdir().unwrap();
        let proj = tmp.path().join("pasta-qualquer");
        let nm = proj.join("node_modules");
        fs::create_dir_all(&nm).unwrap();

        let rule = &DEV_RULES[0];
        assert!(!rule.matches("node_modules", &nm, true));
    }

    #[test]
    fn target_casa_com_cargo_toml() {
        let tmp = tempfile::tempdir().unwrap();
        let proj = tmp.path().join("crate-rs");
        let target = proj.join("target");
        fs::create_dir_all(&target).unwrap();
        fs::write(proj.join("Cargo.toml"), "[package]").unwrap();

        let rule = DEV_RULES
            .iter()
            .find(|r| r.names.contains(&"target"))
            .unwrap();
        assert!(rule.matches("target", &target, true));
        assert!(!rule.matches("outro", &target, true));
    }

    #[test]
    fn venv_aceita_multiplos_markers() {
        let tmp = tempfile::tempdir().unwrap();
        let proj = tmp.path().join("py-proj");
        let venv = proj.join(".venv");
        fs::create_dir_all(&venv).unwrap();
        fs::write(proj.join("requirements.txt"), "requests").unwrap();

        let rule = DEV_RULES
            .iter()
            .find(|r| r.names.contains(&".venv"))
            .unwrap();
        assert!(rule.matches(".venv", &venv, true));
    }

    #[test]
    fn pycache_sem_marker_sempre_casa() {
        let tmp = tempfile::tempdir().unwrap();
        let pkg = tmp.path().join("pacote");
        let cache = pkg.join("__pycache__");
        fs::create_dir_all(&cache).unwrap();

        let rule = DEV_RULES
            .iter()
            .find(|r| r.names.contains(&"__pycache__"))
            .unwrap();
        assert!(rule.matches("__pycache__", &cache, true));
    }
}
