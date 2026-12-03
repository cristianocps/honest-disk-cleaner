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
/// protegida, ou ancestral de um caminho protegido.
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
    exact_hit || subtree_hit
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
}
