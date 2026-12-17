//! Limpeza de caches dentro de distros WSL2 (somente Windows).
//!
//! Mede e limpa executando comandos dentro de cada distro via `wsl.exe`:
//! - `~/.cache` do usuário padrão (seguro, regenerado);
//! - cache do apt (`apt-get clean`, requer root quando disponível).
//!
//! Os achados usam caminhos virtuais `hdc://wsl/<distro>/<alvo>` e são
//! resolvidos de volta para comandos na limpeza (`clean_virtual`).
//! Em sistemas não-Windows o módulo compila mas nunca produz achados.

use std::path::PathBuf;

use crate::categories::CategoryKind;
use crate::error::{Error, Result};
use crate::report::{Finding, Risk};

/// Prefixo dos caminhos virtuais desta categoria.
pub const VIRTUAL_PREFIX: &str = "hdc://wsl/";

#[cfg(windows)]
mod imp {
    use std::process::Command;

    /// Executa `wsl.exe <args>` e decodifica a saída (wsl.exe historicamente
    /// imprime UTF-16LE; versões novas respeitam a codepage do console).
    pub fn wsl_output(args: &[&str]) -> Option<String> {
        let out = Command::new("wsl.exe")
            .args(args)
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        decode(&out.stdout)
    }

    fn decode(bytes: &[u8]) -> Option<String> {
        // BOM UTF-16LE ou bytes com muitos NULs intercalados → UTF-16.
        let looks_utf16 = bytes.starts_with(&[0xFF, 0xFE])
            || (bytes.len() >= 4 && bytes[1] == 0 && bytes[3] == 0);
        if looks_utf16 {
            let units: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16(&units)
                .ok()
                .map(|s| s.trim_start_matches('\u{FEFF}').to_string())
        } else {
            String::from_utf8(bytes.to_vec()).ok()
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn wsl_output(_args: &[&str]) -> Option<String> {
        None
    }
}

/// Alvos de limpeza dentro de uma distro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    /// `~/.cache` do usuário padrão.
    UserCache,
    /// `/var/cache/apt` (limpo via `apt-get clean`).
    AptCache,
}

impl Target {
    fn id(self) -> &'static str {
        match self {
            Target::UserCache => "user-cache",
            Target::AptCache => "apt-cache",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        match id {
            "user-cache" => Some(Target::UserCache),
            "apt-cache" => Some(Target::AptCache),
            _ => None,
        }
    }

    /// Caminho medido dentro da distro.
    fn du_path(self) -> &'static str {
        match self {
            Target::UserCache => "~/.cache",
            Target::AptCache => "/var/cache/apt",
        }
    }
}

/// Lista as distros instaladas (`wsl.exe -l -q`).
fn distros() -> Vec<String> {
    let Some(out) = imp::wsl_output(&["-l", "-q"]) else {
        return Vec::new();
    };
    out.lines()
        .map(|l| l.trim().trim_matches('\0'))
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

/// Varre todas as distros e produz achados para caches com conteúdo.
pub fn findings() -> Vec<Finding> {
    let mut out = Vec::new();
    for distro in distros() {
        for target in [Target::UserCache, Target::AptCache] {
            let Some(bytes) = measure(&distro, target) else {
                continue;
            };
            if bytes == 0 {
                continue;
            }
            let (risk, reason) = match target {
                Target::UserCache => (
                    Risk::Safe,
                    format!("cache de usuário (~/.cache) da distro WSL \"{distro}\""),
                ),
                Target::AptCache => (
                    Risk::Safe,
                    format!("cache do apt da distro WSL \"{distro}\" (apt-get clean)"),
                ),
            };
            out.push(
                Finding::new(
                    virtual_path(&distro, target),
                    CategoryKind::Wsl,
                    bytes,
                    1,
                    risk,
                    reason,
                )
                .with_kind(format!("wsl-{}", target.id())),
            );
        }
    }
    out
}

fn virtual_path(distro: &str, target: Target) -> PathBuf {
    PathBuf::from(format!("{VIRTUAL_PREFIX}{distro}/{}", target.id()))
}

/// Mede um alvo via `du -sb` dentro da distro.
fn measure(distro: &str, target: Target) -> Option<u64> {
    let script = format!("du -sb {} 2>/dev/null", target.du_path());
    let out = imp::wsl_output(&["-d", distro, "--", "sh", "-c", &script])?;
    let line = out.lines().next()?;
    let size = line.split_whitespace().next()?.parse().ok()?;
    Some(size)
}

/// Limpa um caminho virtual (`hdc://wsl/<distro>/<alvo>`).
pub fn clean_virtual(path: &str) -> Result<()> {
    let rest = path
        .strip_prefix(VIRTUAL_PREFIX)
        .ok_or_else(|| Error::Other(format!("caminho virtual inválido: {path}")))?;
    let mut parts = rest.splitn(2, '/');
    let distro = parts.next().unwrap_or_default();
    let target = parts
        .next()
        .and_then(Target::from_id)
        .ok_or_else(|| Error::Other(format!("alvo WSL inválido: {path}")))?;
    if distro.is_empty() {
        return Err(Error::Other("distro WSL ausente no caminho virtual".into()));
    }

    let ok = match target {
        Target::UserCache => {
            // Apaga o conteúdo, mantendo o diretório.
            let script = "rm -rf ~/.cache/* ~/.cache/.[!.]* ~/.cache/..?* 2>/dev/null; true";
            imp::wsl_output(&["-d", distro, "--", "sh", "-c", script]).is_some()
        }
        Target::AptCache => {
            // Tenta como root; se a distro não permitir, cai para o usuário.
            imp::wsl_output(&["-d", distro, "-u", "root", "--", "apt-get", "clean"]).is_some()
                || imp::wsl_output(&["-d", distro, "--", "apt-get", "clean"]).is_some()
        }
    };
    if ok {
        Ok(())
    } else {
        Err(Error::Other(format!(
            "falha ao limpar {} na distro WSL \"{distro}\"",
            target.id()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caminho_virtual_ida_e_volta() {
        let p = virtual_path("Ubuntu", Target::AptCache);
        let s = p.to_string_lossy().into_owned();
        assert_eq!(s, "hdc://wsl/Ubuntu/apt-cache");
        let rest = s.strip_prefix(VIRTUAL_PREFIX).unwrap();
        let mut parts = rest.splitn(2, '/');
        assert_eq!(parts.next(), Some("Ubuntu"));
        assert_eq!(
            parts.next().and_then(Target::from_id),
            Some(Target::AptCache)
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn fora_do_windows_nunca_produz_achados() {
        assert!(findings().is_empty());
    }
}
