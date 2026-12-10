# Media Catcher Studio — v1.0.0 (Windows & Linux)

<p>
  <a href="https://github.com/Fernandoenq/media-catcher-studio/releases/tag/v1.0.0"><img src="https://img.shields.io/badge/%E2%AC%87_Download_Release-v1.0.0_(Win_%26_Linux)-FB923C?style=for-the-badge" alt="Release v1.0.0" /></a>
  <img src="https://img.shields.io/badge/Rust_%2B_egui-~7.8_MB_Native-DEA584?style=for-the-badge&logo=rust&logoColor=white" alt="Rust + egui" />
  <img src="https://img.shields.io/badge/Zero_Electron-Zero_Paywalls-10B981?style=for-the-badge" alt="Zero Bloat" />
</p>

Suíte desktop nativa, portátil e multiplataforma (**Windows** e **Linux**) para download de vídeos/playlists, conversão de mídia em 23 perfis, criação de Shorts/Reels, transcrição Whisper, narração TTS e gravação de tela, áudio e webcam — construída em **Rust + egui (`eframe`)** (~7,8 MB em `--release`, zero Electron/Chromium e zero paywalls).

![Media Catcher Studio UI](checks/round-0/screenshot.png)

## Stack

- **Linguagem:** Rust (Edition 2021 — binário `--release` LTO/stripped de ~7,8 MB)
- **Interface Gráfica:** `eframe` / `egui` 0.31, biblioteca própria de ícones vetoriais (`src/icons.rs`) + ícone nativo `64×64` anti-aliased, 5 temas de destaque (`Pink`, `Blue`, `Purple`, `Teal`, `Orange`), modos Escuro / Claro e alternador instantâneo **Inglês (`EN`) / Português (`PT-BR`)** (`src/i18n.rs`)
- **Rede, Protocolos & Clipboard:** `ureq` (streaming HTTP/HTTPS + auto-instaladores 1-Clique), `arboard` (monitor de área de transferência), `rfd` (diálogos nativos), controle de congestionamento uTP/LEDBAT e RFC 6455 WebSocket framing + SWAR UTF-8 validator (`src/backend.rs`)
- **Motores Gerenciados & Sidecar (`./bin/`, `<app_data>/bin/` ou `PATH`):**
  - **1-Click `yt-dlp` Auto-Installer:** Baixa o binário oficial standalone do GitHub Releases com um clique direto pela interface
  - **1-Click Whisper GGML Model Downloader:** Baixa modelos oficiais (`ggml-base.bin`, `ggml-small.bin`, etc.) do HuggingFace (`ggerganov/whisper.cpp`)
  - **FFmpeg & Aria2c:** Conversão multi-perfil, gravação de hardware real (`gdigrab`/`dshow` no Windows; `x11grab`/`v4l2`/`pulse`/`alsa` no Linux) e downloads Magnet/BitTorrent
- **CI/CD Multiplataforma:** GitHub Actions (`.github/workflows/release.yml`) testando e publicando binários nativos **Windows x86_64** e **Linux x86_64** a cada tag `v*`

## Módulos Principais (`v1.0.0`)

1. **Downloader (`Ctrl+1`):**
   - Seletor de qualidade máxima (`Best / 4K`, `1080p`, `720p`, `480p`, `Audio Only MP3 320k`), modo **Playlist** (`Allow Playlist`), fila concorrente (`1..=16` simultâneos) e proteção anti-HTML (nunca salva páginas `.html` de plataformas de vídeo quando `yt-dlp` ainda não foi instalado).
   - **Auto-Retry Inteligente:** Retentativas automáticas com contagem regressiva em caso de bloqueio HTTP 403/429 ou timeout, além de downloads em lote, agendador (`once`, `daily`, `weekly`), histórico de 1.000 links e monitor de clipboard.
   - **Magnet / BitTorrent:** Integração direta com `aria2c` (em `bin/` ou `PATH`) + telemetria de transporte uTP/LEDBAT.
