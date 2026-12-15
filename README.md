# Fucking Honest Disk Cleaner

> Because clean-up your disk should not be full of f*cking ads and bullsh*ts.

Mostra exatamente o que será removido,
por quê, e só apaga com a sua confirmação. Por padrão tudo vai para a lixeira — nada é
removido permanentemente a menos que você peça explicitamente.

Disponível como **app de desktop** (Tauri + React) e **CLI** (`hdc`), ambos sobre o mesmo
motor de varredura em Rust.

## O que ele encontra

| Categoria | Padrão | Exemplos |
|---|---|---|
| Artefatos de desenvolvimento | sim | `node_modules`, `target` (Rust), `.venv`, `dist`, `.next`, `DerivedData`, `Pods` |
| Caches de package managers | sim | npm, pnpm, yarn, pip, uv, cargo, go |
| Caches do sistema | sim | caches de apps e dados locais |
| Lixeira | sim | itens já na lixeira (para esvaziar) |
| Arquivos grandes | opt-in | arquivos acima do limiar (padrão: 500 MB) |
| Arquivos antigos | opt-in | sem acesso há mais de N dias (padrão: 365) |
| Duplicatas | opt-in | mesmo conteúdo (hash BLAKE3) em mais de um lugar |

Categorias opt-in são mais lentas (exigem leitura de conteúdo/atributos) e ficam fora do
scan padrão.

## Segurança

- **Nada é removido sem confirmação explícita** — o scan é sempre somente leitura.
- **Lixeira por padrão**; remoção permanente exige flag/confirmação específica.
- **Dry-run** disponível em CLI e GUI para simular antes.
- **Caminhos protegidos** (`/System`, `/usr`, `/bin`, `/etc`, home como raiz, etc.) nunca
  são removidos — nem por acidente.
- **Instalações gerenciadas são intocáveis**: bundles `.app`, toolchains e apps globais
  de gerenciadores (`~/.nvm`, `~/.pyenv`, `~/.rustup`, Homebrew/`Cellar`, pipx, uv tools,
  pnpm global, composer global, `Program Files`, scoop…) são tratados como unidades
  opacas — o scanner não entra neles e a limpeza os recusa. Dependência de app
  instalado não é lixo: apagá-la quebra o app.
- **Caches curados não viram fragmentos**: store do pnpm, `~/.npm`, caches do sistema
  e lixeira aparecem como UM achado agregado cada; o walk não desce dentro deles.
- **Symlinks nunca são seguidos** durante a varredura.
- Achados marcados por risco: `seguro` (cache regenerável), `revisar`, `cautela`.

## CLI

```sh
cargo install --path crates/hdc-cli   # ou use o binário de release

hdc scan                              # varre sua home (categorias padrão)
hdc scan --category duplicates        # inclui categorias opt-in
hdc scan --path ~/projetos --save relatorio.json
hdc report relatorio.json             # reabre um relatório salvo
hdc clean --from relatorio.json       # move achados para a lixeira
hdc clean --from relatorio.json --dry-run   # simula, não remove nada
hdc clean --rescan --category dev-artifacts # scan + limpeza direto
hdc categories                        # lista categorias
hdc --json scan                       # saída JSON para automação
```

## App desktop

Requisitos: Rust (stable), Node 20+ e pnpm.

```sh
cd app
pnpm install
pnpm tauri dev      # roda em modo desenvolvimento
pnpm tauri build    # gera o .app/.dmg
```

O app tem 6 telas: boas-vindas (escolha de categorias), progresso do scan em tempo real,
resultados com gráfico e seleção por risco, confirmação de limpeza (lixeira / permanente /
simulação), configurações (agendamento, limiares e exclusões) e mapa do disco em treemap
com drill-down. Tema claro/escuro automático.

Sem o Tauri (ex.: desenvolvimento da UI no navegador), `pnpm dev` roda com dados de
exemplo.

## Releases (DMG / MSI / Flatpak)

O workflow [release.yml](.github/workflows/release.yml) compila os instaladores no GitHub
Actions. Para publicar:

```sh
git tag v0.1.0 && git push origin v0.1.0
```

(ou rode manualmente em **Actions > Release > Run workflow** informando a tag).

Isso gera e anexa numa GitHub Release:

- **macOS**: `.dmg` Apple Silicon (`aarch64`) e Intel (`x86_64`);
- **Windows**: `.msi` (`x86_64`);
- **Linux**: pacote **Flatpak** (manifest em `packaging/flatpak/`).

> Agendamento semanal (LaunchAgent) e notificações do sistema são exclusivos do macOS —
> no Windows/Linux o scan, a limpeza, o treemap, o histórico e os ignorados funcionam
> normalmente, e o agendamento responde "não suportado".

## Desenvolvimento

```sh
cargo test --workspace                # testes (core + integração do CLI)
cargo clippy --workspace --all-targets
cargo fmt --all
cd app && pnpm build                  # typecheck + build do frontend
```

### Estrutura

```
crates/hdc-core    # motor: regras, scanner paralelo, relatório, limpeza, proteções
crates/hdc-cli     # binário hdc (clap)
app/               # frontend React + Tailwind v4 + shadcn/ui
app/src-tauri/     # backend Tauri expõe hdc-core via comandos/eventos
```

## Licença

MIT.
