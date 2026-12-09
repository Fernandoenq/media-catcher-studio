# Mechanics & Architecture Sheet

This document records the constants, layout dimensions, color tokens, formulas, and behavior rules extracted by decompiling the target's native binaries (`aTube Catcher.exe`, `resources/app.asar.unpacked/node_modules/utp-native/prebuilds/win32-x64/node.napi.node`, `bufferutil.node`, `utf-8-validate/node.napi.node`, `resources/whisper/win-x64/whisper-cli.exe`, and `resources/elevate.exe`) and inspecting its packaged application archive (`resources/app.asar`, `resources/Utils/yt_bridge.pyc`, and `resources/licenseConfig.default.json`).

---

## 1. Decompiled Native Functions & Binary Mechanics

### 1.1 Main Native Host (`aTube Catcher.exe`, `x86_64` PE)
- **Entry Point (`0x144d48f50`)**: 64-bit Windows PE Electron host runtime.
- **ASAR Fuse & Search-Path Bootstrap (`sub_1403d9160` at `0x1403d9160`)**:
  - References `.rdata` strings `"app.asar"` (`0x14a10325d` from `0x1403d92bc`) and `"default_app.asar"` (`0x14a103266` from `0x1403d9345`, `0x1403d9362`).
  - Calls `electron::fuses::IsOnlyLoadAppFromAsarEnabled` (`0x140456350`) at `0x1403d94a1` and `0x1403d9536`, binding `"appSearchPaths"` (`0x1403d94d4`) and `"appSearchPathsOnlyLoadASAR"` (`0x1403d9559`).
  - Calls `electron::fuses::IsNodeCliInspectEnabled` (`0x140456330`) at `0x1403d9844`.
  - Reads fuse wire v1 at file offset `0xa109070`: `RunAsNode = true`, `OnlyLoadAppFromAsar = true`, `EnableEmbeddedAsarIntegrityValidation = true`, `GrantFileProtocolExtraPrivileges = true`, `EnableCookieEncryption = false`, `EnableNodeOptionsEnvironmentVariable = false`, `EnableNodeCliInspectArguments = false`.
- **BrowserWindow Creation Gate (`sub_140246550` at `0x140246550`)**:
  - Calls `sub_14030fda0` (`electron::Browser::Get()`) and checks readiness flag `byte [rax + 0xd1] != 0`; if `0`, throws `"Cannot create BrowserWindow before app is ready"` (`0x14a0e7d94`, length `0x2f` = `47` bytes) via `sub_1403d34f0`.
  - Allocates `0x130` (`304`) bytes via `0x144d4742c` and constructs native `BrowserWindow` via `sub_140244cc0`.
  - Background color setter/getter bound in `sub_140232c40` (`0x140232c40`, referencing `"setBackgroundColor"` at `0x14a0e77f9` and `"getBackgroundColor"` at `0x14a0e780c`).

### 1.2 Native uTP BitTorrent Transport Engine (`utp-native/.../node.napi.node`, Ghidra Decompiled)
- **N-API Struct Layout & Exports (`FUN_180007600` at `0x180007600`)**:
  - `sizeof_utp_napi_t` = `0x2b0` (`688` bytes).
  - `sizeof_utp_napi_send_request_t` = `0x88` (`136` bytes).
  - `sizeof_utp_napi_connection_t` = `0x1078` (`4216` bytes).
  - `offsetof_utp_napi_t_accept_connections` = `0x1b0` (`432` bytes).
- **Connection Handshake & Defaults (`FUN_180011a50` at `0x180011a50`, `UTP_Connect`)**:
  - Transitions `conn->state` (`+0x68`) from `CS_UNINITIALIZED (0)` to `CS_SYN_SENT (2)` (or `CS_DESTROY (7)` on assertion failure).
  - Default packet size: `0x59b` (`1435` bytes).
  - Delay history window: `3` samples; delay-base history window: `0xd` (`13` minutes).
  - Initial retransmission timeout (`rto_timeout`, `+0x128`): `3000` ms (`retransmit_deadline = now_ms + 3000`).
  - Outgoing SYN packet header size: `0x14` (`20` bytes), allocated struct `0x33` (`51` bytes), type/version byte `0x41` (`ST_SYN = 4`, `version = 1`).
