//! Proteções contra remoção acidental.

use std::path::{Component, Path, PathBuf};

use crate::error::{Error, Result};

/// Caminhos exatos que jamais podem ser removidos, nem seus ancestrais.
/// (Os SUBDIRETÓRIOS destes caminhos são alvos válidos — ex.: pastas da home.)
fn protected_exact() -> Vec<PathBuf> {
    let mut v = vec![PathBuf::from("/")];
    if let Some(dirs) = directories::BaseDirs::new() {
        // A home em si nunca é alvo; seus subdiretórios, sim.
        v.push(dirs.home_dir().to_path_buf());
    }
    v
}

/// Subárvores inteiras protegidas — nada dentro pode ser removido.
fn protected_subtrees() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/System"),
        PathBuf::from("/usr"),
        PathBuf::from("/bin"),
        PathBuf::from("/sbin"),
        PathBuf::from("/etc"),
        PathBuf::from("/Library"),
        PathBuf::from("/Applications"),
        PathBuf::from("C:\\Windows"),
        PathBuf::from("C:\\Program Files"),
    ]
}

/// Verifica se `path` é protegido: caminho exato, dentro de subárvore
/// protegida, ancestral de um caminho protegido, ou contexto de instalação.
pub fn is_protected(path: &Path) -> bool {
    let canonical = normalize(path);
    let exact_hit = protected_exact().iter().any(|e| {
        let e = normalize(e);
        canonical == e || e.starts_with(&canonical)
    });
    let subtree_hit = protected_subtrees().iter().any(|s| {
        let s = normalize(s);
        canonical == s || canonical.starts_with(&s) || s.starts_with(&canonical)
    });
    exact_hit || subtree_hit || is_install_context(path)
}

/// Componentes (match exato) que marcam uma árvore de instalação gerenciada:
/// toolchains, gerenciadores de versão, prefixos de pacotes e diretórios de
/// apps do Windows. Um clone de projeto praticamente nunca usa esses nomes.
const INSTALL_COMPONENTS: &[&str] = &[
    // Gerenciadores de versão / toolchains (apps globais instalados aqui).
    ".nvm",
    ".volta",
    ".asdf",
    ".pyenv",
    ".rbenv",
    ".rustup",
    ".sdkman",
    ".gvm",
    // Composer global (~/.composer tem composer.json + vendor).
    ".composer",
    // Prefixos Homebrew (qualquer capitalização observada + linuxbrew).
    "homebrew",
    "Homebrew",
    "Cellar",
    "Caskroom",
    ".linuxbrew",
    // Instalações Windows (scoop: ~/scoop/apps).
    "Program Files",
    "Program Files (x86)",
    "scoop",
];

/// Sequências finais de componentes que marcam instalação gerenciada.
/// (Nomes genéricos demais para casar sozinhos — ex.: `pipx` pode ser um
/// clone de projeto, mas `~/.local/pipx` é sempre a instalação do pipx.)
const INSTALL_SUFFIXES: &[&[&str]] = &[
    &[".local", "pipx"],
    &[".local", "share", "uv", "tools"],
    &[".local", "share", "mise"],
    &[".local", "share", "pnpm", "global"],
    &[".bun", "install", "global"],
    &["Library", "pnpm", "global"],
    &["AppData", "Local", "Programs"],
    &["AppData", "Roaming", "npm", "node_modules"],
    &["usr", "local", "lib", "node_modules"],
    &["usr", "local", "n", "versions"],
    &[".local", "share", "flatpak", "app"],
    &[".config", "composer"],
    &[".yarn", "global"],
    &[".config", "yarn", "global"],
];

