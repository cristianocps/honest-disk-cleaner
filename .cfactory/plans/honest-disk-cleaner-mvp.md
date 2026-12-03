# Honest Disk Cleaner — Plano do MVP

Ferramenta cross-platform (macOS, Windows, Linux) de limpeza de disco em Rust, sem propaganda, com achados categorizados para usuários comuns **e** desenvolvedores (node_modules, target, venv, caches de package managers etc.).

## Decisões confirmadas

- **Interface**: Tauri v2 + design system visualmente atraente → **Vite + React + TypeScript + Tailwind CSS v4 + shadcn/ui** (+ Recharts para gráficos, lucide-react para ícones, next-themes para dark/light).
- **Escopo**: completo — artefatos de dev, caches de package managers, caches de sistema, lixeira, arquivos grandes/antigos e duplicatas.
- **CLI**: sim, modo não-interativo (`scan`, `clean`, `report`) + app gráfico.

## Arquitetura

Workspace Cargo com núcleo compartilhado (mesma engine para CLI e GUI):

```
honest-disk-cleaner/
├── Cargo.toml                 # workspace
├── crates/
│   ├── hdc-core/              # engine: scan, categorização, segurança, limpeza
│   └── hdc-cli/               # binário CLI (clap)
└── app/                       # Tauri v2
    ├── src-tauri/             # backend Rust (reusa hdc-core)
    └── src/                   # frontend React + Tailwind + shadcn/ui
```

### `hdc-core` (biblioteca)

- **`scanner`**: walk paralelo com `jwalk` (ou `ignore`), agregação de tamanhos, respeito a exclusões e symlinks (não seguir).
- **`rules`**: catálogo declarativo de detectores por categoria (glob/marker-based):
  - *Dev artifacts*: `node_modules` (marker `package.json`), `target` (marker `Cargo.toml`), `venv`/`.venv` (marker `pyproject.toml`/`requirements.txt`), `dist`/`build`/`.next`/`.turbo`, `Pods`, `DerivedData`, `.gradle` de projeto.
  - *Package manager caches*: npm, pnpm, yarn, pip, uv, cargo registry, go mod cache, maven, gradle, nuget, brew (paths via `directories`).
  - *Caches de sistema*: `~/Library/Caches` (macOS), `%LOCALAPPDATA%\...\Cache` (Windows), `~/.cache` (Linux) — lista curada por OS.
  - *Lixeira*: por OS.
  - *Grandes/antigos*: arquivos acima de threshold configurável (ex.: >500 MB ou >1 ano sem acesso).
  - *Duplicatas*: duas passagens — agrupar por tamanho, depois hash `blake3` parcial+total.
- **`safety`**: dry-run por padrão; exclusão em lixeira por padrão (crate `trash`), delete permanente opt-in; lista de caminhos protegidos; escopo padrão = home do usuário; cada achado carrega `risk: Safe | Review | Caution`.
- **`report`**: modelo serde (JSON) de categorias → itens → tamanhos, consumido por CLI e Tauri; progresso via callback/canal (para eventos Tauri).

Dependências-chave: `jwalk`, `serde`/`serde_json`, `blake3`, `trash`, `directories`, `humansize`, `globset`, `chrono`.

### `hdc-cli`

`clap` com subcomandos: `scan [--category] [--path] [--json]`, `clean [--dry-run] [--permanent]`, `report`, `categories`. Saída humana com `indicatif` (progresso) e tabelas; `--json` para automação.

### `app` (Tauri v2)

- Backend: comandos Tauri (`start_scan`, `cancel_scan`, `clean_items`) + eventos de progresso para o frontend; reusa `hdc-core`.
- Frontend: Vite + React + TS + Tailwind v4 + shadcn/ui.
- Telas:
  1. **Welcome/onboarding** — seleção de alvos de scan.
  2. **Dashboard** — visão do disco + progresso de scan animado.
  3. **Resultados** — categorias com cards, treemap/donut (Recharts), lista de itens com checkbox, badge de risco, tamanho por categoria.
  4. **Confirmação** — resumo, dry-run preview, executar limpeza.
  5. **Configurações** — exclusões, thresholds, tema.

## Milestones

1. **Workspace + core scan dev-artifacts**: scaffold, walk paralelo, regras dev, modelo de relatório, testes unitários das regras.
2. **CLI funcional**: `scan`/`report` com JSON e saída formatada.
3. **Categorias completas + limpeza segura**: caches, lixeira, grandes/antigos, duplicatas; `trash`, dry-run, `clean`.
4. **App Tauri**: scaffold, design system, 5 telas, integração com core via comandos/eventos.
5. **Polish**: testes de integração, ícone/branding, README, CI básico (fmt/clippy/test).

## Notas

- Tauri CLI será usado via `pnpm tauri` (não requer instalação global).
- Scan de duplicatas e arquivos grandes fica opt-in (mais lento) no MVP.
- Permissões macOS (Full Disk Access) documentadas para pastas protegidas.
