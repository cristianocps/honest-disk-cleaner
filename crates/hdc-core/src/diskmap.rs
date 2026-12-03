//! Mapa de disco: tamanhos agregados por diretório filho, calculados em
//! paralelo, para a visualização em treemap do app.

use std::path::{Path, PathBuf};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::scanner::dir_size;

/// Nó do mapa de disco (um nível por consulta — drill-down no frontend).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskMapNode {
    pub path: PathBuf,
    pub name: String,
    pub size_bytes: u64,
    pub is_dir: bool,
}

/// Lista os filhos imediatos de `dir` com tamanho agregado, ordenados do
/// maior para o menor. Diretórios têm o tamanho somado recursivamente;
/// arquivos são agrupados em um nó sintético `[arquivos]`.
/// Symlinks nunca são seguidos. Erros de leitura são pulados.
pub fn children_sizes(dir: &Path, top: usize) -> Result<Vec<DiskMapNode>> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut files_size = 0u64;
    let mut files_count = 0u64;

    let read = std::fs::read_dir(dir).map_err(crate::error::Error::io(dir.to_path_buf()))?;
    for entry in read.flatten() {
        let ft = match entry.file_type() {
            Ok(ft) => ft,
            Err(_) => continue,
        };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            dirs.push(entry.path());
        } else if let Ok(meta) = entry.metadata() {
            files_size += meta.len();
            files_count += 1;
        }
    }

    let mut nodes: Vec<DiskMapNode> = dirs
        .into_par_iter()
        .map(|path| {
            let (size, _) = dir_size(&path);
            DiskMapNode {
                name: path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string()),
                path,
                size_bytes: size,
                is_dir: true,
            }
        })
        .collect();

    if files_count > 0 {
        nodes.push(DiskMapNode {
            path: dir.to_path_buf(),
            name: format!("[arquivos soltos · {files_count}]"),
            size_bytes: files_size,
            is_dir: false,
        });
    }

    nodes.sort_by_key(|n| std::cmp::Reverse(n.size_bytes));
    nodes.truncate(top.max(1));
    Ok(nodes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn agrega_filhos_ordenados() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("grande/sub")).unwrap();
        fs::create_dir_all(root.join("pequeno")).unwrap();
        fs::write(root.join("grande/sub/a.bin"), vec![0u8; 4096]).unwrap();
        fs::write(root.join("pequeno/b.bin"), vec![0u8; 16]).unwrap();
        fs::write(root.join("solto.bin"), vec![0u8; 128]).unwrap();

        let nodes = children_sizes(root, 10).unwrap();
        assert_eq!(nodes.len(), 3);
        assert_eq!(nodes[0].name, "grande");
        assert_eq!(nodes[0].size_bytes, 4096);
        assert!(nodes[0].is_dir);
        assert_eq!(nodes[1].name, "[arquivos soltos · 1]");
        assert!(!nodes[1].is_dir);
        assert_eq!(nodes[2].name, "pequeno");
    }

    #[test]
    fn nao_segue_symlink() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("real")).unwrap();
        fs::write(root.join("real/x"), b"data").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("real"), root.join("link")).unwrap();

        let nodes = children_sizes(root, 10).unwrap();
        assert!(nodes.iter().all(|n| n.name != "link"));
    }
}
