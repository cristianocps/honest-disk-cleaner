//! Scanner: walk paralelo (jwalk), detecção por regras, agregação de tamanhos.
//!
//! - Nunca segue symlinks.
//! - Diretórios que casam com uma regra são podados (não atravessados) e têm
//!   tamanho agregado calculado em paralelo na fase de sizing.
//! - Categorias opt-in (grandes/antigos/duplicatas) reutilizam os metadados
//!   coletados durante o mesmo walk.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::categories::CategoryKind;
use crate::error::{Error, Result};
use crate::progress::{Progress, ScanPhase, SharedProgress};
use crate::report::{Finding, Report, Risk};
use crate::rules::{self, Rule};
use std::sync::Arc;

/// Nomes sempre podados sem gerar achado (VCS internos, pseudo-FS).
const PRUNE_NAMES: &[&str] = &[".git", ".svn", ".hg", ".DS_Store"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanOptions {
    /// Raízes a varrer. Vazio = home do usuário.
    pub roots: Vec<PathBuf>,
    /// Categorias habilitadas.
    pub categories: Vec<CategoryKind>,
    /// Prefixos de caminho a excluir do walk.
    pub exclude_paths: Vec<PathBuf>,
    /// Limiar para "arquivo grande" em bytes (padrão: 500 MB).
    pub large_file_threshold_bytes: u64,
    /// Dias sem acesso para "arquivo antigo" (padrão: 365).
    pub old_file_days: u64,
    /// Tamanho mínimo considerado em duplicatas (padrão: 1 MB — ignora ruído).
    pub duplicate_min_bytes: u64,
    /// Padrões glob de caminhos ignorados (ex.: `~/projeto/**`, `**/.venv`).
    #[serde(default)]
    pub ignore_patterns: Vec<String>,
    /// Dias sem modificação para marcar o projeto de um dev-artifact como
    /// "parado" (0 desativa).
    #[serde(default = "default_stale_project_days")]
    pub stale_project_days: u64,
}

fn default_stale_project_days() -> u64 {
    90
}

impl Default for ScanOptions {
    fn default() -> Self {
        ScanOptions {
            roots: default_roots(),
            categories: CategoryKind::DEFAULT_ENABLED.to_vec(),
            exclude_paths: Vec::new(),
            large_file_threshold_bytes: 500 * 1024 * 1024,
            old_file_days: 365,
            duplicate_min_bytes: 1024 * 1024,
            ignore_patterns: Vec::new(),
            stale_project_days: default_stale_project_days(),
        }
    }
}

/// Compila os padrões de ignore em um GlobSet (expande `~` para a home).
/// Padrões inválidos são descartados silenciosamente.
pub fn build_ignore_set(patterns: &[String]) -> Option<globset::GlobSet> {
    if patterns.is_empty() {
        return None;
    }
    let home = directories::BaseDirs::new().map(|d| d.home_dir().to_path_buf());
    let mut builder = globset::GlobSetBuilder::new();
    let mut any = false;
    for pat in patterns {
        let expanded = if pat.starts_with('~') {
            match &home {
                Some(h) => h
                    .join(pat.trim_start_matches(['~', '/']))
                    .to_string_lossy()
                    .into_owned(),
                None => pat.clone(),
            }
        } else {
            pat.clone()
        };
        if let Ok(glob) = globset::GlobBuilder::new(&expanded)
            .literal_separator(false)
            .build()
        {
            builder.add(glob);
            any = true;
        }
    }
    any.then(|| builder.build().expect("globs validados"))
}

/// Raiz padrão: home do usuário.
pub fn default_roots() -> Vec<PathBuf> {
    directories::BaseDirs::new()
        .map(|d| vec![d.home_dir().to_path_buf()])
        .unwrap_or_default()
}

pub struct Scanner {
    options: ScanOptions,
    progress: SharedProgress,
}

/// Pool rayon dedicado às iterações do jwalk.
///
/// O padrão do jwalk (`RayonDefaultPool`) usa o pool global do rayon com um
/// `busy_timeout` de 1s: sob contenção (ex.: vários scans concorrentes dentro
/// de `par_iter` num pool pequeno), ele **aborta a iteração silenciosamente**,
/// produzindo achados vazios/tamanhos zerados. Com um pool exclusivo e
/// `busy_timeout: None` o deadlock-check nunca dispara e o walk é completo.
///
/// A stack de 8 MiB por thread replica a da thread principal: no macOS, threads
/// secundárias têm apenas 512 KiB por padrão, e o processamento recursivo do
/// jwalk (incluindo o drop de `DirEntry`s em árvores profundas) estoura essa
/// stack facilmente.
fn walk_pool() -> Arc<rayon::ThreadPool> {
    static POOL: std::sync::OnceLock<Arc<rayon::ThreadPool>> = std::sync::OnceLock::new();
    Arc::clone(POOL.get_or_init(|| {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        Arc::new(
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .thread_name(|i| format!("hdc-walk-{i}"))
                .stack_size(8 * 1024 * 1024)
                .build()
                .expect("pool dedicado do jwalk"),
        )
    }))
}

fn jwalk_parallelism() -> jwalk::Parallelism {
    jwalk::Parallelism::RayonExistingPool {
        pool: walk_pool(),
        busy_timeout: None,
    }
}

/// Dados brutos coletados durante o walk.
#[derive(Default)]
struct WalkCollected {
    /// (caminho, regra que casou) — diretórios podados.
    matched: Vec<(PathBuf, &'static Rule)>,
    /// (caminho, tamanho, último acesso) de arquivos comuns — para grandes/antigos/duplicatas.
    files: Vec<(PathBuf, u64, Option<SystemTime>)>,
}

impl Scanner {
    pub fn new(options: ScanOptions) -> Self {
        Scanner {
            options,
            progress: Arc::new(Progress::noop()),
        }
    }

    pub fn with_progress(mut self, progress: SharedProgress) -> Self {
        self.progress = progress;
        self
    }

    pub fn options(&self) -> &ScanOptions {
        &self.options
    }

    /// Executa o scan completo e produz o relatório.
    pub fn scan(&self) -> Result<Report> {
        let roots = if self.options.roots.is_empty() {
            default_roots()
        } else {
            self.options.roots.clone()
        };

        self.progress.set_phase(ScanPhase::Preparing);

        // 1. Alvos absolutos (caches de package managers, sistema, lixeira)
        //    que existam sob alguma raiz varrida.
        let absolute_findings = self.scan_absolute_targets(&roots)?;

        // 2. Walk paralelo das raízes.
        self.progress.set_phase(ScanPhase::Walking);
        let mut collected = WalkCollected::default();
        let walk_needed = self.options.categories.iter().any(|c| {
            matches!(
                c,
                CategoryKind::DevArtifacts
                    | CategoryKind::LargeFiles
                    | CategoryKind::OldFiles
                    | CategoryKind::Duplicates
            )
        });

        if walk_needed {
            // Raízes varridas em paralelo (home + volumes, etc.).
            let per_root: Vec<WalkCollected> = roots
                .par_iter()
                .map(|root| -> Result<WalkCollected> {
                    if self.progress.is_cancelled() {
                        return Err(Error::Cancelled);
                    }
                    self.walk_root(root)
                })
                .collect::<Result<Vec<_>>>()?;
            for mut c in per_root {
                collected.matched.append(&mut c.matched);
                collected.files.append(&mut c.files);
            }
        }

        // 3. Sizing paralelo dos diretórios casados.
        self.progress.set_phase(ScanPhase::Sizing);
        let mut findings = absolute_findings;
        findings.extend(self.size_matched(collected.matched)?);

        // 4. Categorias baseadas em arquivos (opt-in).
        findings.extend(self.large_and_old_findings(&collected.files));
        if self.options.categories.contains(&CategoryKind::Duplicates) {
            findings.extend(self.duplicate_findings(&collected.files)?);
        }

        // 5. Categorias externas (runtimes de container, WSL) — consultam CLIs
        //    do sistema, independentes do walk. Só produzem achados quando o
        //    runtime existe e tem algo recuperável.
        if self.options.categories.contains(&CategoryKind::Containers)
            && !self.progress.is_cancelled()
        {
            let found = crate::containers::findings();
            self.progress.inc_findings_n(found.len() as u64);
            findings.extend(found);
        }
        if self.options.categories.contains(&CategoryKind::Wsl) && !self.progress.is_cancelled() {
            let found = crate::wsl::findings();
            self.progress.inc_findings_n(found.len() as u64);
            findings.extend(found);
        }

        self.progress.set_phase(ScanPhase::Done);
        Ok(Report::from_findings(roots, findings))
    }

    // ------------------------------------------------------------------

    fn walk_root(&self, root: &Path) -> Result<WalkCollected> {
        // O próprio root pode casar com uma regra (ex.: usuário aponta para node_modules).
        if let Some(name) = root.file_name().and_then(|n| n.to_str()) {
            if let Some(rule) = rules::walk_rules()
                .iter()
                .find(|r| r.matches(name, root, true))
            {
                return Ok(WalkCollected {
                    matched: vec![(root.to_path_buf(), rule)],
                    files: Vec::new(),
                });
            }
        }

        let progress = Arc::clone(&self.progress);
        let mut exclusions: Vec<PathBuf> = self
            .options
            .exclude_paths
            .iter()
            .map(|p| normalize_prefix(p))
            .collect();
        // Caches curados (store do pnpm, ~/.npm, caches do sistema, lixeira)
        // já viram UM achado agregado via scan_absolute_targets. Excluí-los do
        // walk evita fragmentos internos (ex.: `dist` de cada pacote do store)
        // e contagem dupla de tamanho.
        if self
            .options
            .categories
            .contains(&CategoryKind::PackageCaches)
        {
            exclusions.extend(
                rules::package_cache_paths()
                    .into_iter()
                    .map(|(p, ..)| normalize_prefix(&p)),
            );
        }
        if self
            .options
            .categories
            .contains(&CategoryKind::SystemCaches)
        {
            exclusions.extend(
                rules::system_cache_paths()
                    .into_iter()
                    .map(|(p, ..)| normalize_prefix(&p)),
            );
        }
        if self.options.categories.contains(&CategoryKind::Trash) {
            if let Some(p) = trash_path() {
                exclusions.push(normalize_prefix(&p));
            }
        }
        let ignore_set = build_ignore_set(&self.options.ignore_patterns);
        let collect_files = self.options.categories.iter().any(|c| {
            matches!(
                c,
                CategoryKind::LargeFiles | CategoryKind::OldFiles | CategoryKind::Duplicates
            )
        });

        let matched = Arc::new(Mutex::new(Vec::<(PathBuf, &'static Rule)>::new()));
        let files = Arc::new(Mutex::new(Vec::<(PathBuf, u64, Option<SystemTime>)>::new()));

        {
            let matched = Arc::clone(&matched);
            let files = Arc::clone(&files);
            let progress = Arc::clone(&progress);
            let ignore_set = ignore_set.clone();

            let walk = jwalk::WalkDir::new(root)
                .follow_links(false)
                .skip_hidden(false)
                .parallelism(jwalk_parallelism())
                .process_read_dir(move |_depth, _path, _state, children| {
                    if progress.is_cancelled() {
                        children.clear();
                        return;
                    }
                    // Caminho só é alocado quando o evento é de fato emitido.
                    progress.inc_dir_lazy(|| _path.to_str().map(String::from));
                    let base = normalize_prefix(_path);
                    if exclusions.iter().any(|e| base.starts_with(e)) {
                        children.clear();
                        return;
                    }
                    // Batch por diretório: acumula localmente e faz um único
                    // lock/extend ao final — evita um Mutex por arquivo.
                    let mut local_files: Vec<(PathBuf, u64, Option<SystemTime>)> =
                        Vec::with_capacity(children.len());
                    let mut local_count = 0u64;
                    let mut local_matched: Vec<(PathBuf, &'static Rule)> = Vec::new();
                    children.retain(|child| {
                        let Ok(entry) = child else {
                            return false; // erros de leitura: não atravessar
                        };
                        let name = entry.file_name.to_string_lossy();
                        if PRUNE_NAMES.contains(&name.as_ref()) {
                            return false;
                        }
                        if let Some(set) = &ignore_set {
                            if set.is_match(entry.path()) {
                                return false; // caminho ignorado pelo usuário
                            }
                        }
                        let ft = &entry.file_type;
                        if ft.is_symlink() {
                            return false; // nunca seguir nem reportar symlinks
                        }
                        if ft.is_dir() {
                            let dir_path = entry.path();
                            // Instalações gerenciadas (bundles .app, toolchains,
                            // apps globais de gerenciadores) são unidades opacas:
                            // não casar regras nem atravessar. Dependências aqui
                            // não são lixo — removê-las quebra o app instalado.
                            if crate::safety::is_install_context(&dir_path) {
                                return false;
                            }
                            if let Some(rule) = rules::walk_rules()
                                .iter()
                                .find(|r| r.matches(&name, &dir_path, true))
                            {
                                local_matched.push((dir_path, rule));
                                return false; // podar: não atravessar o diretório casado
                            }
                            true
                        } else {
                            if collect_files {
                                if let Ok(meta) = entry.metadata() {
                                    local_files.push((
                                        entry.path(),
                                        meta.len(),
                                        meta.accessed().ok(),
                                    ));
                                }
                            }
                            local_count += 1;
                            false // arquivos nunca são atravessados
                        }
                    });
                    if !local_matched.is_empty() {
                        progress.inc_findings_n(local_matched.len() as u64);
                        matched.lock().unwrap().extend(local_matched);
                    }
                    if !local_files.is_empty() {
                        files.lock().unwrap().extend(local_files);
                    }
                    if local_count > 0 {
                        progress.inc_files(local_count);
                    }
                });

            for entry in walk {
                if self.progress.is_cancelled() {
                    return Err(Error::Cancelled);
                }
                // Erros de entrada individual (permissão etc.) são ignorados por design:
                // o scan deve continuar e o achado parcial ainda é útil.
                if entry.is_err() {
                    continue;
                }
            }
        }

        if self.progress.is_cancelled() {
            return Err(Error::Cancelled);
        }
        Ok(WalkCollected {
            matched: std::mem::take(&mut *matched.lock().unwrap()),
            files: std::mem::take(&mut *files.lock().unwrap()),
        })
    }

    /// Calcula tamanho agregado dos diretórios casados, em paralelo.
    /// Dev-artifacts ganham `stale_days` quando o projeto-pai está parado.
    fn size_matched(&self, matched: Vec<(PathBuf, &'static Rule)>) -> Result<Vec<Finding>> {
        let progress = Arc::clone(&self.progress);
        let stale_days = self.options.stale_project_days;
        let findings: Vec<Finding> = matched
            .into_par_iter()
            .map(|(path, rule)| -> Result<Finding> {
                if progress.is_cancelled() {
                    return Err(Error::Cancelled);
                }
                let (size, count) = dir_size_cancellable(&path, &progress);
                progress.inc_files(count);
                let mut finding =
                    Finding::new(path, rule.category, size, count, rule.risk, rule.reason)
                        .with_kind(rule.id);
                if rule.category == CategoryKind::DevArtifacts && stale_days > 0 {
                    if let Some(days) = project_stale_days(&finding.path) {
                        if days >= stale_days {
                            finding = finding.with_stale_days(days);
                        }
                    }
                }
                Ok(finding)
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(findings)
    }

    /// Alvos absolutos: caches de package managers, caches de sistema, lixeira —
    /// incluídos apenas quando cobertos por alguma raiz do scan.
    fn scan_absolute_targets(&self, roots: &[PathBuf]) -> Result<Vec<Finding>> {
        let mut specs: Vec<(PathBuf, CategoryKind, &'static str, &'static str, Risk)> = Vec::new();

        if self
            .options
            .categories
            .contains(&CategoryKind::PackageCaches)
        {
            for (p, id, reason, risk) in rules::package_cache_paths() {
                specs.push((p, CategoryKind::PackageCaches, id, reason, risk));
            }
        }
        if self
            .options
            .categories
            .contains(&CategoryKind::SystemCaches)
        {
            for (p, id, reason, risk) in rules::system_cache_paths() {
                specs.push((p, CategoryKind::SystemCaches, id, reason, risk));
            }
        }
        if self.options.categories.contains(&CategoryKind::Trash) {
            if let Some(p) = trash_path() {
                specs.push((
                    p,
                    CategoryKind::Trash,
                    "trash",
                    "lixeira do sistema",
                    Risk::Safe,
                ));
            }
        }

        let covered: Vec<_> = specs
            .into_iter()
            .filter(|(p, ..)| {
                let n = normalize_prefix(p);
                roots.iter().any(|r| {
                    let r = normalize_prefix(r);
                    n.starts_with(&r) || r.starts_with(&n)
                })
            })
            .collect();

        let progress = Arc::clone(&self.progress);
        let findings: Vec<Finding> = covered
            .into_par_iter()
            .map(|(path, category, id, reason, risk)| -> Result<Finding> {
                if progress.is_cancelled() {
                    return Err(Error::Cancelled);
                }
                let (size, count) = dir_size_cancellable(&path, &progress);
                progress.inc_findings();
                Ok(Finding::new(path, category, size, count, risk, reason).with_kind(id))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(findings)
    }

    fn large_and_old_findings(&self, files: &[(PathBuf, u64, Option<SystemTime>)]) -> Vec<Finding> {
        let want_large = self.options.categories.contains(&CategoryKind::LargeFiles);
        let want_old = self.options.categories.contains(&CategoryKind::OldFiles);
        if !want_large && !want_old {
            return Vec::new();
        }
        let now = SystemTime::now();
        let old_threshold = Duration::from_secs(self.options.old_file_days * 86_400);

        files
            .par_iter()
            .flat_map(|(path, size, atime)| {
                let mut out = Vec::with_capacity(2);
                if want_large && *size >= self.options.large_file_threshold_bytes {
                    let mut f = Finding::new(
                        path.clone(),
                        CategoryKind::LargeFiles,
                        *size,
                        1,
                        Risk::Review,
                        format!(
                            "arquivo com {} (limite: {})",
                            humansize::format_size(*size, humansize::BINARY),
                            humansize::format_size(
                                self.options.large_file_threshold_bytes,
                                humansize::BINARY
                            )
                        ),
                    )
                    .with_kind("large-file");
                    f.last_accessed = atime.map(chrono::DateTime::<chrono::Utc>::from);
                    out.push(f);
                }
                if want_old {
                    let stale = atime
                        .and_then(|t| now.duration_since(t).ok())
                        .map(|age| age >= old_threshold)
                        .unwrap_or(false);
                    if stale {
                        let mut f = Finding::new(
                            path.clone(),
                            CategoryKind::OldFiles,
                            *size,
                            1,
                            Risk::Review,
                            format!("sem acesso há mais de {} dias", self.options.old_file_days),
                        )
                        .with_kind("old-file");
                        f.last_accessed = atime.map(chrono::DateTime::<chrono::Utc>::from);
                        out.push(f);
                    }
                }
                out
            })
            .collect()
    }

    /// Duplicatas: agrupa por tamanho → hash parcial (1 MiB) → hash total (blake3).
    fn duplicate_findings(
        &self,
        files: &[(PathBuf, u64, Option<SystemTime>)],
    ) -> Result<Vec<Finding>> {
        use std::collections::HashMap;

        self.progress.set_phase(ScanPhase::Hashing);

        // 1. Agrupar por tamanho exato.
        let mut by_size: HashMap<u64, Vec<&PathBuf>> = HashMap::new();
        for (path, size, _) in files {
            if *size >= self.options.duplicate_min_bytes {
                by_size.entry(*size).or_default().push(path);
            }
        }
        let size_groups: Vec<Vec<&PathBuf>> =
            by_size.into_values().filter(|g| g.len() >= 2).collect();

        // 2. Hash parcial para descartar falsos pares barato.
        let partial_groups: Vec<Vec<&PathBuf>> = size_groups
            .into_par_iter()
            .flat_map(|group| {
                let mut by_hash: HashMap<[u8; 32], Vec<&PathBuf>> = HashMap::new();
                for p in group {
                    if let Ok(h) = hash_prefix(p, 1024 * 1024) {
                        by_hash.entry(h).or_default().push(p);
                    }
                }
                by_hash
                    .into_values()
                    .filter(|g| g.len() >= 2)
                    .collect::<Vec<_>>()
            })
            .collect();

        // 3. Hash total — grupos finais.
        let final_groups: Vec<Vec<PathBuf>> = partial_groups
            .into_par_iter()
            .flat_map(|group| {
                let mut by_hash: HashMap<[u8; 32], Vec<PathBuf>> = HashMap::new();
                for p in group {
                    if let Ok(h) = hash_file(p) {
                        by_hash.entry(h).or_default().push(p.clone());
                    }
                }
                by_hash
                    .into_values()
                    .filter(|g| g.len() >= 2)
                    .collect::<Vec<_>>()
            })
            .collect();

        let mut findings = Vec::new();
        for (idx, group) in final_groups.iter().enumerate() {
            let group_id = idx as u64 + 1;
            for path in group {
                let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
                let mut f = Finding::new(
                    path.clone(),
                    CategoryKind::Duplicates,
                    size,
                    1,
                    Risk::Review,
                    format!("grupo de {} arquivos idênticos", group.len()),
                )
                .with_kind("duplicate");
                f.duplicate_group = Some(group_id);
                findings.push(f);
            }
            self.progress.inc_findings();
        }
        Ok(findings)
    }
}

/// Dias desde a última modificação do diretório do projeto (pai do artefato).
/// Ex.: para `/repo/node_modules`, mede o mtime de `/repo`.
fn project_stale_days(artifact: &Path) -> Option<u64> {
    let project = artifact.parent()?;
    let meta = std::fs::metadata(project).ok()?;
    let modified = meta.modified().ok()?;
    let age = SystemTime::now().duration_since(modified).ok()?;
    Some(age.as_secs() / 86_400)
}

/// Tamanho agregado de um diretório (sem seguir symlinks). Erros → (0, 0) parcial.
pub fn dir_size(path: &Path) -> (u64, u64) {
    dir_size_impl(path, None)
}

/// Igual a `dir_size`, mas aborta cedo quando o scan é cancelado — evita
/// continuar medindo um `node_modules` gigante depois do cancelamento.
fn dir_size_cancellable(path: &Path, progress: &SharedProgress) -> (u64, u64) {
    dir_size_impl(path, Some(progress))
}

fn dir_size_impl(path: &Path, progress: Option<&SharedProgress>) -> (u64, u64) {
    let mut size = 0u64;
    let mut count = 0u64;
    let walk = jwalk::WalkDir::new(path)
        .follow_links(false)
        .parallelism(jwalk_parallelism())
        .process_read_dir({
            let progress = progress.cloned();
            move |_depth, _path, _state, children| {
                if let Some(p) = &progress {
                    if p.is_cancelled() {
                        children.clear();
                    }
                }
            }
        });
    for entry in walk {
        if let Some(p) = progress {
            if p.is_cancelled() {
                break;
            }
        }
        match entry {
            Ok(e) if !e.file_type.is_dir() => {
                if let Ok(meta) = e.metadata() {
                    size += meta.len();
                    count += 1;
                }
            }
            _ => {}
        }
    }
    (size, count)
}

fn hash_prefix(path: &Path, max: usize) -> std::io::Result<[u8; 32]> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut buf = vec![0u8; max];
    let n = f.read(&mut buf)?;
    Ok(*blake3::hash(&buf[..n]).as_bytes())
}

fn hash_file(path: &Path) -> std::io::Result<[u8; 32]> {
    let mut hasher = blake3::Hasher::new();
    let mut f = std::fs::File::open(path)?;
    std::io::copy(&mut f, &mut hasher)?;
    Ok(*hasher.finalize().as_bytes())
}

/// Caminho da lixeira por OS.
pub fn trash_path() -> Option<PathBuf> {
    let dirs = directories::BaseDirs::new()?;
    #[allow(unused_variables)]
    let home = dirs.home_dir();
    #[cfg(target_os = "macos")]
    {
        let p = home.join(".Trash");
        p.is_dir().then_some(p)
    }
    #[cfg(target_os = "linux")]
    {
        let p = dirs.data_dir().join("Trash");
        p.is_dir().then_some(p)
    }
    #[cfg(target_os = "windows")]
    {
        let p = PathBuf::from("C:\\$Recycle.Bin");
        p.is_dir().then_some(p)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        None
    }
}

fn normalize_prefix(path: &Path) -> PathBuf {
    use std::path::Component;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Constrói uma árvore fake de projetos:
    /// tmp/
    /// ├── web-app/{package.json, node_modules/...}
    /// ├── rust-crate/{Cargo.toml, target/debug/...}
    /// └── py/{requirements.txt, .venv/...}
    fn build_fixture() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        let web = root.join("web-app");
        fs::create_dir_all(web.join("node_modules/lodash")).unwrap();
        fs::write(web.join("package.json"), "{}").unwrap();
        fs::write(web.join("node_modules/lodash/index.js"), "x".repeat(100)).unwrap();
        fs::write(web.join("src.js"), "y").unwrap();

        let rs = root.join("rust-crate");
        fs::create_dir_all(rs.join("target/debug")).unwrap();
        fs::write(rs.join("Cargo.toml"), "[package]").unwrap();
        fs::write(rs.join("target/debug/bin"), "b".repeat(50)).unwrap();

        let py = root.join("py");
        fs::create_dir_all(py.join(".venv/lib")).unwrap();
        fs::write(py.join("requirements.txt"), "requests").unwrap();
        fs::write(py.join(".venv/lib/site.py"), "z".repeat(30)).unwrap();

        // Diretório "target" SEM Cargo.toml — não deve casar.
        let plain = root.join("plain");
        fs::create_dir_all(plain.join("target")).unwrap();
        fs::write(plain.join("target/keep.txt"), "keep").unwrap();

        tmp
    }

    fn scan(root: &Path) -> Report {
        let opts = ScanOptions {
            roots: vec![root.to_path_buf()],
            categories: vec![CategoryKind::DevArtifacts],
            ..Default::default()
        };
        Scanner::new(opts).scan().unwrap()
    }

    #[test]
    fn detecta_node_modules_target_e_venv() {
        let tmp = build_fixture();
        let report = scan(tmp.path());

        let paths: Vec<_> = report.findings.iter().map(|f| f.path.clone()).collect();
        assert!(paths.iter().any(|p| p.ends_with("node_modules")));
        assert!(paths.iter().any(|p| p.ends_with("target")));
        assert!(paths.iter().any(|p| p.ends_with(".venv")));
        assert_eq!(
            report.findings.len(),
            3,
            "sem falsos positivos: {:?}",
            paths
        );
    }

    #[test]
    fn target_sem_cargo_toml_nao_casa() {
        let tmp = build_fixture();
        let report = scan(tmp.path());
        let plain_target = tmp.path().join("plain/target");
        assert!(!report.findings.iter().any(|f| f.path == plain_target));
    }

    #[test]
    fn tamanhos_agregados_corretos() {
        let tmp = build_fixture();
        let report = scan(tmp.path());

        let nm = report
            .findings
            .iter()
            .find(|f| f.path.ends_with("node_modules"))
            .unwrap();
        assert_eq!(nm.size_bytes, 100, "só o conteúdo de node_modules");
        assert_eq!(nm.file_count, 1);
        assert_eq!(nm.risk, Risk::Safe);
        assert!(nm.reason.contains("npm"));
    }

    #[test]
    fn nao_segue_symlinks() {
        let tmp = tempfile::tempdir().unwrap();
        let real = tmp.path().join("real");
        fs::create_dir_all(real.join("node_modules")).unwrap();
        fs::write(real.join("package.json"), "{}").unwrap();
        fs::write(real.join("node_modules/a.js"), "data").unwrap();

        let link = tmp.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();

        let report = scan(tmp.path());
        // Apenas o diretório real aparece; o symlink não é seguido nem listado.
        assert_eq!(report.findings.len(), 1);
        assert!(report.findings[0].path.starts_with(&real));
    }

    #[test]
    fn instalacoes_gerenciadas_nao_geram_achados() {
        let tmp = tempfile::tempdir().unwrap();

        // App Electron instalado: node_modules + package.json dentro de .app.
        let app = tmp.path().join("Slack.app/Contents/Resources/app");
        fs::create_dir_all(app.join("node_modules/dep")).unwrap();
        fs::write(app.join("package.json"), "{}").unwrap();
        fs::write(app.join("node_modules/dep/index.js"), "x").unwrap();

        // Toolchain global (nvm): node_modules dentro da instalação do npm.
        let nvm = tmp
            .path()
            .join(".nvm/versions/node/v22.0.0/lib/node_modules/npm");
        fs::create_dir_all(nvm.join("node_modules")).unwrap();
        fs::write(nvm.join("package.json"), "{}").unwrap();

        // pipx: venv de ferramenta instalada.
        let pipx = tmp.path().join(".local/pipx/venvs/ruff");
        fs::create_dir_all(pipx.join("__pycache__")).unwrap();

        // Projeto normal continua casando.
        let proj = tmp.path().join("meu-app");
        fs::create_dir_all(proj.join("node_modules")).unwrap();
        fs::write(proj.join("package.json"), "{}").unwrap();

        let report = scan(tmp.path());
        let paths: Vec<_> = report.findings.iter().map(|f| f.path.clone()).collect();
        assert_eq!(
            paths.len(),
            1,
            "só o projeto pode casar, nunca instalações: {:?}",
            paths
        );
        assert!(paths[0].starts_with(&proj));
    }

    #[test]
    fn exclusao_por_prefixo() {
        let tmp = build_fixture();
        let opts = ScanOptions {
            roots: vec![tmp.path().to_path_buf()],
            categories: vec![CategoryKind::DevArtifacts],
            exclude_paths: vec![tmp.path().join("web-app")],
            ..Default::default()
        };
        let report = Scanner::new(opts).scan().unwrap();
        assert!(
            !report
                .findings
                .iter()
                .any(|f| f.path.starts_with(tmp.path().join("web-app")))
        );
        assert_eq!(report.findings.len(), 2);
    }

    #[test]
    fn arquivos_grandes_opt_in() {
        let tmp = tempfile::tempdir().unwrap();
        let big = tmp.path().join("grande.bin");
        fs::write(&big, vec![0u8; 2048]).unwrap();

        // Sem a categoria: nada.
        let off = Scanner::new(ScanOptions {
            roots: vec![tmp.path().to_path_buf()],
            categories: vec![],
            ..Default::default()
        })
        .scan()
        .unwrap();
        assert!(off.findings.is_empty());

        // Com a categoria e limiar baixo: acha.
        let on = Scanner::new(ScanOptions {
            roots: vec![tmp.path().to_path_buf()],
            categories: vec![CategoryKind::LargeFiles],
            large_file_threshold_bytes: 1024,
            ..Default::default()
        })
        .scan()
        .unwrap();
        assert_eq!(on.findings.len(), 1);
        assert_eq!(on.findings[0].path, big);
    }

    #[test]
    fn duplicatas_agrupadas_por_hash() {
        let tmp = tempfile::tempdir().unwrap();
        let content = b"conteudo-duplicado".repeat(200);
        fs::write(tmp.path().join("a.bin"), &content).unwrap();
        fs::write(tmp.path().join("b.bin"), &content).unwrap();
        fs::write(tmp.path().join("c.bin"), b"outro".repeat(1000)).unwrap();

        let report = Scanner::new(ScanOptions {
            roots: vec![tmp.path().to_path_buf()],
            categories: vec![CategoryKind::Duplicates],
            duplicate_min_bytes: 10,
            ..Default::default()
        })
        .scan()
        .unwrap();

        assert_eq!(report.findings.len(), 2, "apenas a e b são duplicatas");
        let group = report.findings[0].duplicate_group;
        assert!(group.is_some());
        assert_eq!(report.findings[1].duplicate_group, group);
    }

    #[test]
    fn cancelamento_interrompe() {
        let tmp = build_fixture();
        let progress = Arc::new(Progress::noop());
        progress.cancel();
        let opts = ScanOptions {
            roots: vec![tmp.path().to_path_buf()],
            categories: vec![CategoryKind::DevArtifacts],
            ..Default::default()
        };
        let result = Scanner::new(opts).with_progress(progress).scan();
        assert!(matches!(result, Err(Error::Cancelled)));
    }
}
