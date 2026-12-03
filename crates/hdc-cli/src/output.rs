use hdc_core::{CleanOutcome, Report, Risk};
use humansize::{BINARY, format_size};

pub fn print_report(report: &Report, json: bool, quiet: bool) {
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(report).expect("serialização do relatório")
        );
        return;
    }
    if quiet {
        println!("{}", format_size(report.total_bytes, BINARY));
        return;
    }

    println!("\n╔══════════════════════════════════════════════════════════╗");
    println!("║              Honest Disk Cleaner — Resultado             ║");
    println!("╚══════════════════════════════════════════════════════════╝\n");

    if report.findings.is_empty() {
        println!("Nada encontrado. Seu disco está limpo dentro das categorias verificadas.\n");
        return;
    }

    println!("  {:<34} {:>10} {:>8}", "Categoria", "Tamanho", "Itens");
    println!("  {}", "─".repeat(56));
    for s in &report.summaries {
        println!(
            "  {:<34} {:>10} {:>8}",
            truncate(&s.category.title, 34),
            format_size(s.total_bytes, BINARY),
            s.item_count
        );
    }
    println!("  {}", "─".repeat(56));
    println!(
        "  {:<34} {:>10} {:>8}",
        "TOTAL recuperável",
        format_size(report.total_bytes, BINARY),
        report.findings.len()
    );

    println!("\nMaiores achados:\n");
    for f in report.findings.iter().take(15) {
        let risk = match f.risk {
            Risk::Safe => "[seguro ]",
            Risk::Review => "[revisar]",
            Risk::Caution => "[cautela]",
        };
        println!(
            "  {:>10} {} {}\n             {}",
            format_size(f.size_bytes, BINARY),
            risk,
            f.path.display(),
            dim(f.reason.as_str()),
        );
    }
    if report.findings.len() > 15 {
        println!(
            "  … e mais {} itens (use --json para a lista completa)",
            report.findings.len() - 15
        );
    }
    println!();
}

pub fn print_clean_outcomes(outcomes: &[CleanOutcome], json: bool) {
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(outcomes).expect("serialização do resultado")
        );
        return;
    }
    let ok_count = outcomes.iter().filter(|o| o.ok).count();
    let freed: u64 = outcomes.iter().filter(|o| o.ok).map(|o| o.size_bytes).sum();
    let failures: Vec<_> = outcomes.iter().filter(|o| !o.ok).collect();

    let verb = match outcomes.first().map(|o| o.mode) {
        Some(hdc_core::CleanMode::DryRun) => "seriam liberados (dry-run)",
        _ => "liberados",
    };
    println!(
        "\n{} de {} itens processados — {} {}",
        ok_count,
        outcomes.len(),
        format_size(freed, BINARY),
        verb
    );
    if !failures.is_empty() {
        println!("\nFalhas:");
        for f in failures {
            println!(
                "  {} — {}",
                f.path.display(),
                f.error.as_deref().unwrap_or("erro desconhecido")
            );
        }
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max - 1).collect();
        format!("{cut}…")
    }
}

fn dim(s: &str) -> String {
    // Códigos ANSI — terminals modernos os suportam; em pipes são apenas bytes.
    format!("\x1b[2m{s}\x1b[0m")
}
