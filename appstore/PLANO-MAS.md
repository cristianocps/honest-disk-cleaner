# Plano — Mac App Store ("Honest Disk Cleaner", US$ 4,99)

Publicação do app na Mac App Store (MAS) como **Honest Disk Cleaner**
(o nome "Fucking Honest Disk Cleaner" permanece na distribuição direta:
GitHub Releases, DMG/MSI/Flatpak).

## Restrições da MAS que moldam o produto

| Restrição Apple | Impacto no nosso app |
|---|---|
| Nome/metadata sem palavrões (Guideline 1.1) | Nome na loja: **Honest Disk Cleaner**; slogan edgy fica fora da loja |
| **App Sandbox obrigatória** | Sem varredura livre da home: o usuário concede pastas via NSOpenPanel; acesso persiste via security-scoped bookmarks |
| Proibido escrever em `~/Library/LaunchAgents` | Agendamento semanal **removido** do build MAS (feature flag `mas`) |
| Binários auxiliares herdam a sandbox | CLI `hdc` **não** entra no bundle MAS |
| App pago exige contrato "Paid Apps" + banco/impostos | Só o titular da conta preenche (App Store Connect) |

## O que já está pronto (neste repositório)

- `appstore/metadata/pt-BR.txt` e `en-US.txt` — nome, subtítulo, texto
  promocional, palavras-chave e descrição fiéis ao build MAS (sem prometer
  agendamento; destaque para sandbox, Lixeira, proteções e pague-uma-vez).
- `app/src-tauri/entitlements.mas.plist` — `app-sandbox`,
  `files.user-selected.read-write`, `files.bookmarks.app-scope`.
- `app/src-tauri/src/bookmarks.rs` — criar/resolver/persistir
  security-scoped bookmarks (`grant_root`/`restore_roots`), com testes.
- Comandos Tauri: `is_mas_build`, `grant_scan_root`, `restore_scan_roots`.
- Feature cargo `mas`: `install_schedule` recusa com mensagem honesta;
  GUI esconde o card de agendamento quando `isMasBuild()`.

## Engenharia restante (nossa)

1. **Fluxo de concessão de pastas (GUI)**
   - Adicionar `tauri-plugin-dialog` (NSOpenPanel nativo — a concessão da
     sandbox vem da Powerbox ao escolher a pasta).
   - Na Welcome do build MAS: lista de pastas concedidas (de
     `restoreScanRoots()`), botão "Adicionar pasta…" (`dialog.open({directory:true})`
     → `grantScanRoot(path)`), botão remover (descarta bookmark).
   - `getDefaultRoots` no MAS passa a ser as pastas concedidas; sem nenhuma,
     o scan fica desabilitado com explicação honesta.
   - Categorias "caches de pacotes" e "caches do sistema" apontam para caminhos
     fora das pastas concedidas → na sandbox elas só enxergam o que estiver sob
     as raízes concedidas; documentar na loja que a concessão da pasta home
     é o uso recomendado.
2. **Limpeza dentro da sandbox**: mover para a Lixeira via Foundation
   (`NSFileManager trashItemAtURL`) em vez de `fs::rename`, pois `~/.Trash`
   exige concessão própria — verificar comportamento do `trash` crate sob
   sandbox e ajustar `hdc-core/src/clean.rs` se necessário.
3. **Identidade MAS** (uma vez, no portal/App Store Connect):
   - App ID explícito `dev.honestdiskcleaner.app` com capability App Sandbox.
   - Certificados: **Apple Distribution** (assina o .app) e
     **Mac Installer Distribution** (assina o .pkg).
   - Provisioning profile Mac App Distribution para o App ID.
4. **Build/empacotamento MAS** (novo job no release.yml, matriz macOS):
   - `cargo tauri build -- --features mas` (ou `--features mas` via config),
     sem o alvo DMG — apenas `.app`.
   - `codesign --deep --force --options runtime --entitlements
     app/src-tauri/entitlements.mas.plist --sign "Apple Distribution: …"`
     (assinar frameworks/dylibs internos **antes** do bundle).
   - `productbuild --component App.app /Applications --sign
     "Mac Installer Distribution: …" HonestDiskCleaner.pkg`.
   - Upload: `xcrun altool --upload-app --type macos -f pkg --apiKey …
     --apiIssuer …` (mesma chave API já usada na notarização) ou Transporter.
5. **Screenshots MAS** (obrigatório): 1280×800 ou 1440×900 — já temos a
   automação por região de janela; refazer com o nome novo na janela.
6. **Nome/janela**: no build MAS, título da janela e "About" como
   "Honest Disk Cleaner" (productName alternativo via config de feature).

## Checklist do titular (App Store Connect) — não automatizável

1. Assinar o contrato **Paid Apps** e preencher banco + impostos
   (Agreements, Tax, and Banking). Sem isso, app pago não entra em review.
2. Criar o app: nome "Honest Disk Cleaner", SKU `honest-disk-cleaner`,
   bundle ID `dev.honestdiskcleaner.app`.
3. Preço: **Tier 5 (US$ 4,99)**.
4. Colar metadata de `appstore/metadata/pt-BR.txt` (português-Brasil) e
   `en-US.txt` (inglês); subir screenshots.
5. Política de privacidade (URL obrigatória): o app não coleta nada —
   publicar uma página curta dizendo isso (pode ser no README do GitHub)
   e usar a URL. No questionário de privacidade: **nenhum dado coletado**.
6. Enviar para revisão respondendo: app sandboxed, acesso a arquivos apenas
   via pastas concedidas pelo usuário, sem login obrigatório, sem IAP.

## Registro Apple — concluído via App Store Connect API (2026-12-15)

- **Bundle ID**: `dev.honestdiskcleaner.app` ("Honest Disk Cleaner", id
  `QK8K5HF9BN`, team `6V68Y3487N`). In-App Purchase permanece ligado no
  App ID (a Apple não deixa remover; não usamos IAP — o app é pago).
- **Certificados** (importados no login keychain):
  `3rd Party Mac Developer Application: Cristiano Silva (6V68Y3487N)`
  (assina o `.app` — codesign) e
  `3rd Party Mac Developer Installer: ...` (productbuild do `.pkg`).
- **Provisioning profile**: `Honest Disk Cleaner MAS` (tipo MAC_APP_STORE,
  uuid `7e5ac619-ec39-48ae-a220-716bb0fab330`, expira 2027-12-15), instalado
  em `~/Library/MobileDevice/Provisioning Profiles/`.
- Renovação: refazer CSR → `POST /v1/certificates` → importar `.p12`;
  profile expira junto do certificado de aplicação.
- Notas ao revisor (sugestão): *"Utility that scans user-granted folders for
  reclaimable disk space. Access is granted exclusively via NSOpenPanel and
  persisted with security-scoped bookmarks; the app sandbox has no other file
  entitlements. Deletion moves items to the Trash only after explicit user
  confirmation. No account, no network features."*

## Riscos de revisão conhecidos

- "App com funcionalidade mínima/similar a outros" (Guideline 4.2/4.3):
  mitigamos com a descrição honesta + treemap + código aberto.
- Uso de `files.user-selected.read-write` será questionado: justificativa —
  mover achados para a Lixeira exige escrita nas pastas concedidas.
- Pedido de demo/vídeo: preparar um scan de uma pasta de testes com
  node_modules grande.
