<p align="center">
  <img src="docs/logo.svg" alt="Cloud Zap Logo" width="110" />
</p>

<h1 align="center">Cloud Zap</h1>

<p align="center">
  <strong>Cliente desktop 100% nativo para WhatsApp</strong> escrito em <strong>Rust + egui</strong><br/>
  Sem Electron · Sem WebView2 · Sem telemetria · <strong>Open Source (MIT)</strong>
</p>

<p align="center">
  <a href="https://hebergutenberg.github.io/cloud-zap/">🌐 Site Oficial</a> •
  <a href="https://github.com/hebergutenberg/cloud-zap/releases/latest/download/CloudZap-Setup.exe">⬇ Baixar Instalador (.exe)</a> •
  <a href="https://github.com/hebergutenberg/cloud-zap/releases/latest/download/CloudZap-Portable-win64.zip">📦 Baixar Portátil (.zip)</a> •
  <a href="LICENSE">⚖️ Licença MIT</a>
</p>

> **Feito por Heber Freitas - PriceDEV** *(baseado no projeto open-source ZapFast sob licença MIT)*.

---

## 🔓 Código Aberto — Crie sua própria versão!

Este projeto é **100% open-source sob a [Licença MIT](LICENSE)**.  
**Qualquer pessoa pode fazer fork, estudar, modificar, redistribuir e criar a sua própria versão** em cima do Cloud Zap livremente (uso pessoal ou comercial), bastando manter o aviso de licença MIT.

---

## ✨ Principais Recursos

### Desempenho & Arquitetura Nativa
- **Zero navegador:** binário único em Rust usando `egui` / `eframe` e `whatsapp-rust`, conectando-se diretamente aos servidores do WhatsApp como dispositivo vinculado (QR Code ou código de pareamento).
- **Banco local criptografado:** todo o histórico local fica protegido em **SQLCipher** na sua máquina.
- **Multi-conta:** alterne entre múltiplos números de WhatsApp na mesma janela.
- **Tradução offline** e **visualizador nativo de PDF** integrados.

### Produtividade & Experiência Desktop
- **Pastas de Conversas na barra lateral:** abas personalizáveis (*Pessoais*, *Grupos*, *Foco* e pastas criadas por você em *Configurações → Produtividade & Pastas*).
- **Agendamento de Mensagens & Lembretes (`⏰ Agendar & Notas`):** agende envios futuros (`+15 min`, `+1 hora`, `Hoje 18:00`, `Amanhã 09:00` ou minutos livres) e crie lembretes com o botão direito em qualquer mensagem.
- **Notas Privadas por Contato:** anotações locais (endereço, pedidos, observações) nunca enviadas ao contato.
- **Player de Áudio Global fixo no topo:** ouça áudios longos com controle de velocidade (`1x`, `1.5x`, `2x`, `3x`) enquanto navega por outras conversas.
- **Calendário no Chat (Pular para Data):** clique em qualquer pílula de data dentro da conversa para listar os dias e pular direto para a data escolhida.
- **Espiar Conversa (`👁 Espiar conversa`):** clique com o botão direito em um chat na lista para ler as últimas mensagens sem abrir a conversa e sem enviar confirmação de leitura.
- **Mensagens Salvas (`📌 Salvas`):** atalho rápido para sua conversa consigo mesmo.
- **Enviar sem compressão (qualidade original):** checkbox direto na janela de prévia ao anexar fotos ou vídeos.
- **Duplo clique configurável:** escolha em *Configurações → Produtividade & Pastas* se dois cliques na mensagem respondem ou enviam uma reação rápida (`❤️`, `👍`, `😂`, `🔥`, `🙏`).

