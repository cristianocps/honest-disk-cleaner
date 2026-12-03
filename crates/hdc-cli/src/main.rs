mod output;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use hdc_core::{
    AppConfig, CategoryKind, CleanMode, CleanSource, CleanupRecord, Progress, Report, ScanOptions,
    Scanner, clean_items, history, schedule,
};

/// Fucking Honest Disk Cleaner — limpeza de disco honesta, sem propaganda.
#[derive(Parser)]
#[command(name = "hdc", version, about, long_about = None)]
struct Cli {
    /// Saída em JSON (para automação).
    #[arg(long, global = true)]
    json: bool,

    /// Suprime progresso e saída decorativa.
    #[arg(short, long, global = true)]
    quiet: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Varre o disco e mostra o que pode ser limpo.
    Scan {
        /// Categorias a incluir (padrão: artefatos dev, caches, lixeira).
        /// Ex.: --category dev-artifacts --category duplicates
        #[arg(short, long = "category")]
        categories: Vec<String>,

        /// Caminhos a varrer (padrão: sua home).
        #[arg(short, long = "path")]
        paths: Vec<PathBuf>,

        /// Limiar de "arquivo grande" em MB.
        #[arg(long, default_value_t = 500)]
        large_mb: u64,

        /// Dias sem acesso para "arquivo antigo".
        #[arg(long, default_value_t = 365)]
        old_days: u64,

        /// Caminho para salvar o relatório JSON (além da saída padrão).
        #[arg(long)]
        save: Option<PathBuf>,

        /// Padrão glob a ignorar (ex.: --ignore '**/.venv/**'). Repetível.
        #[arg(long = "ignore")]
        ignore: Vec<String>,
    },

    /// Remove achados de um scan anterior (lixeira por padrão).
    Clean {
        /// Relatório JSON gerado por `hdc scan --save`.
        #[arg(long)]
        from: Option<PathBuf>,

        /// Executa um novo scan em vez de ler relatório salvo.
        #[arg(long)]
        rescan: bool,

        /// Categorias a limpar (padrão: todas do relatório).
        #[arg(short, long = "category")]
        categories: Vec<String>,

        /// Apenas simula — nada é removido.
        #[arg(long)]
        dry_run: bool,

        /// Remoção permanente em vez de lixeira (sem volta!).
        #[arg(long)]
        permanent: bool,
    },

    /// Mostra o resumo de um relatório salvo.
    Report {
        /// Caminho do relatório JSON.
        file: PathBuf,
    },

    /// Lista as categorias disponíveis.
    Categories,

    /// Gerencia a limpeza agendada semanal (LaunchAgent do macOS).
    Schedule {
        #[command(subcommand)]
        action: ScheduleAction,
    },

    /// Mostra o histórico de limpezas anteriores.
    History,
}

#[derive(Subcommand)]
enum ScheduleAction {
    /// Instala/atualiza o agendamento semanal.
    Install {
        /// Dia da semana (0 = domingo … 6 = sábado).
        #[arg(long, default_value_t = 0)]
        weekday: u8,

        /// Hora do dia (0–23).
        #[arg(long, default_value_t = 9)]
        hour: u8,

        /// Limpa automaticamente achados seguros em vez de pedir aprovação.
        #[arg(long)]
        auto_safe: bool,
    },

    /// Remove o agendamento.
    Uninstall,

    /// Mostra se o agendamento está instalado.
    Status,