2. **My Library (`Ctrl+2`):** Biblioteca local indexada com busca em tempo real e filtros (`Video`, `Audio`, `Image`).
3. **Video Converter (`Ctrl+3`):**
   - **23 Perfis Integrados:** Vídeo (`MP4 H.264 1080p/720p`, `H.265/HEVC 1080p/4K`, `WebM VP9`, `AV1`, `MKV`, `MOV`, `AVI`), Áudio (`MP3 320/192/128k`, `AAC 256k`, `Opus 128k`, `FLAC`, `WAV`), Mobile (`iPhone`, `iPad`, `Android`), Disco (`DVD NTSC/PAL`, `Blu-ray 1080p`) e Animados (`GIF 480p`, `WebP`).
   - **11 Ferramentas Dedicadas:**
     - *Convert*, *Extract MP3* (`loudnorm -14 LUFS`), *Short / Reel* (`9:16`, `1:1`, `4:5`), *Join*, *Split* (`-c copy`), *Resize*, *Chroma Key*, *Audio Track* (Replace/Mix) e *Meme* (`ASS 1920×1080 Impact 72pt`).
     - *Transcribe:* Transcrição local real via `whisper-cli` (`.srt` / `.vtt` / `.txt`) com extração automática de áudio WAV 16 kHz mono e download de modelos GGML em 1 clique.
     - *Text to Speech:* Síntese de voz humana real via `System.Speech` SAPI nativo no Windows (`PT-BR`, `EN-US`, `EN-GB`, `ES-ES`, sem dependências externas) e `piper` / `espeak-ng` no Linux.
4. **Screen Recorder (`Ctrl+4`):** Captura real de desktop/área customizada via `gdigrab` (Windows) e `x11grab` (Linux) a `15/24/30/60 fps`, CRF `20/23/28`, mixagem de áudio (sistema + microfone) e auto-stop programável.
5. **Audio Capture (`Ctrl+5`):** Enumeração e captura real de dispositivos de áudio (`dshow` no Windows, `pulse`/`alsa` no Linux) em `MP3`, `AAC`, `WAV` ou `FLAC`.
6. **Device Capture (`Ctrl+6`):** Captura real de webcams (`dshow` no Windows, `/dev/video*` `v4l2` no Linux) com áudio sincronizado.

## Download & Execução

### Binários Prontos (Windows x64 & Linux x64)
Baixe na aba [**Releases**](https://github.com/Fernandoenq/media-catcher-studio/releases):
- **Windows x64:** `media-catcher-studio-windows-x64.exe`
- **Linux x64:** `media-catcher-studio-linux-x64.tar.gz`

> Ao abrir o app, clique em **`Install yt-dlp Engine (1-Click)`** na barra inferior para instalar automaticamente o motor oficial de extração. Para conversão e gravação, tenha o `ffmpeg` no `PATH` (`winget install Gyan.FFmpeg` / `sudo apt install ffmpeg`) ou na pasta `bin/` ao lado do executável.

### Compilando do Código-Fonte

```bash
cd app
cargo test
cargo build --release
cargo run --release
```

## Estrutura de Pastas

```text
.
├── .github/workflows/
│   └── release.yml         # Pipeline CI/CD multiplataforma (Windows x64 + Linux x64)
├── app/
│   ├── Cargo.toml          # Manifesto Rust v1.0.0 + perfil release LTO/strip
│   ├── MECHANICS.md        # Documentação técnica das 92 constantes, protocolos e layouts
│   ├── mechanics.json      # Planilha estruturada de especificações do motor
│   └── src/
│       ├── main.rs         # Entrypoint GUI nativo (windows_subsystem), ícone 64x64 e flags CLI
│       ├── app.rs          # Estado central, navegação, Auto-Retry, agendador e modais
│       ├── backend.rs      # Instaladores 1-Click, yt-dlp, FFmpeg, captura real, TTS e Whisper
│       ├── i18n.rs         # Internacionalização completa EN / PT-BR
│       ├── icons.rs        # Biblioteca vetorial própria + gerador de ícone 64x64
│       ├── models.rs       # 23 perfis ASCII-safe, configurações e tipos de domínio
│       ├── tests.rs        # 12 suítes de testes unitários automatizados
│       ├── theme.rs        # Tokens de cores Dark/Light e 5 paletas de destaque
│       └── views.rs        # Views dos 6 módulos principais, 11 ferramentas e 8 abas Settings
└── checks/round-0/         # Screenshot validada da interface v1.0.0
```