### Mídia, Status, Canais e Ferramentas Pro
- **StikSound + MyInstants (padrão oficial da Meta):** cria e envia em **uma única mensagem** um vídeo curto **MP4 (`H.264 + AAC-LC`, `512×512` 1:1)** ou **Nota de Vídeo circular (`PTV`)** combinando figurinha + som recortado (`5s` / `10s`), com prévia de áudio nativa via Windows Media Foundation (sem precisar de `ffmpeg`).
- **Importador de Figurinhas:** importe pacotes de figurinhas de arquivos `.wastickers`, links do **Signal** (`signal.art`) e links do **Telegram** (`t.me/addstickers/...`).
  > **Importante:** para importar pacotes do **Telegram**, é **obrigatório configurar o seu próprio token gratuito de Bot do Telegram** (`@BotFather`) no `settings.json` ou na variável `CLOUDZAP_TELEGRAM_BOT_TOKEN` ao compilar — veja o passo a passo abaixo em [Como Configurar o Token do Telegram](#-como-configurar-o-token-do-telegram-importação-de-figurinhas).
- **Status estilo WhatsApp Web:** visualização HD no painel direito, autoplay com avanço automático e download em segundo plano.
- **Aba Canais (`@newsletter`)** e **Central de Mídia (Mídias, Documentos e Links)** com busca em tempo real.
- **Zap Direto** (abra conversa por número sem salvar na agenda), **Gerador de Cobrança PIX (EMV BR Code)** e **Editor Visual de Temas**.

### Privacidade & Segurança
- **Bloqueio e Desbloqueio do Programa por Senha:** exige senha ao abrir o app, bloqueia em 1 clique pelo cadeado **`🔒`** na barra lateral (ou bandeja do Windows) e suporta bloqueio automático por inatividade. A senha nunca é salva em texto claro (usa hash `PBKDF2-HMAC-SHA256` com salt).
- **Modo Fantasma & Anti-Apagar:** controles independentes em *Configurações → Privacidade* para ocultar confirmação de leitura, ocultar *"digitando..."*, manter localmente mensagens apagadas pelo remetente e ativar **Modo Streamer / Blur (`Ctrl+Shift+P`)**.

---

## 🤖 Como Configurar o Token do Telegram (Importação de Figurinhas)

Para importar pacotes públicos do Telegram (`https://t.me/addstickers/NomeDoPacote`), o Cloud Zap usa a API oficial de leitura de stickers do Telegram (`getStickerSet` / `getFile`). Por segurança, **nenhum token vem embutido no código-fonte público**.

### Passo 1: Criar um token gratuito no Telegram (30 segundos)
1. Abra o Telegram e procure por **`@BotFather`**.
2. Envie o comando `/newbot`.
3. Escolha um nome e um `@username` terminado em `bot`.
4. O `@BotFather` vai responder com um token no formato:
   ```text
   1234567890:AAHxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
   ```

### Passo 2: Configurar no Cloud Zap (escolha 1 das 2 opções)

#### Opção A — Direto no programa (para uso pessoal)
Abra o arquivo `settings.json` da sua conta (em `%LOCALAPPDATA%\cloudzap\cloud-zap\data\accounts\1\settings.json`) e preencha:
```json
"telegram_bot_token": "SEU_TOKEN_AQUI"
```
Depois reinicie o Cloud Zap e cole qualquer link `https://t.me/addstickers/...` no seletor de figurinhas (`+`).

#### Opção B — Embutido na sua própria compilação (para distribuir seu fork)
Defina a variável de ambiente **`CLOUDZAP_TELEGRAM_BOT_TOKEN`** antes de compilar:
```powershell
$env:CLOUDZAP_TELEGRAM_BOT_TOKEN = "SEU_TOKEN_AQUI"
cargo build --release --bin cloud-zap
```
> **Atenção:** nunca faça commit do seu token no código-fonte ou no Git.

---

## 🛠️ Como Compilar do Zero (Windows)

### Pré-requisitos
1. **Rust (stable):** instale via [rustup.rs](https://rustup.rs/) (`rust-version >= 1.98`).
2. **Visual Studio Build Tools (C++):** componente *Desktop development with C++* + Windows 10/11 SDK.
3. **Git:** [git-scm.com](https://git-scm.com/).
4. **Strawberry Perl** (necessário para compilar o OpenSSL vendored do SQLCipher): [strawberryperl.com](https://strawberryperl.com/).
5. *(Opcional, para gerar o instalador `.exe`)* **Inno Setup 6:** [jrsoftware.org/isinfo.php](https://jrsoftware.org/isinfo.php).

### Passo a passo no PowerShell
```powershell
# 1. Clone o repositório
git clone https://github.com/hebergutenberg/cloud-zap.git
cd cloud-zap

# 2. (Opcional) Embutir seu token de bot do Telegram na build
# $env:CLOUDZAP_TELEGRAM_BOT_TOKEN = "1234567890:AAH..."

# 3. Compilar o executável release
cargo build --release --bin cloud-zap
```
O executável será gerado em `target\release\cloud-zap.exe`.

### Gerar o Instalador Windows e o Pacote Portátil
```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\package-windows.ps1
```
Os artefatos finais serão criados em `dist\`:
- `dist\CloudZap-Setup.exe` — Instalador completo (com atalhos na Área de Trabalho/Menu Iniciar e desinstalador limpo).
- `dist\CloudZap-Portable-win64.zip` — Versão portátil pronta para rodar de qualquer pasta.

### Rodar os testes
```powershell
cargo test --lib stiksound
cargo test --lib telegram_pack
cargo test --lib sticker_import
cargo test --lib app_lock
```

---

## 🔒 Privacidade e Segurança

- **Sem telemetria:** nenhum dado é enviado para servidores de terceiros; a comunicação de mensagens ocorre diretamente entre o seu computador e os servidores do WhatsApp (e, somente quando acionado por você, consultas ao MyInstants, Signal ou API do Telegram para figurinhas).
- **Verificações de atualizações** vêm desativadas por padrão.
- **Aviso legal:** o Cloud Zap é um cliente independente de código aberto e não é afiliado, patrocinado ou endossado pela Meta Platforms, Inc. ou WhatsApp LLC.

---

## 📄 Licença

Distribuído sob a **Licença MIT**. Veja o arquivo [LICENSE](LICENSE) para mais detalhes.