- **LEDBAT Congestion Control (`FUN_18000c9f0` at `0x18000c9f0` & `.rdata` `0x180081290..0x1800812e0`)**:
  - Default target queueing delay (`CCONTROL_TARGET`, `+0x50`): `100000` µs (`100` ms) when unset (`< 1`).
  - Clock-drift penalty rule: if `clock_drift` (`+0x268`) `< -200000` µs (`-200` ms), `delay_penalty = (-200000 - clock_drift) / 7`, added to `our_delay`.
  - Linear LEDBAT window gain formula:
    - `off_target_ratio = (target_delay - our_delay) / target_delay`
    - `window_factor = min(bytes_acked, max_window) / max(max_window, bytes_acked)`
    - `scaled_gain = off_target_ratio * window_factor * MAX_CWND_INCREASE_BYTES_PER_RTT` where `MAX_CWND_INCREASE_BYTES_PER_RTT = 3000.0` bytes (`DAT_1800812d0` at `0x1800812d0`).
  - Maxed-out window staleness gate: if `scaled_gain > 0.0` and `now_ms - last_maxed_out_window > 1000` ms, `scaled_gain = 0.0`.
  - Minimum congestion window (`MIN_WINDOW_SIZE`): `10` bytes (`DAT_1800812b0` = `10.0`).
  - Slow-start exponential growth gate (`+0x290`): exits slow start when `our_delay > target_delay * 0.9` (`_DAT_180081290` = `0.9` at `0x180081290`) or when `slow_start_cwnd > ssthresh` (`+0x298`).
  - Delivery rate formula: `rate_bps = (max_window * 1000) / max(rtt_ms, 50)` (`0x32` = `50` ms fallback floor).
- **Path MTU Discovery (`FUN_18000e0f0` at `0x18000e0f0` & `FUN_18000e200` at `0x18000e200`)**:
  - `mtu_floor` (`+0x23c`) initialized to `0x240` (`576` bytes); `mtu_ceiling` (`+0x238`) initialized from link UDP MTU callback.
  - Binary search midpoint (`FUN_18000e200`): `mtu_probe = (mtu_floor + mtu_ceiling) >> 1`.
  - Convergence threshold: when `mtu_ceiling - mtu_floor < 0x11` (`<= 16` bytes), search completes (`MTU [DONE]`), locking `mtu_last = mtu_floor` and scheduling next probe at `now_ms + 1800000` (`30` minutes).
- **Timeout, Retransmission & Keepalive (`FUN_18000d250` at `0x18000d250` / `0x18000d31d`)**:
  - Default user window fallback (`+0x60`): `0x59b` (`1435` bytes).
  - Non-MTU-probe timeout doubles RTO: `rto_timeout = rto_timeout * 2`.
  - Connection failure thresholds: `retransmit_count > 3` (`4` timeouts) in established state, or `retransmit_count > 1` (`2` timeouts) in `CS_SYN_SENT (2)`.
  - Congestion window multiplicative decay on timeout: if `cur_window_packets == 0` and `max_window > packet_size - 20`, `max_window = max((max_window * 2) / 3, packet_size - 20)`; otherwise resets `max_window = packet_size - 20` and re-enables slow start.
  - Keepalive interval: sends keepalive ACK when `now_ms - last_sent_packet > 28999` (`>= 29000` ms = `29` s).