/// Verdadeiro se `path` está dentro de uma árvore de instalação de app ou
/// toolchain gerenciada (bundle `.app`, nvm, pipx, Homebrew, Program Files…).
///
/// Nesses locais, "pastas de dependência" (`node_modules`, `vendor`,
/// `__pycache__`, …) NÃO são lixo regenerável — são partes internas de um
/// app instalado, e removê-las quebra o app. Lógica pura de componentes;
/// não toca o filesystem e é barata o bastante para rodar por diretório
/// durante o walk.
pub fn is_install_context(path: &Path) -> bool {
    let comps: Vec<&str> = path
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => s.to_str(),
            _ => None,
        })
        .collect();
    let component_hit = comps
        .iter()
        .any(|c| c.ends_with(".app") || INSTALL_COMPONENTS.contains(c));
    if component_hit {
        return true;
    }
    INSTALL_SUFFIXES
        .iter()
        .any(|seq| comps.windows(seq.len()).any(|w| w == *seq))
}

/// Normaliza removendo `.` e resolvendo `..` lexicalmente (sem tocar o FS).
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Garante que o caminho pode ser alvo de limpeza.
pub fn ensure_removable(path: &Path) -> Result<()> {
    if is_protected(path) {
        return Err(Error::ProtectedPath(path.to_path_buf()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raiz_e_sistema_protegidos() {
        assert!(is_protected(Path::new("/")));
        assert!(is_protected(Path::new("/System")));
        assert!(is_protected(Path::new("/usr/bin")));
    }

    #[test]
    fn home_protegida_mas_subpasta_nao() {
        let home = directories::BaseDirs::new()
            .unwrap()
            .home_dir()
            .to_path_buf();
        assert!(is_protected(&home));
        assert!(!is_protected(&home.join("projeto/node_modules")));
    }

    #[test]
    fn normalizacao_resolve_dotdot() {
        let p = normalize(Path::new("/a/b/../c"));
        assert_eq!(p, PathBuf::from("/a/c"));
    }

    #[test]
    fn app_bundles_sao_contexto_de_instalacao() {
        assert!(is_install_context(Path::new(
            "/Applications/Slack.app/Contents/Resources/app/node_modules"
        )));
        assert!(is_install_context(Path::new(
            "/Users/x/Applications/Foo.app"
        )));
        // Helper aninhado dentro de outro bundle.
        assert!(is_install_context(Path::new(
            "/Applications/Docker.app/Contents/Resources/Helper.app/Contents/MacOS"
        )));
    }

    #[test]
    fn toolchains_e_instalacoes_globais_sao_contexto_de_instalacao() {
        assert!(is_install_context(Path::new(
            "/Users/x/.nvm/versions/node/v22.0.0/lib/node_modules/npm/node_modules"
        )));
        assert!(is_install_context(Path::new(
            "/opt/homebrew/Cellar/python@3.12"
        )));
        assert!(is_install_context(Path::new("/usr/local/Cellar/wget/1.21")));
        assert!(is_install_context(Path::new(
            "/Users/x/.local/pipx/venvs/ruff"
        )));
        assert!(is_install_context(Path::new(
            "/Users/x/.local/share/uv/tools/ruff/lib/python3.12/site-packages/__pycache__"
        )));
        assert!(is_install_context(Path::new(
            "/Users/x/Library/pnpm/global/5/node_modules"
        )));
        assert!(is_install_context(Path::new("/Users/x/.composer/vendor")));
        assert!(is_install_context(Path::new(
            "/c/Program Files/App/node_modules"
        )));
        assert!(is_install_context(Path::new(
            "/Users/x/scoop/apps/git/current/vendor"
        )));
    }

    #[test]
    fn projetos_normais_nao_sao_contexto_de_instalacao() {
        assert!(!is_install_context(Path::new(
            "/Users/x/dev/meu-app/node_modules"
        )));
        assert!(!is_install_context(Path::new("/Users/x/repos/pipx/vendor")));
        // Componente parecido mas não exato não casa.
        assert!(!is_install_context(Path::new(
            "/Users/x/dev/homebrew-tools/target"
        )));
        assert!(!is_install_context(Path::new("/tmp/meu.app2/data")));
    }

    #[test]
    fn contexto_de_instalacao_e_protegido_na_limpeza() {
        assert!(is_protected(Path::new(
            "/Users/x/.nvm/versions/node/v22.0.0/lib/node_modules"
        )));
        assert!(is_protected(Path::new(
            "/Users/x/Applications/Foo.app/Contents/Resources/app"
        )));
    }
}
