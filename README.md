# Media Catcher Studio (Windows & Linux)

Suíte desktop nativa e multiplataforma (**Windows** e **Linux**) para download de mídia, conversão de vídeo/áudio em lote, criação de Shorts/Reels, gravação de tela, captura de áudio e webcam — construída em **Rust + egui (`eframe`)** com zero dependência de Electron/Chromium e execução 100% local.

![Media Catcher Studio UI](checks/round-0/screenshot.png)

## Stack

- **Linguagem:** Rust (Edition 2021)
- **Interface Gráfica:** `eframe` / `egui` 0.31 + sistema próprio de ícones vetoriais (`src/icons.rs`), 5 temas de destaque (`Pink`, `Blue`, `Purple`, `Teal`, `Orange`) e modos Escuro / Claro (`src/theme.rs`)
- **Rede & Área de Transferência:** `ureq` (HTTP/HTTPS streaming), `arboard` (monitoramento opcional de URLs copiadas), `rfd` (diálogos nativos de sistema) + protocolos uTP/LEDBAT e RFC 6455 WebSocket framing (`src/backend.rs`)
- **Motores Externos Compatíveis:** `ffmpeg` (conversão, recorte, normalização `-14 LUFS`, gravação de tela/áudio/câmera), `yt-dlp` (extração multi-plataforma de vídeo/áudio) e `whisper-cli` (transcrição local de legendas `.srt`/`.vtt`/`.txt`)

## Módulos Principais (6 Áreas)

1. **Downloader (`Ctrl+1`):** Fila concorrente configurável (`1..=16` downloads simultâneos), pós-conversão automática para qualquer perfil de saída, downloads em lote, agendador recorrente (`once`, `daily`, `weekly`), histórico de até 1.000 links e monitor de clipboard.
2. **My Library (`Ctrl+2`):** Biblioteca local indexada com busca instantânea e filtros por tipo (`Video`, `Audio`, `Image`).
3. **Video Converter (`Ctrl+3`):**
   - **23 Perfis Integrados:** Vídeo (`MP4 H.264 1080p/720p`, `H.265/HEVC 1080p/4K`, `WebM VP9`, `AV1`, `MKV`, `MOV`, `AVI`), Áudio (`MP3 320/192/128k`, `AAC 256k`, `Opus 128k`, `FLAC`, `WAV`), Mobile (`iPhone`, `iPad`, `Android`), Disco (`DVD NTSC/PAL`, `Blu-ray 1080p`) e Animados (`GIF 480p`, `WebP`).
   - **11 Ferramentas Dedicadas:** *Convert*, *Extract MP3* (`loudnorm -14 LUFS`), *Short / Reel* (`9:16`, `1:1`, `4:5`), *Join*, *Split* (`-c copy`), *Resize*, *Chroma Key*, *Audio Track* (Replace/Mix), *Meme* (`ASS 1920×1080 Impact 72pt`), *Transcribe* e *Text to Speech*.
4. **Screen Recorder (`Ctrl+4`):** Captura em tela cheia, janela ou área customizada (`15/24/30/60 fps`, CRF `20/23/28` e parada automática agendada).
5. **Audio Capture (`Ctrl+5`):** Gravação direta em `MP3`, `AAC`, `WAV` ou `FLAC` (`96..=320 kbps`).
6. **Device Capture (`Ctrl+6`):** Captura de câmera/dispositivos de vídeo com seleção de resolução e microfone.

## Setup e Execução

### Pré-requisitos
- **Rust** (`rustup` / `cargo` 1.78+)
- **FFmpeg** e **yt-dlp** disponíveis no `PATH` (ou pasta sidecar):
  - **Windows:** `winget install Gyan.FFmpeg yt-dlp.yt-dlp`
  - **Linux (Ubuntu/Debian):** `sudo apt install ffmpeg yt-dlp`

### Rodando Localmente
```bash
cd app
cargo run --release
```

### Captura Automatizada de UI
```bash
cd app
cargo run -- --screenshot ../checks/round-0/screenshot.png
```

## Estrutura de Pastas

```text
.
├── app/
│   ├── Cargo.toml          # Manifesto e dependências Rust
│   ├── MECHANICS.md        # Documentação técnica das 92 constantes, protocolos e layouts
│   ├── mechanics.json      # Planilha estruturada de especificações do motor
│   └── src/
│       ├── main.rs         # Entrypoint nativo, flags CLI e janela 1160x700
│       ├── app.rs          # Estado central, navegação, fila, agendador e modais
│       ├── backend.rs      # Workers de download, FFmpeg, captura, Whisper e protocolos
│       ├── icons.rs        # Biblioteca própria de ícones vetoriais em egui Painter
│       ├── models.rs       # 23 perfis de conversão, configurações e tipos de domínio
│       ├── theme.rs        # Tokens de cores Dark/Light e 5 paletas de destaque
│       └── views.rs        # Views dos 6 módulos principais, 11 ferramentas e 8 abas Settings
└── checks/round-0/         # Screenshot validada da interface
```