    /// Executa o scan agendado agora (usado internamente pelo launchd).
    Run,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match &cli.command {
        Commands::Scan {
            categories,
            paths,
            large_mb,
            old_days,
            save,
            ignore,
        } => cmd_scan(
            &cli,
            categories.clone(),
            paths.clone(),
            *large_mb,
            *old_days,
            save.clone(),
            ignore.clone(),
        ),
        Commands::Clean {
            from,
            rescan,
            categories,
            dry_run,
            permanent,
        } => cmd_clean(
            &cli,
            from.clone(),
            *rescan,
            categories.clone(),
            *dry_run,
            *permanent,
        ),
        Commands::Report { file } => cmd_report(&cli, file.clone()),
        Commands::Categories => cmd_categories(&cli),
        Commands::Schedule { action } => cmd_schedule(&cli, action),
        Commands::History => cmd_history(&cli),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erro: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn parse_categories(ids: &[String]) -> anyhow::Result<Vec<CategoryKind>> {
    if ids.is_empty() {
        return Ok(CategoryKind::DEFAULT_ENABLED.to_vec());
    }
    ids.iter()
        .map(|id| {
            CategoryKind::from_id(id).ok_or_else(|| {
                anyhow::anyhow!("categoria desconhecida: '{id}' (veja `hdc categories`)")
            })
        })
        .collect()
}

fn make_progress(quiet: bool, json: bool) -> Arc<Progress> {
    if quiet || json {
        return Arc::new(Progress::noop());
    }
    let bar = indicatif::ProgressBar::new_spinner();
    bar.set_style(
        indicatif::ProgressStyle::with_template("{spinner:.cyan} {msg}").expect("template válido"),
    );
    bar.enable_steady_tick(std::time::Duration::from_millis(80));
    let progress = Progress::new(move |ev: &hdc_core::ProgressEvent| {
        let phase = match ev.phase {
            hdc_core::ScanPhase::Preparing => "preparando",
            hdc_core::ScanPhase::Walking => "varrendo",
            hdc_core::ScanPhase::Sizing => "medindo",
            hdc_core::ScanPhase::Hashing => "comparando hashes",
            hdc_core::ScanPhase::Done => "concluído",
        };
        let path = ev.current_path.as_deref().unwrap_or_default();
        let short: String = path
            .chars()
            .rev()
            .take(60)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        bar.set_message(format!(
            "{phase}… {} diretórios, {} achados  {short}",
            ev.dirs_visited, ev.findings
        ));
    });
    Arc::new(progress)
}

fn cmd_scan(
    cli: &Cli,
    categories: Vec<String>,
    paths: Vec<PathBuf>,
    large_mb: u64,
    old_days: u64,
    save: Option<PathBuf>,
    ignore: Vec<String>,
) -> anyhow::Result<()> {
    let categories = parse_categories(&categories)?;
    let mut options = ScanOptions {
        roots: paths,
        categories,
        large_file_threshold_bytes: large_mb * 1024 * 1024,
        old_file_days: old_days,
        ..Default::default()
    };
    // Ignorados: flags do comando + padrões persistidos na config.
    let mut ignores = AppConfig::load().ignore_patterns;
    ignores.extend(ignore);
    options.ignore_patterns = ignores;

    let progress = make_progress(cli.quiet, cli.json);
    let report = Scanner::new(options).with_progress(progress).scan()?;

    if let Some(path) = save {
        let json = serde_json::to_string_pretty(&report)?;
        std::fs::write(&path, json)?;
        if !cli.quiet && !cli.json {
            eprintln!("relatório salvo em {}", path.display());
        }
    }

    output::print_report(&report, cli.json, cli.quiet);
    Ok(())
}

fn cmd_clean(
    cli: &Cli,
    from: Option<PathBuf>,
    rescan: bool,
    categories: Vec<String>,
    dry_run: bool,
    permanent: bool,
) -> anyhow::Result<()> {
    let report: Report = match from.filter(|_| !rescan) {
        Some(path) => {
            let text = std::fs::read_to_string(path)?;
            serde_json::from_str(&text)?
        }
        None => {
            let cats = parse_categories(&categories)?;
            let options = ScanOptions {
                categories: cats,
                ..Default::default()
            };
            let progress = make_progress(cli.quiet, cli.json);
            Scanner::new(options).with_progress(progress).scan()?
        }
    };

    let findings: Vec<hdc_core::Finding> = if categories.is_empty() {
        report.findings.clone()
    } else {
        let cats = parse_categories(&categories)?;
        report
            .findings
            .into_iter()
            .filter(|f| cats.contains(&f.category))
            .collect()
    };

    if findings.is_empty() {
        eprintln!("nada a limpar.");
        return Ok(());
    }

    let mode = if dry_run {
        CleanMode::DryRun
    } else if permanent {
        CleanMode::Permanent
    } else {
        CleanMode::Trash
    };

    if mode == CleanMode::Permanent && !cli.json {
        eprint!(
            "ATENÇÃO: remoção PERMANENTE de {} itens ({}), sem lixeira. Confirma? [s/N] ",
            findings.len(),
            humansize::format_size(
                findings.iter().map(|f| f.size_bytes).sum::<u64>(),
                humansize::BINARY
            )
        );
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer)?;
        if !matches!(
            answer.trim().to_lowercase().as_str(),
            "s" | "sim" | "y" | "yes"
        ) {
            eprintln!("cancelado.");
            return Ok(());
        }
    }

    let outcomes = clean_items(&findings, mode);
    if mode != CleanMode::DryRun {
        history::append_record(&CleanupRecord::new(CleanSource::Manual, mode, &outcomes));
    }
    output::print_clean_outcomes(&outcomes, cli.json);
    Ok(())
}

fn cmd_schedule(cli: &Cli, action: &ScheduleAction) -> anyhow::Result<()> {
    match action {
        ScheduleAction::Install {
            weekday,
            hour,
            auto_safe,
        } => {
            let mut config = AppConfig::load();
            config.schedule.enabled = true;
            config.schedule.weekday = *weekday;
            config.schedule.hour = *hour;
            config.schedule.mode = if *auto_safe {
                hdc_core::ScheduleMode::AutoSafe
            } else {
                hdc_core::ScheduleMode::Notify
            };
            config.save()?;
            let status = schedule::install(&config)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&status)?);
            } else {
                let mode = match config.schedule.mode {
                    hdc_core::ScheduleMode::Notify => "com aprovação no app",
                    hdc_core::ScheduleMode::AutoSafe => "automática (apenas itens seguros)",
                };
                println!(
                    "agendamento instalado: toda {} às {:02}h ({mode}).",
                    weekday_name(*weekday),
                    hour
                );
                if let Some(p) = status.plist_path {
                    println!("plist: {}", p.display());
                }
            }
        }
        ScheduleAction::Uninstall => {
            let status = schedule::uninstall()?;
            let mut config = AppConfig::load();
            config.schedule.enabled = false;
            config.save()?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&status)?);
            } else {
                println!("agendamento removido.");
            }
        }
        ScheduleAction::Status => {
            let status = schedule::status();
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&status)?);
            } else if status.installed {
                let config = AppConfig::load();
                println!(
                    "instalado: toda {} às {:02}h ({:?}).",
                    weekday_name(config.schedule.weekday),
                    config.schedule.hour,
                    config.schedule.mode
                );
            } else {
                println!("não instalado.");
            }
        }
        ScheduleAction::Run => {
            schedule::run_scheduled()?;
            if !cli.quiet && !cli.json {
                eprintln!("execução agendada concluída.");
            }
        }
    }
    Ok(())
}

