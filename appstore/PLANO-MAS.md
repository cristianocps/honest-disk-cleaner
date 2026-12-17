# Plano — Mac App Store ("Honest Disk Cleaner", grátis até mar/2027, depois US$ 4,99)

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
4. ~~**Build/empacotamento MAS**~~ — **feito**: job `mas` em
   `.github/workflows/release.yml` (ver seção "Publicação automática" abaixo).
5. ~~**Screenshots MAS**~~ — **feito**: `appstore/screenshots/` (2560×1600).
6. ~~**Nome/janela**~~ — **feito**: `tauri.mas.conf.json` sobrescreve
   productName/título; a GUI adapta slogan/botão via `isMasBuild()`.

## Publicação automática (CI)

O job `mas` do `release.yml` roda em tag `v*` (ou dispatch manual) e faz, no
runner `macos-latest`:

1. Build universal (arm64 + x86_64): `pnpm tauri build --target
   universal-apple-darwin --bundles app --config src-tauri/tauri.mas.conf.json
   -- --features mas` (assinatura ad-hoc nesse estágio).
2. Keychain temporário com os dois certificados MAS (criado, populado e
   destruído no próprio job).
3. Embute `embedded.provisionprofile` e assina o `.app` com
   `codesign --force --deep --options runtime --entitlements
   src-tauri/entitlements.mas.plist --sign "$MAS_APP_SIGNING_IDENTITY"`.
4. `productbuild --component … --sign "$MAS_INSTALLER_SIGNING_IDENTITY"` →
   `HonestDiskCleaner-<tag>.pkg` (também publicado como artifact `mas-pkg`).
5. Upload à App Store Connect: `xcrun altool --upload-app --type macos
   --apiKey … --apiIssuer …` (a chave `.p8` vai para `~/private_keys/`, onde o
   altool procura). O build aparece no ASC para anexar à versão e submeter.

### Secrets necessários no GitHub (repo → Settings → Secrets)

| Secret | Conteúdo |
|---|---|
| `MAS_APP_CERTIFICATE` | p12 base64 do cert. **Mac App Distribution** (`base64 -i app.p12 \| pbcopy`) |
| `MAS_APP_CERTIFICATE_PASSWORD` | senha do p12 acima |
| `MAS_APP_SIGNING_IDENTITY` | `3rd Party Mac Developer Application: Cristiano Silva (6V68Y3487N)` |
| `MAS_INSTALLER_CERTIFICATE` | p12 base64 do cert. **Mac Installer Distribution** |
| `MAS_INSTALLER_CERTIFICATE_PASSWORD` | senha do p12 acima |
| `MAS_INSTALLER_SIGNING_IDENTITY` | `3rd Party Mac Developer Installer: Cristiano Silva (6V68Y3487N)` |
| `MAS_PROVISIONING_PROFILE` | base64 do `.provisionprofile` MAS |
| `APPLE_API_KEY` / `APPLE_API_ISSUER` / `APPLE_API_KEY_P8` | já usados na notarização (reutilizados no upload) |

Exportar a partir do keychain local:

```sh
security find-certificate -c "3rd Party Mac Developer Application" \
  -p ~/Library/Keychains/login.keychain-db  # confere presença
# Keychain Access → exportar cada cert (+ chave privada) como .p12, depois:
base64 -i app_dist.p12 | pbcopy        # → MAS_APP_CERTIFICATE
base64 -i installer_dist.p12 | pbcopy  # → MAS_INSTALLER_CERTIFICATE
base64 -i "$HOME/Library/MobileDevice/Provisioning Profiles/7e5ac619-ec39-48ae-a220-716bb0fab330.provisionprofile" | pbcopy
# → MAS_PROVISIONING_PROFILE
```

> A versão da loja vem de `app/src-tauri/tauri.mas.conf.json` (`version`),
> **independente da tag do GitHub** — incrementar a cada build enviado à
> revisão (ex.: 1.0.0 → 1.0.1).

## Checklist do titular (App Store Connect) — não automatizável

1. Assinar o contrato **Paid Apps** e preencher banco + impostos
   (Agreements, Tax, and Banking) **quando o CNPJ existir** — até lá o app
   é distribuído gratuito, que não exige o contrato pago.
2. Criar o app: nome "Honest Disk Cleaner", SKU `honest-disk-cleaner`,
   bundle ID `dev.honestdiskcleaner.app`.
3. Preço: **grátis (US$ 0) até 28/02/2027**, depois **Tier 5 (US$ 4,99)** —
   já agendado no price schedule do ASC (override manual de $0.00 em todos
   os territórios com fim em 2027-02-28; base USA Tier 5 a partir de
   2027-02-28). Motivo: sem CNPJ não há como receber pagamentos.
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