- **Outgoing Packet Ring & State Callback (`FUN_180010e60` at `0x180010e60` & `FUN_180008790` at `0x180008790`)**:
  - `OUTGOING_BUFFER_MAX_SIZE` = `0x400` (`1024` packets; asserts `cur_window_packets <= 0x3ff`).
  - Packet payload ceiling per datagram: `mtu - 20` (`0x14`-byte uTP header).
  - Ring capacity doubles (`cap = cap * 2`) whenever `cur_window_packets > mask`.
  - `on_utp_statechange` (`FUN_180008790`) dispatches states `1` (`UTP_STATE_CONNECT`), `2` (`UTP_STATE_WRITABLE`), `3` (`UTP_STATE_EOF`), and `4` (`UTP_STATE_DESTROYING`).

### 1.3 Native WebSocket Frame Masking & UTF-8 Validation (`bufferutil.node` & `utf-8-validate/node.napi.node`, Ghidra Decompiled)
- **WebSocket Frame Mask (`FUN_180001050` at `0x180001050`) & Unmask (`FUN_1800013d0` at `0x1800013d0`), Module Init (`FUN_1800015f0` at `0x1800015f0`)**:
  - Byte-by-byte pre-pass until buffer pointer is 8-byte aligned (`(ptr & 7) == 0`), XORing `mask[i & 3]`.
  - Expands phase-shifted 4-byte RFC 6455 mask into an 8-byte `uint64` key word (`lVar = 8` loop).
  - Unrolls 64-byte (`8 × 8` bytes = `16 × uint32`) blocks (`qwords >= 8`, non-overlapping in `mask`) before 8-byte `uint64` word cleanup and `remaining & 7` trailing byte XOR.
- **SWAR UTF-8 Validator (`FUN_180001040` at `0x180001040`, Init `FUN_180001260` at `0x180001260`)**:
  - Tests 8 bytes at once with bitmask `0x8080808080808080`; when zero, advances `+8` bytes immediately.
  - Validates 2-byte (`(b0 & 0xe0) == 0xc0`, rejecting overlong `(b0 & 0xfe) == 0xc0`), 3-byte (`(b0 & 0xf0) == 0xe0`, rejecting overlong `b0 == 0xe0 && (b1 & 0xe0) == 0x80` and UTF-16 surrogates `b0 == 0xed && (b1 & 0xe0) == 0xa0`), and 4-byte (`(b0 & 0xf8) == 0xf0`, rejecting overlong `b0 == 0xf0 && (b1 & 0xf0) == 0x80` and codepoints above `U+10FFFF` via `b0 < 0xf4 || (b0 == 0xf4 && b1 <= 0x8f)`), with `(cont & 0xc0) == 0x80` on all continuation bytes.

### 1.4 Native Whisper Transcription CLI (`resources/whisper/win-x64/whisper-cli.exe`, Ghidra Decompiled)
- **Default Decoder Parameters (`whisper_full_default_params_by_ref` at `0x140046210`, `.rdata` floats at `0x140220248`)**:
  - `sizeof(whisper_full_params)` = `0x108` (`264` bytes, zero-initialized via `0x21` qword loop).
  - `n_threads` = `min(4, std::thread::hardware_concurrency())` (`0x140046231`).
  - Greedy sampling (`strategy == 0`): `best_of = 5`, `beam_size = -1`; Beam search (`strategy == 1`): `beam_size = 5`, `best_of = -1`, `patience = -1.0f` (`0xbf800000`).
  - `n_max_text_ctx` = `0x4000` (`16384` tokens at `0x14004629a`).
  - Thresholds (`0x140220248..0x140220264` & `+0x100`): `word_thold = 0.01f`, `max_initial_ts = 1.0f`, `length_penalty = -1.0f`, `temperature_inc = 0.20f`, `entropy_thold = 2.40f`, `logprob_thold = -1.00f`, `no_speech_thold = 0.60f`, `grammar_penalty = 100.0f` (`0x42c80000`).
