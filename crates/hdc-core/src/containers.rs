//! Artefatos de runtimes de container (Docker/Podman) via CLI oficial.
//!
//! Nunca mexemos nos arquivos crus da VM/daemon — medir e limpar é feito pelos
//! comandos `system df` / `prune` do próprio runtime, o que mantém a
//! instalação íntegra. Os achados usam caminhos virtuais `hdc://containers/…`
//! e são resolvidos de volta para comandos na limpeza (`clean_virtual`).

use std::path::PathBuf;
use std::process::Command;

use crate::categories::CategoryKind;
use crate::error::{Error, Result};
use crate::report::{Finding, Risk};

/// Prefixo dos caminhos virtuais desta categoria.
pub const VIRTUAL_PREFIX: &str = "hdc://containers/";

/// Sub-recursos limpáveis por runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Resource {
    /// `builder prune` — cache de build (seguro, regenerado).
    BuildCache,
    /// `image prune -af` — imagens sem nenhum container as usando.
    Images,
    /// `container prune` — containers parados.
    Containers,
}

impl Resource {
    fn id(self) -> &'static str {
        match self {
            Resource::BuildCache => "build-cache",
            Resource::Images => "images",
            Resource::Containers => "containers",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        match id {
            "build-cache" => Some(Resource::BuildCache),
            "images" => Some(Resource::Images),
            "containers" => Some(Resource::Containers),
            _ => None,
        }
    }
}

/// Caminho virtual de um achado: `hdc://containers/<runtime>/<recurso>`.
fn virtual_path(runtime: &str, resource: Resource) -> PathBuf {
    PathBuf::from(format!("{VIRTUAL_PREFIX}{runtime}/{}", resource.id()))
}

/// Runtimes suportados, na ordem de preferência.
const RUNTIMES: &[&str] = &["docker", "podman"];

/// Varre os runtimes disponíveis e produz achados para o que for recuperável.
pub fn findings() -> Vec<Finding> {
    let mut out = Vec::new();
    for runtime in RUNTIMES {
        if !available(runtime) {
            continue;
        }
        for (resource, bytes) in reclaimable(runtime) {
            if bytes == 0 {
                continue;
            }
            let (risk, reason) = match resource {
                Resource::BuildCache => (
                    Risk::Safe,
                    format!("cache de build do {runtime} (regenerado no próximo build)"),
                ),
                Resource::Images => (
                    Risk::Review,
                    format!("imagens do {runtime} sem containers as usando"),
                ),
                Resource::Containers => (
                    Risk::Safe,
                    format!("containers parados do {runtime} (volumes são mantidos)"),
                ),
            };
            out.push(
                Finding::new(
                    virtual_path(runtime, resource),
                    CategoryKind::Containers,
                    bytes,
                    1,
                    risk,
                    reason,
                )
                .with_kind(format!("container-{}", resource.id())),
            );
        }
    }
    out
}

/// Limpa um caminho virtual (`hdc://containers/<runtime>/<recurso>`).
/// Retorna o tamanho estimado liberado (o daemon não reporta o exato antes).
pub fn clean_virtual(path: &str) -> Result<()> {
    let rest = path
        .strip_prefix(VIRTUAL_PREFIX)
        .ok_or_else(|| Error::Other(format!("caminho virtual inválido: {path}")))?;
    let mut parts = rest.split('/');
    let runtime = parts.next().unwrap_or_default();
    let resource = parts
        .next()
        .and_then(Resource::from_id)
        .ok_or_else(|| Error::Other(format!("recurso de container inválido: {path}")))?;
    if !available(runtime) {
        return Err(Error::Other(format!("{runtime} não está disponível")));
    }
    let args: &[&str] = match resource {
        Resource::BuildCache => &["builder", "prune", "-af"],
        Resource::Images => &["image", "prune", "-af"],
        Resource::Containers => &["container", "prune", "-f"],
    };
    run(runtime, args)
        .map(|_| ())
        .ok_or_else(|| Error::Other(format!("falha ao executar {runtime} {}", args.join(" "))))
}

/// O runtime existe no PATH e o daemon responde?
fn available(runtime: &str) -> bool {
    Command::new(runtime)
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Mede o espaço recuperável por recurso via `system df`.
///
/// Docker aceita `--format '{{json .}}'` (uma linha JSON por tipo); Podman ≥4
/// aceita `--format json` (objeto único). Tentamos o formato docker e caímos
/// para o do podman.
fn reclaimable(runtime: &str) -> Vec<(Resource, u64)> {
    if let Some(lines) = run(runtime, &["system", "df", "--format", "{{json .}}"]) {
        let parsed: Vec<(Resource, u64)> = lines
            .lines()
            .filter_map(|l| parse_docker_df_line(l.trim()))
            .collect();
        if !parsed.is_empty() {
            return parsed;
        }
    }
    if let Some(out) = run(runtime, &["system", "df", "--format", "json"]) {
        return parse_podman_df(&out);
    }
    Vec::new()
}

/// Uma linha do `docker system df --format '{{json .}}'`:
/// `{"Type":"Images","TotalCount":"3","Active":"1","Size":"2.7GB","Reclaimable":"1.2GB (45%)"}`
fn parse_docker_df_line(line: &str) -> Option<(Resource, u64)> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    let ty = v.get("Type")?.as_str()?;
    let resource = match ty {
        "Build Cache" => Resource::BuildCache,
        "Images" => Resource::Images,
        "Containers" => Resource::Containers,
        _ => return None, // volumes locais: nunca tocamos (dados do usuário)
    };
    let reclaim = v.get("Reclaimable")?.as_str()?;
    Some((resource, parse_human_size(reclaim)))
}

