# Changelog — Cloud Zap

Todas as mudanças relevantes do **Cloud Zap** são documentadas neste arquivo.

O formato segue [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e o projeto adota [Versionamento Semântico](https://semver.org/lang/pt-BR/).

---

## [0.3.2] — 2026-12-10

### Adicionado
- **Editor de IA (estilo AyuGram):** modal flutuante acessível pelo menu `+` do compositor (`✨ Editor de IA`) ou atalho `Ctrl+Shift+E`:
  - **3 abas:** `Traduzir` (funciona sem chave via Google Tradutor ou com sua API), `Estilo` e `Corrigir` (ortografia, acentuação e pontuação).
  - **8 estilos prontos em carrossel:** 🤝 Formal, 🎯 Curto, 🥩 Tribal, 💼 Corporativo, 🕯️ Bíblico, 🪓 Viking, 🗿 Zen e 🎙️ Voz.
  - **➕ Criar estilo personalizado:** salve quantos estilos próprios quiser com nome + instrução.
  - **Chave `emojificar`** e prévia **Original → Resultado** antes de aplicar no compositor.

---

## [0.3.1] — 2026-12-04

### Adicionado
- **Atualização automática nativa no Windows (1 clique):** verificação automática ao abrir + botão manual `Verificar atualizações` nas Configurações com download e instalação silenciosa (`/SILENT /CLOSEAPPLICATIONS /RESTARTAPPLICATIONS`).

---

## [0.3.0] — 2026-12-04

### Adicionado
- **Sistema Híbrido de Tradução de Mensagens:**
  - **Google Tradutor (sem chave)** como padrão — funciona imediatamente sem configuração.
  - Suporte a **DeepL API**, **LibreTranslate** (nuvem ou servidor local) e **OpenAI / Ollama / Gemini (API compatível)**.
  - **Traduzir mensagem:** clique direito → **`🌐 Traduzir / Ocultar`** com cartão discreto abaixo do balão (`🌐 EN → PT`).
  - **Auto-traduzir por conversa:** menu `⋯` no cabeçalho → **`🌐 Auto-traduzir conversa`**.
  - **Traduzir antes de enviar:** menu `+` do compositor → **`🌐 Traduzir rascunho`**.
  - Detector de idioma offline expandido para 10 idiomas (`pt`, `en`, `es`, `fr`, `de`, `it`, `ru`, `zh`, `ja`, `ar`).
- **Não Perturbe por horário (DND) + Contatos VIP (estilo Slack):** silencia notificações fora do expediente, mantendo alertas para contatos marcados como `⭐ VIP`.
- **Notificar `@menções` em grupos silenciados (estilo Discord):** opção em Configurações para não perder menções diretas mesmo em grupos silenciados.
- **Caixa "Responder Depois" / Later (estilo Slack):** clique direito na mensagem → `📌 Responder depois (Later)` com lista centralizada em `⏰ Agendar & Notas` para abrir ou concluir.
- **Templates / Respostas Rápidas com variáveis:** expansão automática de `{nome}`, `{data}` e `{hora}` ao inserir respostas rápidas no compositor.
- **Limpeza de cache de mídia antiga (estilo Signal):** remoção de arquivos temporários antigos em Configurações (`30 / 60 / 90 dias` ou manual).
- **Página oficial de Changelog:** `CHANGELOG.md` no repositório e `changelog.html` no GitHub Pages.

### Corrigido
- Versão do binário e do instalador Windows atualizada corretamente (`Cloud Zap 0.3.0`), garantindo que o verificador de atualização automática compare a versão real com as GitHub Releases.
- Padronização de textos em mensagens de erro, diálogos, bandeja do sistema, notificações e catálogos de tradução (`assets/i18n/*.po` e `cloud-zap.pot`).

---

## [0.2.0] — 2026-12-03

### Adicionado
- **Atalhos de formatação no compositor:** `Ctrl+B` (`*negrito*`), `Ctrl+I` (`_itálico_`), `Ctrl+Shift+X` (`~tachado~`) e `Ctrl+Shift+M` (`` `código` ``).
- **Busca por participante em grupos:** filtro `Membro: Todos / Você / <Nome>` direto na barra de busca da conversa.
- **Encaminhar limpo:** opção no modal de encaminhamento para enviar sem rótulo de *"Encaminhada"* e sem legenda original.
- **Agendamento recorrente + Estatísticas locais:** recorrência diária, semanal ou mensal em `⏰ Agendar & Notas` e painel de estatísticas da conversa/grupo (total, enviadas/recebidas, mídias e ranking de quem mais fala).
- **Citar trecho específico:** ação *"Citar trecho"* no menu da mensagem.
- **Limite de Auto-Download por MB:** configurável em Configurações (`Sem limite`, `5 MB`, `10 MB`, `25 MB`, `50 MB`).
- **Atalho personalizável de bloqueio do app:** configurável em Configurações (`Ctrl+Shift+L`, `Ctrl+Alt+L`, `Ctrl+Shift+B`, `F9`, `F12`, `Ctrl+Shift+Space`) + botão `🔒 Bloquear agora`.

### Corrigido
- **Visualizador de PDF nativo:** `pdfium.dll` embutido diretamente no instalador e no ZIP portátil, instalação atômica (`Mutex` + `rename`) e reutilização da instância PDFium (`OnceLock`) para abrir múltiplos PDFs sem erro.
- **Ícone colorido na bandeja do Windows** (logo original Aurora Glass do Cloud Zap).
- Removidos workflows e arquivos legados que causavam erro de deploy `windows-signing` no GitHub.

---

## [0.1.0] — 2026-12-02

### Adicionado
- **Lançamento público open-source (Licença MIT)** do **Cloud Zap** — cliente desktop 100% nativo para Windows em Rust + `egui`/`eframe` + `oxidezap/whatsapp-rust` (sem Electron, sem WebView2, sem Chromium).
- **StikSound + MyInstants Studio:** geração nativa de MP4 (`H.264 + AAC-LC`, `512×512`) via Windows Media Foundation (`IMFSinkWriter`) e envio de Video Note redondo (`ptv_message`) com prévia de áudio e corte de 5s/10s.
- **Telegram Pack:** mensagens agendadas, lembretes de mensagens, pastas personalizadas de conversas, notas privadas por contato, barra global de áudio, reação por duplo clique, calendário *"Pular para data"*, *"Espiar conversa"* sem recibo de leitura e atalho `📌 Salvas`.
- **Site Aurora Glass** no GitHub Pages (`https://hebergutenberg.github.io/cloud-zap/`).