- **CLI Argument Parser (`whisper_params_parse` at `0x14000a110` / `0x14000a936`)**:
  - Exact flag bindings: `-m` / `--model`, `-t` / `--threads`, `-bs` / `--beam-size`, `-bo` / `--best-of`, `-mc` / `--max-context`, `-wt` / `--word-thold`, `-et` / `--entropy-thold`, `-lpt` / `--logprob-thold`, `-nth` / `--no-speech-thold`, `-tpi` / `--temperature-inc`, `--grammar-penalty`, `-di` / `--diarize`, `-tdrz` / `--tinydiarize`, `-l` / `--language` (lowercased in-place via `tolower`), `-of` / `--output-file`, `-f` / `--file`, and sidecar writers `-osrt` / `--output-srt`, `-ovtt` / `--output-vtt`, `-otxt` / `--output-txt`.

### 1.5 Native Windows Elevation Helper (`resources/elevate.exe`, Ghidra Decompiled)
- **CLI Parser (`FUN_00401570` at `0x401570`), Command Wrapper (`FUN_00401490` at `0x401490`), Launcher (`FUN_004013f0` at `0x4013f0`), Event Init (`FUN_00401000` at `0x401000`)**:
  - Verifies Windows NT version `dwMajorVersion >= 6` (`GetVersionExW`, `sizeof(OSVERSIONINFOW) = 0x114`).
  - Supports flags `-?`, `-wait` (`WaitForSingleObject(hProcess, 0xFFFFFFFF)`), and `-k` (expands `%COMSPEC%` up to `0x104` `MAX_PATH` chars and formats `/K "<cmd>"` into `0x208`-wchar buffer).
  - Executes `ShellExecuteExW` (`cbSize = 0x3c`, `fMask = 0x440` = `SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI`, `lpVerb = L"runas"`, `nShow = 0`).

---

## 2. Window & Shell Layout (`dist-electron/main.js`, `dist/assets/index-VivF5nj-.css`, `dist/assets/index-NZIC7WSR.js`)

| Parameter | Value | Source |
|---|---|---|
| Default Window Size | `1160 × 700` px | `dist-electron/main.js` `createWindow` |
| Minimum Window Size | `800 × 500` px | `dist-electron/main.js` `createWindow` |
| Linux Titlebar Overlay Height | `44` px | `dist-electron/main.js` `LINUX_TITLEBAR_HEIGHT` |
| Show Traditional Menu Bar (Win) | `false` | `dist-electron/ipc/settings.js` `DEFAULTS.ShowWindowsMenuBar` |
| Confirm On Close | `true` | `dist-electron/ipc/settings.js` `DEFAULTS.ConfirmOnClose` |
| Left Navigation Rail Width | `94` px (`border-radius: 0 16px 16px 0`) | `dist/assets/index-NZIC7WSR.js` `KS` |
| Nav Rail Top Icon Circle | `48 × 48` px (`border-radius: 24px`) | `dist/assets/index-NZIC7WSR.js` `KS` |
| Nav Rail Item Width | `78` px | `dist/assets/index-NZIC7WSR.js` `KS` |
| Nav Pill Size & Radius | `60 × 34` px, `17` px radius | `dist/assets/index-VivF5nj-.css` `.nav-pill` |
| Slide-out Drawer Width | `300` px (`min 280`, `max 380`) | `dist/assets/index-NZIC7WSR.js` `GS` |
| Bottom Status Bar Height | `24` px (`padding: 0 20px`) | `dist/assets/index-NZIC7WSR.js` `QS` |
| Primary Action Button | `46` px height, `10` px radius, `15` px bold | `dist/assets/index-VivF5nj-.css` `.btn-primary` |
| Card Radius | `12` px (`.dl-card`, `.lib-card`, `.vc-card`) | `dist/assets/index-NZIC7WSR.js` |
| Progress Bar Height | `4` px (`2` px radius) | `dist/assets/index-VivF5nj-.css` `.progress` |
| Toggle Switch | `38 × 20` px (`16 × 16` px knob) | `dist/assets/index-VivF5nj-.css` `.switch` |
| Color Swatch | `36 × 36` px (`18` px radius) | `dist/assets/index-VivF5nj-.css` `.color-swatch` |
| Converter Tool List Width | `180` px (`68` px compact `< 880px`) | `dist/assets/index-NZIC7WSR.js` `ty` |
| Device Capture Right Column | `340` px | `dist/assets/index-NZIC7WSR.js` `fy` |

