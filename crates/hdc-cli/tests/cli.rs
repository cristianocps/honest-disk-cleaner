//! Testes de integração do binário `hdc` rodando de verdade sobre fixtures em disco.

use std::fs;
use std::path::Path;
use std::process::Command;

use hdc_core::categories::CategoryKind;
use serde_json::Value;

fn hdc() -> Command {
    Command::new(env!("CARGO_BIN_EXE_hdc"))
}

/// Cria uma fixture: projeto com node_modules + package.json e um arquivo solto.
fn make_fixture(root: &Path) {
    let project = root.join("web-app");
    fs::create_dir_all(project.join("node_modules/left-pad")).unwrap();
    fs::write(project.join("package.json"), "{}").unwrap();
    fs::write(
        project.join("node_modules/left-pad/index.js"),
        "module.exports = 1;",
    )
    .unwrap();
    fs::write(root.join("nota.txt"), "oi").unwrap();
}

#[test]
fn scan_json_encontra_node_modules() {
    let tmp = tempfile::tempdir().unwrap();
    make_fixture(tmp.path());

    let out = hdc()
        .args([
            "--json",
            "scan",
            "--path",
            tmp.path().to_str().unwrap(),
            "--category",
            "dev-artifacts",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["path"].as_str().unwrap().ends_with("node_modules")),
        "esperava node_modules nos findings: {findings:?}"
    );
}

#[test]
fn scan_save_e_report_reabrem_relatorio() {
    let tmp = tempfile::tempdir().unwrap();
    make_fixture(tmp.path());
    let saved = tmp.path().join("relatorio.json");

    let out = hdc()
        .args([
            "--json",
            "scan",
            "--path",
            tmp.path().to_str().unwrap(),
            "--save",
            saved.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(saved.exists());

    // `report` em JSON deve produzir o mesmo número de findings do scan salvo.
    let original: Value = serde_json::from_slice(&out.stdout).unwrap();
    let out = hdc()
        .args(["--json", "report", saved.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let reaberto: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        original["findings"].as_array().unwrap().len(),
        reaberto["findings"].as_array().unwrap().len()
    );
}

#[test]
fn clean_dry_run_nao_remove_nada() {
    let tmp = tempfile::tempdir().unwrap();
    make_fixture(tmp.path());
    let nm = tmp.path().join("web-app/node_modules");
    let saved = tmp.path().join("relatorio.json");

    // Gera um relatório primeiro (`clean --from` evita varrer a home).
    let out = hdc()
        .args([
            "--json",
            "scan",
            "--path",
            tmp.path().to_str().unwrap(),
            "--category",
            "dev-artifacts",
            "--save",
            saved.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let out = hdc()
        .args([
            "--json",
            "clean",
            "--from",
            saved.to_str().unwrap(),
            "--dry-run",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    let outcomes = json.as_array().unwrap();
    assert!(!outcomes.is_empty());
    assert!(outcomes.iter().all(|o| o["mode"] == "dry-run"));
    assert!(nm.exists(), "dry-run não pode remover nada");
}

#[test]
fn scan_recusa_categoria_desconhecida() {
    let tmp = tempfile::tempdir().unwrap();
    let out = hdc()
        .args([
            "scan",
            "--path",
            tmp.path().to_str().unwrap(),
            "--category",
            "nao-existe",
        ])
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn categories_lista_todas() {
    let out = hdc().args(["--json", "categories"]).output().unwrap();
    assert!(out.status.success());
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json.as_array().unwrap().len(), CategoryKind::ALL.len());
}
