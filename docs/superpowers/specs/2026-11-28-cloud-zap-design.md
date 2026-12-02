# Design do Projeto: Cloud Zap

**Data:** 2026-11-28  
**Base técnica:** `hebergutenberg/zapfast` (Rust + `egui` + `fastframe` + `oxidezap/whatsapp-rust`)  
**Referência de recursos:** `hebergutenberg/zapive` (Rust + `Slint` + `whatsapp-rust`)  
**Diretório do projeto:** `C:\Users\Administrator\.gemini\antigravity\scratch\cloud-zap`

---

## 1. Intenção e Porquê

Criar a versão própria, nativa e profissional de cliente desktop do WhatsApp chamada **Cloud Zap**, partindo da base do **ZapFast** (Rust + `egui`, chamadas 1:1 e em grupo, criação de grupos, bloqueio de contatos, etiquetas, mensagens interativas, figurinhas Lottie e arquitetura enxuta), incorporando **todas as funções e opções visuais do Zapive** e adicionando **recursos profissionais de produtividade, privacidade e acabamento**.

Problemas imediatos resolvidos na raiz:
1. **Teclado Windows / ABNT2:** corrigir a digitação de **acentos (*dead keys*)**, **interrogação (`?`)**, **contrabarra (`\`)** e **barra (`/`)** que hoje falham no ZapFast.
2. **Idioma padrão:** abrir em **Português do Brasil (`pt-BR`)** por padrão, mantendo todos os outros idiomas selecionáveis.
3. **Pagamentos Pix / Links de pagamento (`NativeFlowMessage`):** resolver o cartão *"Interactive message / More content in WhatsApp Web or on your phone"* para cobranças e chaves Pix enviadas por contatos/empresas no WhatsApp Brasil (`payment_info` / `review_and_pay` / `pix_static_code` / `pix_dynamic_code` / `payment_link`).

---

## 2. Objetivos, Não-objetivos e Anti-objetivos

### Objetivos
- Criar um cliente nativo independente chamado **Cloud Zap** (executável `cloud-zap`, logo/ícone próprio, tema próprio, janela, bandeja, notificações, instalador Windows Inno Setup + modo portátil e pastas de dados próprias).
- Definir **Português do Brasil (`pt-BR`)** como idioma padrão de fábrica e traduzir 100% das novas interfaces para `pt-BR`.
- Corrigir definitivamente a digitação no Windows (ABNT2 e layouts internacionais): acentos (`á`, `é`, `í`, `ó`, `ú`, `ã`, `õ`, `â`, `ê`, `ô`, `à`, `ç`), `?`, `\`, `/` e demais caracteres via `AltGr` ou teclas dedicadas.
- Portar **todos** os recursos e opções visuais do Zapive para o Cloud Zap:
  1. **Temas e aparência do Zapive:** estilo **Liquid Glass vs Opaco** aplicável a qualquer tema + **papel de parede com cores HEX livres** (fundo e doodles) e **slider de intensidade dos doodles** com prévia ao vivo.
  2. **Privacidade avançada:** **anti-delete** (manter mensagens apagadas pelo remetente), **desfoque (*blur*)** independente para nomes, fotos, textos e mídia, e recibos de leitura desligados por padrão em novas instalações.
  3. **Visualizador de PDF interno** (`pdfium-render` com download sob demanda).
  4. **Visualizador de Status/Stories** e seção de **Comunidades**.
  5. **Fila offline persistente (Outbox)** no banco SQLite criptografado.
  6. **Tradução offline local** (CTranslate2 + SentencePiece + modelos Argos OPUS-MT com pivô automático via inglês + detecção automática `lingua`).
  7. **Servidor MCP local para IA** (opt-in, `127.0.0.1`, Bearer token).
  8. **Busca de GIFs sem API key** (Openverse como padrão, mantendo GIPHY opcional) e **velocidade de áudio até 3x** (`1x`, `1.5x`, `2x`, `2.5x`, `3x`).
- Adicionar os **7 diferenciais profissionais** aprovados:
  1. **Identidade visual própria "Cloud Zap"** (logo vetorial SVG + `.ico` + tema exclusivo **Cloud Zap Escuro/Claro** compatível com *Liquid Glass* e *Opaco*).
  2. **Respostas Rápidas / Snippets locais (`/atalho`)** no compositor.
  3. **Notas privadas por contato/grupo** no painel de informações (armazenadas no SQLite criptografado local).
  4. **Bloqueio automático por inatividade** (desligado / 5 / 15 / 30 min) + **Atalho de Privacidade (`Ctrl+Shift+P`)** para ativar/desativar o *Blur* em um instante.
  5. **Downloads automáticos granulares por tipo de mídia** (Fotos, Áudios, Vídeos, Documentos, Figurinhas) + **gestão/limpeza de cache de mídia** (mostrando uso em disco sem apagar histórico).
  6. **Paleta de Comandos (`Ctrl+Shift+K`)** para navegação rápida por teclado entre conversas, contas, temas, privacidade e páginas.
  7. **Empacotamento Windows profissional** (script Inno Setup `CloudZap-Setup.exe` + suporte a modo portátil com `cloud-zap-portable.txt`, incluindo `ctranslate2.dll` e `libiomp5md.dll`).
- **Suporte a Pagamentos Pix / Links de pagamento no WhatsApp Brasil:** decodificar e renderizar botões nativos `payment_info` e `review_and_pay` (`pix_static_code`, `pix_dynamic_code`, `payment_link`, `boleto`, `total_amount` / `order`) exibindo recebedor, valor em R$, chave/código e botão funcional **"Copiar código Pix" / "Copiar chave Pix"** (e abrir link de pagamento quando presente), com reclassificação (*backfill*) das mensagens já arquivadas.
- Preservar integralmente os recursos já existentes do ZapFast (multi-conta, chamadas 1:1 e em grupo com AEC3, SQLCipher, etiquetas, enquetes, figurinhas, mensagens interativas, seleção multi-mensagem, exportação `.txt`/`.zip`).

### Não-objetivos
- Não publicar/postar novos Status (apenas visualização, igual ao Zapive).
- Não criar backend hospedado, conta Cloud Zap ou telemetria.
- Não migrar automaticamente nem alterar sessões/arquivos existentes do ZapFast ou FastsApp.
- Não adicionar envio em massa, agendado ou respostas automáticas no cliente (snippets `/atalho` são expansão 100% manual no compositor).
- Não suportar outros mensageiros além do WhatsApp.

### Anti-objetivos
- Qualquer regressão na digitação de português no Windows (acentos duplicados/engolidos, `?`, `\`, `/` bloqueados ou `AltGr` disparando atalhos).
- Servidor MCP ligado por padrão, sem autenticação, acessível fora de `127.0.0.1` ou respondendo enquanto o App Lock estiver trancado.
- Quebrar o banco criptografado SQLCipher ou misturar dados/notas/outbox entre contas.
- Travar a thread de UI do `egui` durante tradução, renderização de PDF, downloads ou chamadas MCP.

---

## 3. Restrições e Ambiente

- **Plataforma principal:** Windows 10/11 x64 (mantendo compatibilidade de código para Linux/macOS).
- **Toolchain local verificada:** Rust `1.100.0` (edition 2024), Visual Studio 2022 Build Tools (`MSVC 14.44.35207`).
- **Build nativo:** `opus` (do ZapFast) e `sentencepiece` (do Zapive) exigem `cmake`; CTranslate2 no Windows usa `scripts/fetch-ctranslate2.ps1` para baixar a wheel oficial verificada por SHA-256, gerar `ctranslate2.lib` e copiar `ctranslate2.dll` + `libiomp5md.dll` ao lado do executável.
- **Auto-update:** desativado por padrão até configuração de repositório/chave própria do Cloud Zap, impedindo qualquer download acidental do ZapFast oficial (`crmne/zapfast`).
- **Patches locais:** mantidos apenas para o estritamente necessário (`vendor/egui-winit`, `vendor/winit`, e `vendor/ctranslate2-*` fora do git).

---

## 4. Abordagens Consideradas

### Abordagem A — Base ZapFast (`egui`) com port fiel e modular do Zapive + extras profissionais *(Escolhida)*
- Parte do código do ZapFast, renomeia e isola completamente como Cloud Zap, aplica patch local em `egui-winit`/`winit` para ABNT2, muda o idioma padrão para `pt-BR`, e porta todos os módulos do Zapive (incluindo CTranslate2 nativo in-process atrás da feature `translation` ativa por padrão) + os 7 recursos profissionais + suporte ampliado a figurinhas.
- **Trade-off:** Entrega paridade real 1:1 com o Zapive (modelos `.argosmodel` rodando offline no processo) mantendo 100% do visual e extras do ZapFast; no Windows distribui `ctranslate2.dll` e `libiomp5md.dll` junto do executável.

### Abordagem B — Base ZapFast com tradução via serviço externo *(Descartada)*
- Evitaria CTranslate2/SentencePiece em C++, mas perderia a experiência autocontida de baixar modelos e traduzir dentro do app sem instalar ferramentas externas.

### Abordagem C — Partir do Zapive (`Slint`) *(Descartada)*
- Contraria o pedido de fazer uma versão própria do ZapFast e perderia chamadas em grupo, criação de grupos, bloqueio de contatos, etiquetas, mensagens interativas e figurinhas Lottie.

---

## 5. Arquitetura e Decisões Detalhadas

### 5.1 Identidade, Pastas, Modo Portátil e Isolamento ("Cloud Zap")
- **Nome de exibição:** `Cloud Zap`
- **Pacote / binário / crate:** `cloud-zap` (`cloud_zap` na lib)
- **Diretórios (`src/paths.rs`):**
  - Modo instalado: `ProjectDirs::from("com", "cloudzap", "cloud-zap")`, log `cloud-zap.log`, serviço de keyring `cloud-zap`, single-instance `cloud-zap:`.
  - **Modo portátil** *(decisão de arquitetura)*: ativado quando existe `cloud-zap-portable.txt` ao lado de `cloud-zap.exe` ou via flag `--portable`. Usa subpastas `data/config`, `data/state`, `data/cache`, `data/run` no diretório do executável. Para permitir coexistência segura com uma versão instalada na mesma máquina e portabilidade real:
    - O lock de instância única inclui um hash curto do diretório do executável (`cloud-zap-portable-<hash>:` no lugar do lock global).
    - As chaves locais do SQLCipher e token MCP no modo portátil ficam em um arquivo de chaves protegido dentro de `data/state/` (em vez do keyring global da máquina), com aviso explícito nas Configurações recomendando ativar uma senha no *App Lock* caso a pasta seja transportada em pendrive.
  - Remoção de `adopt_previous_names()` para `fastsapp`/`fastwhatsapp`/`zapfast` — Cloud Zap nunca toca dados de instalações existentes do ZapFast.
- **Identidade de dispositivo no WhatsApp:** `Cloud Zap (<hostname>)`.
- **Logo e Ícones:** logo vetorial original **Cloud Zap** (`packaging/icons/cloud-zap.svg`, `packaging/icons/cloud-zap-small.svg`, `packaging/windows/cloud-zap.ico`) combinando nuvem + raio/balão de mensagem em tons de azul-ciano/esmeralda, usado na janela, bandeja, notificações e instalador.
- **Atualizador (`src/updates.rs`):** `check_for_updates` e `download_updates_automatically` desligados por padrão, com URLs/chaves desvinculadas de `crmne/zapfast`.

### 5.2 Idioma Padrão: Português do Brasil (`pt-BR`)
- Em `src/i18n.rs`:
  - `#[default]` em `Locale::PortugueseBrazil`.
  - `resolve(None)` retorna `Locale::PortugueseBrazil` em produção (abrindo em Português do Brasil mesmo em Windows instalado em inglês), mantendo escolha explícita de qualquer um dos 12 idiomas em Configurações → Aparência → Idioma.
  - Sob `cfg!(test)`, `detect()` permanece determinístico (`Locale::English`) para manter a suíte herdada do ZapFast verde, com testes novos validando `Locale::default() == Locale::PortugueseBrazil` e as novas traduções `pt-BR`.
- Todas as novas strings terão tradução completa em `assets/i18n/pt-BR.po` (e referências "ZapFast" atualizadas para "Cloud Zap").

### 5.3 Correção do Teclado Windows / ABNT2 (acentos, `?`, `\`, `/`)
Causa raiz diagnosticada em `crmne/egui` (`06da5ee2`) e `crmne/winit` (`dc09323e`):
1. **`AltGr` descartado no `egui-winit` (`vendor/egui-winit/src/lib.rs`):**
   - No Windows, `AltGr` ativa `ctrl = true` e `alt = true` (`command = true`).
   - `on_keyboard_input` descarta `Event::Text` sempre que `ctrl || command || mac_cmd` está ativo, e `is_copy_command`/`is_cut_command`/`is_paste_command` não verificam `!alt`.
   - **Correção:** definir `let is_altgr = cfg!(target_os = "windows") && self.modifiers.ctrl && self.modifiers.alt;` — quando `is_altgr`, não acionar `Cut`/`Copy`/`Paste` nem marcar `is_cmd`, liberando `AltGr+Q` (`/`), `AltGr+W` (`?`), `AltGr+E` (`°`), `AltGr+C` (`₢`), `AltGr+[` (`ª`), `AltGr+]` (`º`), etc.
2. **Teclas ABNT2 dedicadas (`\` / `|` em `IntlBackslash`/`VK_OEM_102` e `/` / `?` em `IntlRo`/`VK_ABNT_C1`):**
   - Garantir em `vendor/winit` e `vendor/egui-winit` que essas teclas produzam `Event::Text` com o caractere real do layout Windows sem depender de mapeamento em `key_from_key_code`.
   - Em `src/ui/keys.rs`: garantir que `Modifiers::COMMAND` nos atalhos (como `Ctrl+/`) rejeite eventos onde `modifiers.alt` está ativo (`AltGr`), e que `?` nunca seja consumido quando `text_edit_focused()`.
3. **Acentos (*dead keys* `´`, `~`, `^`, `` ` ``, `¨`) no Windows:**
   - Em `vendor/winit/src/platform_impl/windows/keyboard_layout.rs`: usar flag `0x04` (*do not change keyboard state*) em `ToUnicodeEx` no Windows 10+ para nunca corromper o buffer de *dead key* do sistema ao consultar o layout.
   - Em `vendor/egui-winit/src/lib.rs`: evitar chamadas redundantes de `set_ime_cursor_area` / toggle `set_ime_allowed(false); set_ime_allowed(true);` quando o retângulo IME não mudou, evitando cancelar composição ativa de acentos no Windows.
   - Cobrir com testes unitários automatizados (`AltGr`, `IntlBackslash`, `IntlRo`, `Ctrl+/` vs `AltGr+Q`, *dead keys*).

### 5.4 Suporte a Pagamento Pix e Links de Pagamento (`payment_info` / `review_and_pay`)
No WhatsApp Brasil, cobranças e chaves Pix chegam como `InteractiveMessage` → `NativeFlowMessage` com botão `name = "payment_info"` ou `"review_and_pay"`, cujo `buttonParamsJson` traz `payment_settings` (`pix_static_code` com `merchant_name`/`key`/`key_type`, `pix_dynamic_code` com `code`/`merchant_name`, `payment_link` com `uri` ou `boleto`), `total_amount` (`value`/`offset`), `currency` e `reference_id` — sem `display_text` na raiz. Por isso o ZapFast descartava o botão e mostrava apenas *"Interactive message / More content in WhatsApp Web or on your phone"*.

No Cloud Zap (`src/backend/worker/interactive.rs` + `replies.rs`):
1. **Parser dedicado para `payment_info` e `review_and_pay`:**
   - Extrai e formata no cartão da mensagem: título **"Pagamento Pix"** (ou **"Cobrança"**), nome do recebedor (`merchant_name`), valor formatado (`R$ 150,00` quando `total_amount`/`order` presente), referência/itens do pedido (se houver) e tipo da chave (`CPF`, `CNPJ`, `E-mail`, `Telefone`, `Chave aleatória`).
   - Gera botão clicável funcional usando `InteractiveAction::Copy(...)` já existente no ZapFast:
     - **"Copiar código Pix"** para `pix_dynamic_code.code` (Pix Copia e Cola EMV `000201...`), ou
     - **"Copiar chave Pix"** para `pix_static_code.key` (e/ou gera payload EMV copiável quando aplicável).
   - Se o pagamento trouxer `payment_link` (`http://` ou `https://` validado por `web_url`), gera botão clicável **"Abrir link de pagamento"** abrindo no navegador padrão.
   - Se `cta_copy` vier com `code` além de `copy_code`, aceita ambos os campos.
2. **Backfill automático no `archive.db`:** incrementar a versão de backfill de mensagens interativas para que mensagens Pix já recebidas anteriormente como `"Interactive message"` sejam reclassificadas automaticamente a partir do protobuf bruto armazenado no banco.
3. **Figurinhas:** preservar todo o suporte nativo já funcional do ZapFast (`stickerMessage`, `lottieStickerMessage`, `stickerPackMessage`) e estender `sticker_of()` para também aceitar `audioStickerMessage`.

### 5.5 Temas, Estilo Liquid Glass/Opaco e Papel de Parede Avançado
- **Tema exclusivo "Cloud Zap":**
  - Adicionar `ThemeChoice::CloudZap` (variantes Escuro e Claro acompanhando o tema do sistema, ou escolha direta) com paleta grafite-azulado/branco-neve e acento azul-ciano `#0ea5e9` / `#38bdf8` com contraste WCAG AA, mantendo `System`, `Light`, `Dark`, `Messages` e paletas JSON personalizadas.
- **Estilo *Liquid Glass* vs *Opaco* (do Zapive):**
  - Novo campo `theme_style: ThemeStyle` (`Glass` | `Opaque`, padrão `Glass`) em `Settings`, aplicável a **qualquer** tema.
  - No Windows 11 22H2+ (build >= 22621), `src/backdrop.rs` aplica `DWMSBT_TRANSIENTWINDOW` / `DWMSBT_MAINWINDOW` com painéis translúcidos, borda sutil de 1 px (`glass_edge`) e fallback automático para *Opaco* quando a janela perde foco (evitando cinza chapado do DWM) ou em Windows 10/plataformas sem suporte.
- **Papel de parede avançado do chat (do Zapive):**
  - Na página de Papel de Parede: cor de fundo em HEX livre (`#RRGGBB`), cor dos desenhos (*doodles*) em HEX livre (`#RRGGBB`) + presets, slider de **intensidade dos doodles** (`0%` a `100%`), prévia ao vivo com bolhas recebida/enviada e botão **"Restaurar padrão"**.

### 5.6 Privacidade Avançada (Anti-delete + Blur + Bloqueio Automático)
- **Anti-delete (`apply_sender_deletes: bool`, padrão `false`):**
  - Campo em `AccountSettings` e coluna `revoked_by_sender` em `messages` no `archive.db` (migração não-destrutiva).
  - Quando `false`, revogações recebidas preservam o conteúdo original com selo discreto *"Apagada pelo remetente"*.
- **Modo Desfoque / Blur (`src/settings.rs` + `src/ui/`)** *(decisão de arquitetura)*:
  - Implementado em `egui` padrão (sem render passes GPU extras): **texturas pré-borradas em cache** para avatares/imagens/vídeos + **máscaras/barras foscas** sobre nomes e textos, revelando temporariamente ao passar o mouse ou focar via teclado.
  - Quatro sub-opções em Configurações → Privacidade (`blur_names`, `blur_avatars`, `blur_messages`, `blur_media`, todas `true` por padrão para que o atalho funcione imediatamente) controladas pela chave mestre `privacy_blur_active` (padrão `false`), acessível por botão na barra lateral (`rail.rs`) e atalho **`Ctrl+Shift+P`**.
  - Quando `privacy_blur_active == true`, também oculta prévias nas notificações do sistema e borra prévias no visualizador de Status e PDF até hover/revelar.
- **Bloqueio automático por inatividade (`auto_lock_minutes: u32`, padrão `0` = desligado; opções `0 / 5 / 15 / 30` min):**
  - Com senha de *App Lock* configurada, dispara `Action::LockApp` após o período configurado sem eventos de teclado/mouse na janela.
- **Recibos de leitura:** mantém o toggle existente por conta, com padrão `false` em novas instalações.

### 5.7 Visualizador de PDF Interno (`src/pdf.rs` + `src/ui/pdf_viewer.rs`)
- Worker dedicado (`PdfWorker`) com `pdfium-render`.
- Carrega `pdfium.dll` de (1) diretório do exe, (2) `<state>/pdfium/pdfium.dll` ou (3) sistema. Se ausente, oferece botão integrado para baixar (~7 MB de `bblanchon/pdfium-binaries`) com progresso e opção *"Abrir com outro app"*.
- Overlay modal `egui` com barra superior (nome do arquivo, página atual/total, zoom `-` / `100%` / `+`, "Abrir com outro app", "Salvar como", fechar `Esc`), cache LRU de páginas renderizadas e navegação por scroll ou `←`/`→`/`PgUp`/`PgDn`.

### 5.8 Status / Stories e Comunidades
- **Status / Stories (`src/status.rs`, `src/archive/status.rs`, `src/ui/status.rs`)** *(decisão de arquitetura)*:
  - Worker intercepta `status@broadcast`, persiste na tabela `statuses` do SQLite criptografado (expiração automática após 24h) com autor, tipo (texto/foto/vídeo), legenda, timestamp e protobuf bruto.
  - **Privacidade e banda:** mídia de Status é baixada **sob demanda** ao abrir o story (não consome banda em background para todos os contatos); confirmação de visualização respeita rigorosamente `send_read_receipts` da conta (padrão `false`).
  - Novo destino **Status** na barra lateral (`rail.rs`) com bolinha indicadora de não vistos + visualizador em overlay com barras de progresso, `←`/`→`, texto, foto e vídeo via `src/video.rs`.
- **Comunidades (`src/archive.rs` + `src/ui/rail.rs` + `src/ui/chats.rs`)** *(decisão de arquitetura)*:
  - Persiste `is_community`, `parent_community_jid`, `is_community_announce` a partir dos metadados de grupo do `whatsapp-rust`.
  - Novo destino **Comunidades** na barra lateral listando cada comunidade de forma expansível com grupo de avisos e subgrupos já ingressados; os subgrupos continuam acessíveis normalmente nas buscas e conversas recentes (igual ao Zapive).

### 5.9 Fila Offline Persistente (Outbox)
- *(Decisão de arquitetura)* Suporta **texto e anexos de mídia** (fotos, vídeos, notas de voz, documentos e figurinhas).
- Tabela `outbox` em `archive.db` (criptografado por conta): `id` (pré-gerado deterministicamente no formato `3EB0...` para idempotência no retry), `chat_id`, `kind`, `payload_json`, `reply_to`, `mentions`, `state` (`Queued`, `Sending`, `Uncertain`, `Failed`), `error`, `created_at`.
- Arquivos de mídia enfileirados offline são copiados/preparados em `<account_state>/outbox/<id>` (removidos automaticamente ao enviar ou cancelar) para não falharem se o arquivo original for movido ou apagado.
- Ao reiniciar, itens em `Sending` viram `Uncertain` (exibindo botão manual de Reenviar ou Cancelar). Ao reconectar, o worker drena `Queued` em FIFO com backoff.

### 5.10 Tradução Offline Local (CTranslate2 + Argos OPUS-MT)
- Feature Cargo `translation` ativa em `default = ["translation"]`.
- Dependências sob `translation`: `ct2rs`, `sentencepiece`, `lingua` (10 idiomas: `pt`, `en`, `es`, `fr`, `de`, `zh`, `ja`, `ru`, `it`, `ar`), `unicode-script`.
- `scripts/fetch-ctranslate2.ps1` + `build.rs` + `.cargo/config.toml` linkando `ctranslate2.lib` com `/DELAYLOAD:ctranslate2.dll` e copiando `ctranslate2.dll` + `libiomp5md.dll` para a pasta de build.
- **Pivô automático via inglês e persistência** *(decisão de arquitetura)*:
  - Porta `src/translation/` do Zapive com suporte nativo a **tradução em 2 saltos via inglês (`X → en → pt`)** quando não houver pacote direto, resolvendo/indicando automaticamente os pacotes pré-requisito na tela de Configurações.
  - Traduções concluídas são persistidas em tabela `message_translations (chat_id, message_id, target_lang, source_lang, translated_text)` no `archive.db` (invalidadas automaticamente se a mensagem for editada), evitando retraduzir ao trocar de conversa ou reiniciar.
- UX: menu da mensagem → **"Traduzir"** / **"Mostrar original"**, tradução automática opcional por idioma (alvo padrão: **Português**), e seção **Tradução** em Configurações para baixar/remover modelos Argos OPUS-MT com progresso.

### 5.11 Servidor MCP Local para IA (Opt-in)
- Módulo `src/mcp.rs` portado do Zapive (`rust-mcp-sdk` + `axum`, streamable HTTP em `127.0.0.1:<porta>`, porta padrão `47823`).
- **Segurança e multi-conta** *(decisão de arquitetura)*:
  - **Desligado por padrão** (`mcp_enabled: false`), bind exclusivo em `127.0.0.1`, Bearer token aleatório de 32 bytes, validação de `Origin` contra DNS rebinding.
  - **Fronteira de App Lock:** enquanto o app estiver bloqueado (manualmente ou por `auto_lock_minutes`), o middleware MCP rejeita **todas** as requisições com `403 Locked`.
  - **Roteamento multi-conta:** opera na conta ativa por padrão, expondo também `list_accounts` e parâmetro opcional `account_id` nas demais ferramentas para evitar ambiguidade em setups com mais de um número.
  - **Offline:** `send_message` via MCP retorna erro explícito quando offline (não enfileira silenciosamente no outbox).
- **Ferramentas:** `list_accounts`, `list_chats`, `list_labels`, `create_label`, `set_chat_label` *(reaproveitando o subsistema completo de etiquetas já existente no ZapFast em `src/archive/labels.rs`)*, `find_unanswered_chats`, `read_messages`, `search_messages`, `get_chat_info`, `send_message`, `mark_read`, `react`.
- **UX em Configurações → Integração IA (MCP):** aviso claro sobre risco de conta/termos do WhatsApp, switch ligar/desligar, porta, token mascarado + botões **Copiar token**, **Regenerar token** e **Copiar configuração JSON** (Claude Desktop / Cursor).

### 5.12 Produtividade e Extras Profissionais
- **Respostas Rápidas / Snippets (`/atalho`):** armazenadas em `settings.json`, popover filtrável no compositor ao digitar `/`, gerenciamento em **Configurações → Respostas Rápidas**.
- **Notas Privadas por Contato/Grupo:** tabela `chat_notes (chat_id PRIMARY KEY, body TEXT, updated_at INTEGER)` no `archive.db` criptografado por conta; editor multilinha com salvamento automático no painel de informações (`src/ui/info.rs`).
- **Downloads Granulares por Tipo + Gestão de Cache:** 5 flags independentes em `AccountSettings` (`photos`, `audio`, `videos`, `documents`, `stickers`, padrão `true`; notas de voz sempre baixam) + medidor de espaço do cache em background e botão **"Limpar cache de mídia"** (com confirmação, preservando `session.db` e `archive.db`).
- **Paleta de Comandos (`Ctrl+Shift+K`):** busca rápida de conversas, troca de conta, Modo Privacidade (Blur), temas/Liquid Glass, páginas e ações.
- **GIFs via Openverse + Áudio até 3x:** Openverse como provedor padrão sem API key (GIPHY opcional); notas de voz em `1.0x → 1.5x → 2.0x → 2.5x → 3.0x` com preservação de pitch.
- **Empacotamento Windows (`packaging/windows/`):** script Inno Setup `cloud-zap.iss` empacotando `cloud-zap.exe`, `ctranslate2.dll`, `libiomp5md.dll`, `cloud-zap.ico`, atalhos e autostart + script de geração do pacote portátil `.zip` com `cloud-zap-portable.txt`.

---

## 6. Estratégia de Entrega Incremental e Verificação

1. **Fundação Cloud Zap + Identidade:** cópia limpa do ZapFast em `scratch/cloud-zap`, rebrand completo, logo/ícone próprio, modo portátil + pastas/keyring isolados, desativação do updater upstream, idioma padrão `pt-BR`.
2. **Correção do Teclado Windows/ABNT2:** vendorização e patch de `egui-winit` e `winit`, ajustes em `src/ui/keys.rs`, testes unitários (`AltGr`, `IntlBackslash`, `IntlRo`, *dead keys*) e validação de compilação.
3. **Pagamentos Pix / Links de Pagamento (`payment_info` / `review_and_pay`):** parser de Pix estático/dinâmico e link de pagamento com botão copiar/abrir + backfill automático no `archive.db`.
4. **Aparência & Temas do Zapive + Cloud Zap:** tema exclusivo Cloud Zap (Claro/Escuro), estilo **Liquid Glass vs Opaco** global (Win11 backdrop + fallback sem foco), papel de parede avançado (HEX livre + cor/intensidade dos doodles).
5. **Privacidade & Produtividade:** Anti-delete, Blur (`Ctrl+Shift+P`), bloqueio automático por inatividade, downloads granulares + limpeza de cache, respostas rápidas (`/atalho`), notas privadas no painel de info, paleta de comandos (`Ctrl+Shift+K`), GIFs Openverse e áudio até 3x.
6. **Outbox Offline Persistente.**
7. **Visualizador de PDF Interno (`pdfium-render`).**
8. **Status/Stories + Comunidades.**
9. **Tradução Offline Local (CTranslate2 + SentencePiece + Argos OPUS-MT com pivô inglês + `lingua`).**
10. **Servidor MCP Local (Opt-in) + Tradução completa `pt-BR.po` + Empacotamento Windows (`cloud-zap.iss`) + Build Release e verificação final.**

---

## 7. O que fica a cargo do implementador
- Organização interna dos módulos em `src/`, versões de migração do SQLite (`archive.db`) e ícones SVG adicionais no estilo Lucide.
- Valores exatos de opacidade/blur/espaçamento nos temas seguindo `theme::Palette` e WCAG AA.
- Adaptações pontuais de API entre `oxidezap/whatsapp-rust` e `jlucaso1/whatsapp-rust`, mantendo `oxidezap/whatsapp-rust` como fonte única do protocolo.
- Verificação/instalação do `cmake` caso ausente no ambiente de build antes da compilação das dependências nativas.