### Navigation Structure
- **6 Primary Rail Modules (`cd`)**:
  1. `downloader` — **Downloader** (`Ctrl+1`)
  2. `library` — **My Library** (`Ctrl+2`)
  3. `converter` — **Video Converter** (`Ctrl+3`)
  4. `recorder` — **Screen Recorder** (`Ctrl+4`)
  5. `audio` — **Audio Capture** (`Ctrl+5`)
  6. `device` — **Device Capture** (`Ctrl+6`)
- **Secondary Modules & Drawer Actions (`US` + `GS`)**:
  - `linkHistory` — **Link History**
  - `settings` — **Settings** (8 tabs: General, Appearance, Downloads, Network, Cast, Telegram bot, Transcription, License)
  - Modal actions: **Batch downloads**, **Scheduled downloads**, **Share with mobile** (QR), **Cast to…**, **About**, **Diagnostics**, **Network test**.

---

## 3. Theme & Color Tokens (`dist/assets/index-VivF5nj-.css`, `settings.js`, `index-NZIC7WSR.js`)

- **Startup Defaults**:
  - `DarkTheme = true`
  - `ColorTheme = 0`, mapped via `HS = ["pink", "blue", "purple", "bluegreen", "orange"]` to `"pink"` (`#e91e63`).
- **Dark Mode Surfaces**:
  - `--window-bg`: `#141320`, `--page-bg`: `#1c1b2a`, `--surface`: `#252336`, `--card`: `#2d2b3e`
  - `--text`: `#ffffff`, `--text-2`: `rgba(255, 255, 255, 0.69)`, `--divider`: `rgba(255, 255, 255, 0.08)`
- **Light Mode Surfaces**:
  - `--window-bg`: `#f5f5fa`, `--page-bg`: `#ffffff`, `--surface`: `#f0eff5`, `--card`: `#ffffff`
  - `--text`: `#1a1a1a`, `--text-2`: `rgba(0, 0, 0, 0.60)`
- **5 Selectable Accent Themes**:
  - `0` Pink `#e91e63`, `1` Blue `#1976d2`, `2` Purple `#7b1fa2`, `3` Blue & Green `#009688`, `4` Orange `#ff5722`.
- **Per-Module Fixed Accent Colors**:
  - Downloader: active `--accent`, My Library: `#ff5722`, Video Converter: `#ff5722`, Screen Recorder: `#4caf50`, Audio Capture: `#ff9800`, Device Capture: `#009688`, Cast: `#3f51b5`.

---

## 4. Downloader, Torrent, Scheduler & History Rules

- **Queue & Concurrency (`downloader.js`, `settings.js`, `licenseConfig.default.json`)**:
  - Default `SimultaneousDownloads`: `4` (range `1..=16`); Community tier `maxConcurrent = 2`, `batchMax = 10`, `maxHeight = 1439` px (1080p); Pro/Lifetime: unlimited.
  - Activity stall timeout (`STALL_MS`): `120000` ms (`120` s); queue pump interval: `15000` ms (`15` s).
- **Auto-Retry Rules (`scheduleAutoRetry` in `downloader.js`)**:
  - `AutoRetryOnBlocked = true`, `AutoRetryDelaySeconds = 180` s (`max(10, delay)`), `AutoRetryMaxAttempts = 5` (`max(1, attempts)`).