/// Objeto do `podman system df --format json`:
/// `{"Images":[{...,"Size":123,"ReclaimableSize":100}], "Containers":[...], "Volumes":[...]}`
/// (em versões recentes os campos de tamanho podem vir como string humana).
fn parse_podman_df(out: &str) -> Vec<(Resource, u64)> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(out) else {
        return Vec::new();
    };
    let mut out_vec = Vec::new();
    let mut push = |key: &str, resource: Resource| {
        let Some(items) = v.get(key).and_then(|i| i.as_array()) else {
            return;
        };
        let bytes: u64 = items
            .iter()
            .map(|i| value_size(i.get("ReclaimableSize").or_else(|| i.get("Size"))))
            .sum();
        out_vec.push((resource, bytes));
    };
    push("Images", Resource::Images);
    push("Containers", Resource::Containers);
    // Podman não expõe cache de build aqui — o `builder prune` ainda funciona,
    // mas sem medição confiável não geramos achado.
    out_vec
}

fn value_size(v: Option<&serde_json::Value>) -> u64 {
    match v {
        Some(serde_json::Value::Number(n)) => n.as_u64().unwrap_or(0),
        Some(serde_json::Value::String(s)) => parse_human_size(s),
        _ => 0,
    }
}

/// Converte "1.2GB (45%)" / "512MB" / "100kB" / "42B" em bytes.
/// Docker usa unidades decimais (1 kB = 1000).
fn parse_human_size(s: &str) -> u64 {
    let token = s.split_whitespace().next().unwrap_or("0");
    let split = token
        .find(|c: char| c.is_ascii_alphabetic())
        .unwrap_or(token.len());
    let (num, unit) = token.split_at(split);
    let value: f64 = num.parse().unwrap_or(0.0);
    let mult: f64 = match unit.to_ascii_lowercase().as_str() {
        "b" | "" => 1.0,
        "kb" => 1e3,
        "mb" => 1e6,
        "gb" => 1e9,
        "tb" => 1e12,
        "kib" => 1024.0,
        "mib" => 1024.0f64.powi(2),
        "gib" => 1024.0f64.powi(3),
        "tib" => 1024.0f64.powi(4),
        _ => 1.0,
    };
    (value * mult) as u64
}

/// Executa `<runtime> <args>`; retorna stdout quando sai com sucesso.
fn run(runtime: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(runtime)
        .args(args)
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_tamanhos_humanos() {
        assert_eq!(parse_human_size("42B"), 42);
        assert_eq!(parse_human_size("1.2GB (45%)"), 1_200_000_000);
        assert_eq!(parse_human_size("512MB"), 512_000_000);
        assert_eq!(parse_human_size("100kB"), 100_000);
        assert_eq!(parse_human_size("0B"), 0);
    }

    #[test]
    fn parse_linha_docker_df() {
        let line = r#"{"Active":"1","Reclaimable":"1.5GB (55%)","Size":"2.7GB","TotalCount":"3","Type":"Images"}"#;
        let (res, bytes) = parse_docker_df_line(line).unwrap();
        assert_eq!(res, Resource::Images);
        assert_eq!(bytes, 1_500_000_000);

        let cache = r#"{"Active":"0","Reclaimable":"300MB","Size":"300MB","TotalCount":"5","Type":"Build Cache"}"#;
        let (res, bytes) = parse_docker_df_line(cache).unwrap();
        assert_eq!(res, Resource::BuildCache);
        assert_eq!(bytes, 300_000_000);

        // Volumes locais nunca viram achado.
        let vol = r#"{"Active":"1","Reclaimable":"1GB","Size":"2GB","TotalCount":"2","Type":"Local Volumes"}"#;
        assert!(parse_docker_df_line(vol).is_none());
    }

    #[test]
    fn caminho_virtual_ida_e_volta() {
        let p = virtual_path("docker", Resource::BuildCache);
        let s = p.to_string_lossy().into_owned();
        assert_eq!(s, "hdc://containers/docker/build-cache");
        let rest = s.strip_prefix(VIRTUAL_PREFIX).unwrap();
        let mut parts = rest.split('/');
        assert_eq!(parts.next(), Some("docker"));
        assert_eq!(
            parts.next().and_then(Resource::from_id),
            Some(Resource::BuildCache)
        );
    }
}
