//! Security-scoped bookmarks (macOS).
//!
//! Exigência do App Sandbox (Mac App Store): o acesso a pastas fora do
//! container só é concedido ao app quando o usuário as escolhe via
//! NSOpenPanel, e expira quando o processo termina. Para reabrir esse acesso
//! entre sessões, criamos um *bookmark* com security scope logo após a
//! escolha e o persistimos em disco; na sessão seguinte, resolvemos o
//! bookmark (o que já inicia o acesso implicitamente) e o recriamos quando
//! o sistema o marca como obsoleto ("stale").
//!
//! Persistência: `scan-root-bookmarks.json` no diretório de dados do app
//! (mapa caminho → bookmark em base64).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use objc2::AllocAnyThread;
use objc2::runtime::Bool;
use objc2_foundation::{
    NSData, NSDataBase64DecodingOptions, NSDataBase64EncodingOptions, NSString, NSURL,
    NSURLBookmarkCreationOptions, NSURLBookmarkResolutionOptions,
};

fn bookmarks_path() -> Option<PathBuf> {
    Some(hdc_core::paths::data_dir()?.join("scan-root-bookmarks.json"))
}

/// Cria um bookmark com security scope para `path` e o devolve em base64.
pub fn create_bookmark(path: &Path) -> Result<String, String> {
    let path_str = path
        .to_str()
        .ok_or_else(|| format!("caminho não-UTF8: {}", path.display()))?;
    let url = NSURL::fileURLWithPath_isDirectory(&NSString::from_str(path_str), true);
    let data = url
        .bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
            NSURLBookmarkCreationOptions::WithSecurityScope,
            None,
            None,
        )
        .map_err(|e| e.localizedDescription().to_string())?;
    Ok(data
        .base64EncodedStringWithOptions(NSDataBase64EncodingOptions(0))
        .to_string())
}

/// Resolve um bookmark e **inicia o acesso** ao recurso. O acesso vale até o
/// processo terminar — propositalmente não chamamos
/// `stopAccessingSecurityScopedResource`, pois os scans da sessão inteira
/// dependem dele.
///
/// Retorna `(caminho, stale)`; `stale` indica que o bookmark deve ser
/// recriado (o acesso desta sessão continua válido).
pub fn resolve_bookmark(b64: &str) -> Result<(PathBuf, bool), String> {
    let data = NSData::initWithBase64EncodedString_options(
        NSData::alloc(),
        &NSString::from_str(b64),
        NSDataBase64DecodingOptions(0),
    )
    .ok_or_else(|| "bookmark base64 inválido".to_string())?;
    let mut stale = Bool::new(false);
    let url = unsafe {
        NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(
            &data,
            NSURLBookmarkResolutionOptions::WithSecurityScope,
            None,
            &mut stale,
        )
    }
    .map_err(|e| e.localizedDescription().to_string())?;
    let path = url
        .path()
        .ok_or_else(|| "bookmark não é uma file URL".to_string())?
        .to_string();
    Ok((PathBuf::from(path), stale.as_bool()))
}

fn load_store() -> BTreeMap<String, String> {
    let Some(path) = bookmarks_path() else {
        return BTreeMap::new();
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_store(map: &BTreeMap<String, String>) -> Result<(), String> {
    let path = bookmarks_path().ok_or("diretório de dados indisponível")?;
    let raw = serde_json::to_string_pretty(map).map_err(|e| e.to_string())?;
    fs::write(path, raw).map_err(|e| e.to_string())
}

/// Registra uma pasta concedida pelo usuário: cria o bookmark e o persiste.
/// Deve ser chamado imediatamente após a escolha no NSOpenPanel, enquanto o
/// acesso desta sessão está ativo.
pub fn grant_root(path: &Path) -> Result<(), String> {
    let b64 = create_bookmark(path)?;
    let mut map = load_store();
    map.insert(path.to_string_lossy().into_owned(), b64);
    save_store(&map)
}

/// Restaura o acesso a todas as pastas previamente concedidas e retorna os
/// caminhos válidos. Bookmarks obsoletos são recriados; os irrecuperáveis
/// são descartados.
pub fn restore_roots() -> Vec<PathBuf> {
    let map = load_store();
    let mut next = BTreeMap::new();
    let mut roots = Vec::new();
    for (key, b64) in map {
        match resolve_bookmark(&b64) {
            Ok((resolved, stale)) => {
                let resolved_key = resolved.to_string_lossy().into_owned();
                let stored = if stale {
                    create_bookmark(&resolved).unwrap_or(b64)
                } else {
                    b64
                };
                next.insert(resolved_key, stored);
                roots.push(resolved);
            }
            Err(_) => {
                // Bookmark inválido ou recurso movido/apagado: descartado.
                let _ = key;
            }
        }
    }
    let _ = save_store(&next);
    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmark_roundtrip_cria_e_resolve() {
        let dir = std::env::temp_dir().join("hdc-bookmark-test");
        fs::create_dir_all(&dir).unwrap();

        let b64 = create_bookmark(&dir).expect("criar bookmark");
        assert!(!b64.is_empty());

        let (resolved, stale) = resolve_bookmark(&b64).expect("resolver bookmark");
        assert_eq!(resolved, dir.canonicalize().unwrap_or(dir.clone()));
        assert!(!stale, "bookmark recém-criado não deveria estar stale");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_bookmark_invalido_falha() {
        assert!(resolve_bookmark("isso-nao-e-base64!!!").is_err());
    }
}