fn weekday_name(day: u8) -> &'static str {
    match day {
        0 => "domingo",
        1 => "segunda-feira",
        2 => "terça-feira",
        3 => "quarta-feira",
        4 => "quinta-feira",
        5 => "sexta-feira",
        6 => "sábado",
        _ => "dia inválido",
    }
}

fn cmd_history(cli: &Cli) -> anyhow::Result<()> {
    let records = history::read_history();
    if cli.json {
        println!("{}", serde_json::to_string_pretty(&records)?);
        return Ok(());
    }
    if records.is_empty() {
        println!("nenhuma limpeza registrada ainda.");
        return Ok(());
    }
    let total: u64 = records.iter().map(|r| r.bytes_freed).sum();
    println!("Histórico de limpezas (mais recentes por último):\n");
    for r in &records {
        let mode = match r.mode {
            CleanMode::Trash => "lixeira",
            CleanMode::Permanent => "permanente",
            CleanMode::DryRun => "simulação",
        };
        let source = match r.source {
            CleanSource::Manual => "manual",
            CleanSource::Scheduled => "agendada",
        };
        println!(
            "  {}  {:<9} {:<10} {:>10}  ({} itens, {} ok)",
            r.timestamp.format("%Y-%m-%d %H:%M"),
            source,
            mode,
            humansize::format_size(r.bytes_freed, humansize::BINARY),
            r.items,
            r.succeeded,
        );
    }
    println!(
        "\nTotal liberado: {}",
        humansize::format_size(total, humansize::BINARY)
    );
    Ok(())
}

fn cmd_report(cli: &Cli, file: PathBuf) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(&file)?;
    let report: Report = serde_json::from_str(&text)?;
    output::print_report(&report, cli.json, cli.quiet);
    Ok(())
}

fn cmd_categories(cli: &Cli) -> anyhow::Result<()> {
    if cli.json {
        let cats: Vec<serde_json::Value> = CategoryKind::ALL
            .iter()
            .map(|k| {
                serde_json::json!({
                    "id": k.id(),
                    "title": k.title(),
                    "description": k.description(),
                    "default_enabled": CategoryKind::DEFAULT_ENABLED.contains(k),
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&cats)?);
    } else {
        println!("Categorias disponíveis:\n");
        for k in CategoryKind::ALL {
            let default = if CategoryKind::DEFAULT_ENABLED.contains(&k) {
                "padrão"
            } else {
                "opt-in (mais lento)"
            };
            println!("  {:<16} {:<10} {}", k.id(), default, k.description());
        }
    }
    Ok(())
}