- **Torrent / Magnet Transport (`torrent.js` + `utp-native` `FUN_180011a50` / `FUN_18000c9f0` / `FUN_18000d250`)**:
  - Magnet URIs extract title from `dn=` and tracker endpoints from `tr=`, applying uTP transport defaults (`1435` B packet size, `20` B header, `100` ms target LEDBAT delay, `3000` ms initial RTO with `2×` exponential backoff, `576` B MTU floor, `29` s keepalive).
- **Scheduler (`scheduler.js`)**:
  - Poll tick `15000` ms (`15` s), initial check `1500` ms; recurrences `"once"`, `"daily"` (`+86400` s), `"weekly"` (`+604800` s).
- **Clipboard Monitor & Link History (`index-NZIC7WSR.js`, `linkHistory.js`)**:
  - Clipboard poll `1800` ms, dedup ring `40` URLs, max length `2048` chars; Link History deduplicates by URL, prepends newest, caps at `1000` entries.

---

## 5. Video Converter Profiles & 11 Media Tools (`profiles.js`, `converter.js`, `whisper-cli.exe`)

- **23 Built-in Profiles**: 9 Video (`MP4 H.264 1080p` CRF `20`, `720p` CRF `22`, `H.265 1080p`/`4K` CRF `24`, `WebM VP9` CRF `32`, `AV1` CRF `30`, `MKV`, `MOV`, `AVI`), 7 Audio (`MP3 320/192/128k`, `AAC 256k`, `Opus 128k`, `FLAC`, `WAV`), 3 Mobile (`iPhone`, `iPad`, `Android`), 3 Disc (`DVD NTSC`, `DVD PAL`, `Blu-ray 1080p`), 2 Animated (`GIF 480p`, `WebP`).
- **11 Converter Tools**: Convert, Extract MP3 (`loudnorm=I=-14:TP=-1.5:LRA=11`), Short/Reel (`9:16`, `1:1`, `4:5`), Join (`concat`), Split (`-c copy`), Resize, Chroma Key (similarity `0.3`), Audio Track (Replace/Mix), Meme (ASS `1920x1080` `Impact` 72pt), Transcribe (`whisper-cli` with `threads = min(4, cores)`, `beam_size = 5`, `best_of = 5`, `word_thold = 0.01`, `entropy_thold = 2.40`, `logprob_thold = -1.00`, `no_speech_thold = 0.60`, `max_text_ctx = 16384`), and Text to Speech.
- **Unique Filename Rule**: Appends ` (1)`..` (999)` before extension.

---

## 6. Screen Recorder, Audio Capture & Device Capture (`recorder.js`, `index-NZIC7WSR.js`)

- **Screen Recorder**: `Full Screen` / `Window` / `Custom area` (`1280×720` @ `100,100`), FFmpeg `gdigrab` CRF `20` (high) / `23` (medium) / `28` (low), `15`/`24`/`30`/`60` fps, optional `1..=480` min auto-stop, global shortcuts `Ctrl+Shift+F9` (stop) & `Ctrl+Shift+F8` (pause), `96×96` px REC button.
- **Audio Capture**: `MP3`/`AAC`/`WAV`/`FLAC`, `96..=320` kbps (default `192` kbps).
- **Device Capture**: `1fr 340px` split layout, `320` px preview, default `1280x720` resolution, `50` px `#009688` record button.

---

## 7. Estimated / Placeholder Values

- **Neutral Branding (`estimated`)**: Original brand name, logo artwork, and vendor credits are replaced with neutral placeholders (`"Media Catcher Studio"`, geometric vector emblem) per clean-brand rules.
- **Runtime Dependency Probe (`estimated`)**: Because `dist-electron/ipc/dependencyCheck.jsc` is compiled V8 bytecode, external CLI availability (`ffmpeg`, `yt-dlp`, `whisper-cli`) is probed directly via `PATH` with built-in HTTP and sidecar fallbacks when external binaries are absent.
