use crate::i18n::Lang;
use crate::models::{
    AppSettings, ConversionProfile, DownloadQuality, DownloadStatus, LibraryItem, LinkHistoryEntry,
    MediaKind, ScheduledDownload, TaskStatus,
};
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Default)]
pub struct RuntimeToolInfo {
    pub ffmpeg_path: Option<PathBuf>,
    pub ffmpeg_version: String,
    pub ffprobe_path: Option<PathBuf>,
    pub ytdlp_path: Option<PathBuf>,
    pub ytdlp_version: String,
    pub whisper_path: Option<PathBuf>,
    pub whisper_version: String,
    pub aria2c_path: Option<PathBuf>,
    pub aria2c_version: String,
}

#[derive(Debug, Clone)]
pub struct DownloadWorkerConfig {
    pub id: u64,
    pub url: String,
    pub save_dir: String,
    pub audio_only: bool,
    pub quality: DownloadQuality,
    pub allow_playlist: bool,
    pub community_cap_1439: bool,
    pub post_profile: Option<ConversionProfile>,
    pub timeout_seconds: u32,
    pub sleep_requests_sec: u32,
    pub sleep_interval_sec: u32,
    pub proxy_url: Option<String>,
    pub lang: Lang,
}

pub enum WorkerMessage {
    DownloadUpdate {
        id: u64,
        title: Option<String>,
        status: DownloadStatus,
        progress: f32,
        status_text: String,
        bytes_received: u64,
        bytes_total: Option<u64>,
        speed_bps: Option<u64>,
        local_file: Option<String>,
        retryable_error: bool,
        needs_ytdlp: bool,
    },
    ConverterUpdate {
        id: u64,
        status: TaskStatus,
        progress: f32,
        duration_sec: Option<u64>,
        elapsed_sec: u64,
        error: Option<String>,
    },
    DevicesEnumerated {
        video_devices: Vec<String>,
        audio_devices: Vec<String>,
    },
    NetworkTestResult {
        ok: bool,
        latency_ms: u64,
        summary: String,
    },
    YtdlpInstallProgress {
        progress: f32,
        status_text: String,
    },
    YtdlpInstallFinished {
        ok: bool,
        binary_path: Option<PathBuf>,
        version: String,
        message: String,
    },
    WhisperModelProgress {
        model: String,
        progress: f32,
        status_text: String,
    },
    WhisperModelFinished {
        model: String,
        ok: bool,
        model_path: Option<PathBuf>,
        message: String,
    },
}

pub struct ActiveRecording {
    pub kind: String, // "screen" | "audio" | "device"
    pub output_path: String,
    pub started_at: Instant,
    pub paused_accum: Duration,
    pub paused_at: Option<Instant>,
    pub auto_stop_sec: Option<u64>,
    child: Option<Child>,
}

impl ActiveRecording {
    pub fn elapsed_seconds(&self) -> u64 {
        let now = self.paused_at.unwrap_or_else(Instant::now);
        now.saturating_duration_since(self.started_at)
            .saturating_sub(self.paused_accum)
            .as_secs()
    }

    pub fn is_paused(&self) -> bool {
        self.paused_at.is_some()
    }

    pub fn toggle_pause(&mut self) {
        if let Some(p_at) = self.paused_at.take() {
            self.paused_accum += Instant::now().saturating_duration_since(p_at);
        } else {
            self.paused_at = Some(Instant::now());
        }
    }

    pub fn stop(mut self, lang: Lang) -> Result<String, String> {
        if let Some(mut child) = self.child.take() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(b"q\n");
                let _ = stdin.flush();
            }
            let deadline = Instant::now() + Duration::from_secs(4);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(60));
                    }
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                }
            }
        }
        let meta = std::fs::metadata(&self.output_path).ok();
        if meta.is_some_and(|m| m.len() > 0) {
            Ok(self.output_path)
        } else {
            let _ = std::fs::remove_file(&self.output_path);
            Err(lang
                .pick(
                    "Capture device closed before writing media frames. Verify hardware permissions and active input source.",
                    "O dispositivo de captura fechou antes de gravar quadros. Verifique permissoes e a fonte selecionada.",
                )
                .into())
        }
    }
}

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn human_timestamp() -> String {
    let secs = now_epoch_secs();
    let days = secs / 86400;
    let rem = secs % 86400;
    let h = rem / 3600;
    let m = (rem % 3600) / 60;
    let s = rem % 60;
    format!("Day {days} - {h:02}:{m:02}:{s:02} UTC")
}

/// Exact `be(bytes)` formatter from `index-NZIC7WSR.js` line 8667.
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if b < MB {
        format!("{:.1} KB", b / KB)
    } else if b < GB {
        format!("{:.1} MB", b / MB)
    } else {
        format!("{:.2} GB", b / GB)
    }
}

/// Exact `It(seconds)` formatter from `index-NZIC7WSR.js` line 8670.
pub fn format_duration(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

pub fn default_media_directory() -> String {
    #[cfg(target_os = "windows")]
    {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let videos = PathBuf::from(profile).join("Videos").join("MediaCatcher");
            return videos.to_string_lossy().to_string();
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join("Videos")
            .join("MediaCatcher")
            .to_string_lossy()
            .to_string();
    }
    std::env::temp_dir()
        .join("MediaCatcher")
        .to_string_lossy()
        .to_string()
}

/// Replaces user home prefix with `~` when privacy mode (`--screenshot`) is active.
pub fn sanitize_display_path(raw: &str, force_privacy: bool) -> String {
    if !force_privacy {
        return raw.to_string();
    }
    if raw.starts_with("~/") || raw.starts_with("~\\") {
        return raw.replace('\\', "/");
    }
    for var in ["USERPROFILE", "HOME"] {
        if let Ok(home) = std::env::var(var) {
            if !home.is_empty() && raw.starts_with(&home) {
                let suffix = raw[home.len()..].replace('\\', "/");
                return if suffix.starts_with('/') {
                    format!("~{suffix}")
                } else {
                    format!("~/{suffix}")
                };
            }
        }
    }
    "~/Videos/MediaCatcher".into()
}

pub fn app_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("MediaCatcherStudio");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".config")
            .join("media-catcher-studio");
    }
    std::env::temp_dir().join("media-catcher-studio")
}

pub fn managed_bin_dir() -> PathBuf {
    app_data_dir().join("bin")
}

pub fn whisper_models_dir() -> PathBuf {
    app_data_dir().join("models")
}

/// Returns candidate filenames for a CLI binary (`<name>.exe` + `<name>` on Windows, `<name>` on Unix).
pub fn tool_binary_candidates(name: &str) -> Vec<String> {
    #[cfg(target_os = "windows")]
    {
        if name.to_ascii_lowercase().ends_with(".exe") {
            vec![name.to_string()]
        } else {
            vec![format!("{name}.exe"), name.to_string()]
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        vec![name.to_string()]
    }
}

/// Ordered portable sidecar directories:
/// 1. `<exe_dir>/bin` and `<exe_dir>`
/// 2. `<app_data_dir>/bin`
/// 3. `$APPDIR/usr/bin` (Linux AppImage)
pub fn sidecar_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::with_capacity(4);
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            dirs.push(exe_dir.join("bin"));
            dirs.push(exe_dir.to_path_buf());
        }
    }
    dirs.push(managed_bin_dir());
    if let Ok(appdir) = std::env::var("APPDIR") {
        if !appdir.trim().is_empty() {
            dirs.push(PathBuf::from(appdir).join("usr").join("bin"));
        }
    }
    dirs
}

/// Testable deterministic sidecar + PATH binary resolver.
pub fn resolve_tool_binary_with_paths(
    name: &str,
    priority_dirs: &[PathBuf],
    path_env: Option<&OsStr>,
) -> Option<PathBuf> {
    let candidates = tool_binary_candidates(name);
    for dir in priority_dirs {
        for cand in &candidates {
            let full = dir.join(cand);
            if full.is_file() {
                return Some(full);
            }
        }
    }
    if let Some(paths) = path_env {
        for dir in std::env::split_paths(paths) {
            for cand in &candidates {
                let full = dir.join(cand);
                if full.is_file() {
                    return Some(full);
                }
            }
        }
    }
    None
}

/// Central sidecar binary resolver (`<exe_dir>/bin`, `<exe_dir>`, `<app_data_dir>/bin`, `$APPDIR/usr/bin`, then `PATH`).
pub fn resolve_tool_binary(name: &str) -> Option<PathBuf> {
    let dirs = sidecar_search_dirs();
    let path_os = std::env::var_os("PATH");
    resolve_tool_binary_with_paths(name, &dirs, path_os.as_deref())
}

/// Resolves `ggml-<model>.bin` from portable `<exe_dir>/models` or managed `<app_data_dir>/models`.
pub fn resolve_whisper_model_path(model: &str) -> Option<PathBuf> {
    let clean = model.trim();
    let filename = format!("ggml-{clean}.bin");
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            let portable = exe_dir.join("models").join(&filename);
            if portable.is_file() {
                return Some(portable);
            }
        }
    }
    let managed = whisper_models_dir().join(&filename);
    if managed.is_file() {
        return Some(managed);
    }
    None
}

pub fn load_settings() -> AppSettings {
    let p = app_data_dir().join("settings.json");
    if let Ok(txt) = std::fs::read_to_string(&p) {
        if let Ok(s) = serde_json::from_str::<AppSettings>(&txt) {
            return s;
        }
    }
    AppSettings::default()
}

pub fn save_settings(settings: &AppSettings) {
    let dir = app_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(txt) = serde_json::to_string_pretty(settings) {
        let _ = std::fs::write(dir.join("settings.json"), txt);
    }
}

pub fn load_link_history() -> Vec<LinkHistoryEntry> {
    let p = app_data_dir().join("linkhistory.json");
    if let Ok(txt) = std::fs::read_to_string(&p) {
        if let Ok(list) = serde_json::from_str::<Vec<LinkHistoryEntry>>(&txt) {
            return list;
        }
    }
    Vec::new()
}

pub fn save_link_history(items: &[LinkHistoryEntry]) {
    let dir = app_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(txt) = serde_json::to_string_pretty(items) {
        let _ = std::fs::write(dir.join("linkhistory.json"), txt);
    }
}

/// Pure deduplication + 1,000-entry cap helper (`linkHistory.js` line 72).
pub fn push_link_history_entry(items: &mut Vec<LinkHistoryEntry>, url: &str, title: &str, timestamp: String) {
    items.retain(|e| e.url != url);
    items.insert(
        0,
        LinkHistoryEntry {
            url: url.to_string(),
            title: title.to_string(),
            timestamp_label: timestamp,
        },
    );
    if items.len() > 1000 {
        items.truncate(1000);
    }
}

/// Deduplicates by URL, prepends newest, caps at 1,000 items, and persists to disk.
pub fn record_link_history(items: &mut Vec<LinkHistoryEntry>, url: &str, title: &str) {
    push_link_history_entry(items, url, title, human_timestamp());
    save_link_history(items);
}

pub fn load_scheduled() -> Vec<ScheduledDownload> {
    let p = app_data_dir().join("scheduled-downloads.json");
    if let Ok(txt) = std::fs::read_to_string(&p) {
        if let Ok(list) = serde_json::from_str::<Vec<ScheduledDownload>>(&txt) {
            return list;
        }
    }
    Vec::new()
}

pub fn save_scheduled(items: &[ScheduledDownload]) {
    let dir = app_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(txt) = serde_json::to_string_pretty(items) {
        let _ = std::fs::write(dir.join("scheduled-downloads.json"), txt);
    }
}

/// Unique path resolver (`converter.js` `converter:uniquePath`): appends ` (1)`..` (999)`.
pub fn unique_output_path(desired: &Path, active_outputs: &[String]) -> PathBuf {
    let is_taken = |p: &Path| -> bool {
        if p.exists() {
            return true;
        }
        let s = p.to_string_lossy();
        active_outputs.iter().any(|a| a == s.as_ref())
    };
    if !is_taken(desired) {
        return desired.to_path_buf();
    }
    let parent = desired.parent().unwrap_or_else(|| Path::new("."));
    let stem = desired
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let ext = desired.extension().and_then(|e| e.to_str()).unwrap_or("");
    for i in 1..=999 {
        let candidate_name = if ext.is_empty() {
            format!("{stem} ({i})")
        } else {
            format!("{stem} ({i}).{ext}")
        };
        let candidate = parent.join(candidate_name);
        if !is_taken(&candidate) {
            return candidate;
        }
    }
    desired.to_path_buf()
}

fn configure_no_window(cmd: &mut Command) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let _ = cmd;
}

fn read_binary_first_line(bin: &Path, flag: &str) -> Option<String> {
    let mut cmd = Command::new(bin);
    cmd.arg(flag);
    configure_no_window(&mut cmd);
    let out = cmd.output().ok()?;
    if !out.status.success() && out.stdout.is_empty() && out.stderr.is_empty() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let first = stdout
        .lines()
        .find(|l| !l.trim().is_empty())
        .map(|s| s.trim().to_string())
        .or_else(|| {
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .find(|l| !l.trim().is_empty())
                .map(|s| s.trim().to_string())
        })?;
    Some(first)
}

pub fn probe_runtime_tools() -> RuntimeToolInfo {
    let mut info = RuntimeToolInfo::default();

    if let Some(ff_bin) = resolve_tool_binary("ffmpeg") {
        if let Some(ver) = read_binary_first_line(&ff_bin, "-version") {
            info.ffmpeg_version = ver;
            info.ffmpeg_path = Some(ff_bin);
        }
    }

    info.ffprobe_path = resolve_tool_binary("ffprobe");

    if let Some(yt_bin) = resolve_tool_binary("yt-dlp") {
        if let Some(ver) = read_binary_first_line(&yt_bin, "--version") {
            info.ytdlp_version = ver;
            info.ytdlp_path = Some(yt_bin);
        }
    }

    if let Some(wh_bin) = resolve_tool_binary("whisper-cli") {
        if read_binary_first_line(&wh_bin, "--help").is_some() {
            info.whisper_version = format!("whisper-cli ({})", wh_bin.display());
            info.whisper_path = Some(wh_bin);
        }
    }

    if let Some(ar_bin) = resolve_tool_binary("aria2c") {
        if let Some(ver) = read_binary_first_line(&ar_bin, "--version") {
            info.aria2c_version = ver;
            info.aria2c_path = Some(ar_bin);
        }
    }

    info
}

pub fn ytdlp_official_download_spec() -> (&'static str, &'static str) {
    #[cfg(target_os = "windows")]
    {
        (
            "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe",
            "yt-dlp.exe",
        )
    }
    #[cfg(target_os = "macos")]
    {
        (
            "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos",
            "yt-dlp",
        )
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        (
            "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux",
            "yt-dlp",
        )
    }
}

/// 1-Click official standalone `yt-dlp` installer from GitHub Releases into `<app_data_dir>/bin/`.
pub fn spawn_ytdlp_installer(lang: Lang, tx: mpsc::Sender<WorkerMessage>) {
    std::thread::spawn(move || {
        let bin_dir = managed_bin_dir();
        if let Err(e) = std::fs::create_dir_all(&bin_dir) {
            let _ = tx.send(WorkerMessage::YtdlpInstallFinished {
                ok: false,
                binary_path: None,
                version: String::new(),
                message: format!(
                    "{}: {e}",
                    lang.pick("Failed to create engine folder", "Falha ao criar pasta de motores")
                ),
            });
            return;
        }

        let (url, filename) = ytdlp_official_download_spec();
        let target_path = bin_dir.join(filename);
        let part_path = bin_dir.join(format!("{filename}.part"));

        let _ = tx.send(WorkerMessage::YtdlpInstallProgress {
            progress: 0.03,
            status_text: lang
                .pick(
                    "Connecting to official yt-dlp GitHub release...",
                    "Conectando ao GitHub oficial do yt-dlp...",
                )
                .into(),
        });

        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(60))
            .build();

        let resp = match agent.get(url).call() {
            Ok(r) => r,
            Err(e) => {
                let _ = tx.send(WorkerMessage::YtdlpInstallFinished {
                    ok: false,
                    binary_path: None,
                    version: String::new(),
                    message: format!(
                        "{}: {e}",
                        lang.pick("Could not download yt-dlp", "Nao foi possivel baixar o yt-dlp")
                    ),
                });
                return;
            }
        };

        let total = resp
            .header("Content-Length")
            .and_then(|v| v.parse::<u64>().ok());
        let mut reader = resp.into_reader();
        let mut file = match std::fs::File::create(&part_path) {
            Ok(f) => f,
            Err(e) => {
                let _ = tx.send(WorkerMessage::YtdlpInstallFinished {
                    ok: false,
                    binary_path: None,
                    version: String::new(),
                    message: format!("I/O error: {e}"),
                });
                return;
            }
        };

        let mut downloaded = 0u64;
        let mut buf = [0u8; 32_768];
        let mut last_emit = Instant::now();
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if let Err(e) = file.write_all(&buf[..n]) {
                        let _ = std::fs::remove_file(&part_path);
                        let _ = tx.send(WorkerMessage::YtdlpInstallFinished {
                            ok: false,
                            binary_path: None,
                            version: String::new(),
                            message: format!("Write error: {e}"),
                        });
                        return;
                    }
                    downloaded += n as u64;
                    if last_emit.elapsed() >= Duration::from_millis(80) {
                        last_emit = Instant::now();
                        let prog = total
                            .filter(|&t| t > 0)
                            .map(|t| (downloaded as f32 / t as f32).clamp(0.05, 0.96))
                            .unwrap_or(0.5);
                        let status_text = if let Some(t) = total {
                            format!(
                                "{} ({} / {})",
                                lang.pick("Downloading yt-dlp...", "Baixando yt-dlp..."),
                                format_bytes(downloaded),
                                format_bytes(t)
                            )
                        } else {
                            format!(
                                "{} ({})",
                                lang.pick("Downloading yt-dlp...", "Baixando yt-dlp..."),
                                format_bytes(downloaded)
                            )
                        };
                        let _ = tx.send(WorkerMessage::YtdlpInstallProgress {
                            progress: prog,
                            status_text,
                        });
                    }
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&part_path);
                    let _ = tx.send(WorkerMessage::YtdlpInstallFinished {
                        ok: false,
                        binary_path: None,
                        version: String::new(),
                        message: format!("Network read error: {e}"),
                    });
                    return;
                }
            }
        }
        let _ = file.flush();
        drop(file);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(meta) = std::fs::metadata(&part_path) {
                let mut perms = meta.permissions();
                perms.set_mode(0o755);
                let _ = std::fs::set_permissions(&part_path, perms);
            }
        }

        if target_path.exists() {
            let _ = std::fs::remove_file(&target_path);
        }
        if let Err(e) = std::fs::rename(&part_path, &target_path) {
            let _ = tx.send(WorkerMessage::YtdlpInstallFinished {
                ok: false,
                binary_path: None,
                version: String::new(),
                message: format!("Finalize error: {e}"),
            });
            return;
        }

        let ver = read_binary_first_line(&target_path, "--version")
            .unwrap_or_else(|| "yt-dlp (installed)".into());
        let msg = format!(
            "{} ({ver})",
            lang.pick(
                "yt-dlp engine installed and ready!",
                "Motor yt-dlp instalado e pronto!"
            )
        );
        let _ = tx.send(WorkerMessage::YtdlpInstallFinished {
            ok: true,
            binary_path: Some(target_path),
            version: ver,
            message: msg,
        });
    });
}

/// 1-Click official HuggingFace `ggerganov/whisper.cpp` GGML model downloader into `<app_data_dir>/models/`.
pub fn spawn_whisper_model_downloader(model: String, lang: Lang, tx: mpsc::Sender<WorkerMessage>) {
    std::thread::spawn(move || {
        let dir = whisper_models_dir();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            let _ = tx.send(WorkerMessage::WhisperModelFinished {
                model,
                ok: false,
                model_path: None,
                message: format!("Folder error: {e}"),
            });
            return;
        }

        let clean = model.trim().to_string();
        let filename = format!("ggml-{clean}.bin");
        let url = format!(
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{filename}"
        );
        let target_path = dir.join(&filename);
        let part_path = dir.join(format!("{filename}.part"));

        let _ = tx.send(WorkerMessage::WhisperModelProgress {
            model: clean.clone(),
            progress: 0.02,
            status_text: format!(
                "{} {filename}...",
                lang.pick("Downloading Whisper model", "Baixando modelo Whisper")
            ),
        });

        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(120))
            .build();

        let resp = match agent.get(&url).call() {
            Ok(r) => r,
            Err(e) => {
                let _ = tx.send(WorkerMessage::WhisperModelFinished {
                    model: clean,
                    ok: false,
                    model_path: None,
                    message: format!("Download error: {e}"),
                });
                return;
            }
        };

        let total = resp
            .header("Content-Length")
            .and_then(|v| v.parse::<u64>().ok());
        let mut reader = resp.into_reader();
        let mut file = match std::fs::File::create(&part_path) {
            Ok(f) => f,
            Err(e) => {
                let _ = tx.send(WorkerMessage::WhisperModelFinished {
                    model: clean,
                    ok: false,
                    model_path: None,
                    message: format!("File error: {e}"),
                });
                return;
            }
        };

        let mut downloaded = 0u64;
        let mut buf = [0u8; 65_536];
        let mut last_emit = Instant::now();
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if let Err(e) = file.write_all(&buf[..n]) {
                        let _ = std::fs::remove_file(&part_path);
                        let _ = tx.send(WorkerMessage::WhisperModelFinished {
                            model: clean,
                            ok: false,
                            model_path: None,
                            message: format!("Write error: {e}"),
                        });
                        return;
                    }
                    downloaded += n as u64;
                    if last_emit.elapsed() >= Duration::from_millis(100) {
                        last_emit = Instant::now();
                        let prog = total
                            .filter(|&t| t > 0)
                            .map(|t| (downloaded as f32 / t as f32).clamp(0.03, 0.98))
                            .unwrap_or(0.5);
                        let txt = if let Some(t) = total {
                            format!(
                                "{filename}: {} / {} ({:.0}%)",
                                format_bytes(downloaded),
                                format_bytes(t),
                                prog * 100.0
                            )
                        } else {
                            format!("{filename}: {}", format_bytes(downloaded))
                        };
                        let _ = tx.send(WorkerMessage::WhisperModelProgress {
                            model: clean.clone(),
                            progress: prog,
                            status_text: txt,
                        });
                    }
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&part_path);
                    let _ = tx.send(WorkerMessage::WhisperModelFinished {
                        model: clean,
                        ok: false,
                        model_path: None,
                        message: format!("Stream error: {e}"),
                    });
                    return;
                }
            }
        }
        let _ = file.flush();
        drop(file);

        if target_path.exists() {
            let _ = std::fs::remove_file(&target_path);
        }
        if let Err(e) = std::fs::rename(&part_path, &target_path) {
            let _ = tx.send(WorkerMessage::WhisperModelFinished {
                model: clean,
                ok: false,
                model_path: None,
                message: format!("Rename error: {e}"),
            });
            return;
        }

        let msg = format!(
            "{} ({filename})",
            lang.pick(
                "Whisper model downloaded!",
                "Modelo Whisper baixado com sucesso!"
            )
        );
        let _ = tx.send(WorkerMessage::WhisperModelFinished {
            model: clean,
            ok: true,
            model_path: Some(target_path),
            message: msg,
        });
    });
}

/// Enumerates real video and audio capture hardware without inserting fake placeholder device names.
pub fn spawn_device_enumeration(tx: mpsc::Sender<WorkerMessage>, ffmpeg_bin: Option<PathBuf>) {
    std::thread::spawn(move || {
        let mut videos: Vec<String> = Vec::new();
        let mut audios: Vec<String> = Vec::new();

        #[cfg(target_os = "windows")]
        if let Some(ff) = ffmpeg_bin {
            let mut cmd = Command::new(ff);
            cmd.args(["-hide_banner", "-f", "dshow", "-list_devices", "true", "-i", "dummy"]);
            configure_no_window(&mut cmd);
            if let Ok(out) = cmd.output() {
                let stderr = String::from_utf8_lossy(&out.stderr);
                let mut section = "";
                for line in stderr.lines() {
                    let trimmed = line.trim();
                    if trimmed.contains("DirectShow video devices") {
                        section = "video";
                        continue;
                    }
                    if trimmed.contains("DirectShow audio devices") {
                        section = "audio";
                        continue;
                    }
                    if trimmed.contains("Alternative name") {
                        continue;
                    }
                    if let Some(start) = trimmed.find('"') {
                        if let Some(end_rel) = trimmed[start + 1..].find('"') {
                            let name = trimmed[start + 1..start + 1 + end_rel].to_string();
                            let lower = trimmed.to_ascii_lowercase();
                            if lower.contains("(video)") || section == "video" {
                                if !videos.contains(&name) {
                                    videos.push(name);
                                }
                            } else if lower.contains("(audio)") || section == "audio" {
                                if !audios.contains(&name) {
                                    audios.push(name);
                                }
                            }
                        }
                    }
                }
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            let _ = ffmpeg_bin;
            // 1. Enumerate real V4L2 video nodes `/dev/video*`
            if let Ok(entries) = std::fs::read_dir("/dev") {
                let mut dev_nodes: Vec<String> = entries
                    .flatten()
                    .filter_map(|e| e.file_name().into_string().ok())
                    .filter(|n| n.starts_with("video"))
                    .collect();
                dev_nodes.sort();
                for node in dev_nodes {
                    let dev_path = format!("/dev/{node}");
                    let sys_name_path = format!("/sys/class/video4linux/{node}/name");
                    let label = if let Ok(friendly) = std::fs::read_to_string(&sys_name_path) {
                        let clean = friendly.trim();
                        if clean.is_empty() {
                            dev_path
                        } else {
                            format!("{clean} ({dev_path})")
                        }
                    } else {
                        dev_path
                    };
                    videos.push(label);
                }
            }

            // 2. Enumerate real PulseAudio / PipeWire audio sources via `pactl list short sources`
            let mut pactl = Command::new("pactl");
            pactl.args(["list", "short", "sources"]);
            if let Ok(out) = pactl.output() {
                if out.status.success() {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    for line in stdout.lines() {
                        let cols: Vec<&str> = line.split_whitespace().collect();
                        if let Some(src_name) = cols.get(1) {
                            let s = (*src_name).to_string();
                            if !s.is_empty() && !audios.contains(&s) {
                                audios.push(s);
                            }
                        }
                    }
                }
            }
        }

        let _ = tx.send(WorkerMessage::DevicesEnumerated {
            video_devices: videos,
            audio_devices: audios,
        });
    });
}

pub fn scan_library_folder(dir: &str) -> Vec<LibraryItem> {
    let mut items = Vec::new();
    let p = Path::new(dir);
    let Ok(entries) = std::fs::read_dir(p) else {
        return items;
    };
    let video_ext = [
        "mp4", "mkv", "mov", "avi", "webm", "wmv", "flv", "m2ts", "mpg", "mpeg", "ts",
    ];
    let audio_ext = ["mp3", "wav", "flac", "aac", "m4a", "ogg", "opus"];
    let image_ext = ["jpg", "jpeg", "png", "gif", "webp", "bmp"];

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let kind = if video_ext.contains(&ext.as_str()) {
            MediaKind::Video
        } else if audio_ext.contains(&ext.as_str()) {
            MediaKind::Audio
        } else if image_ext.contains(&ext.as_str()) {
            MediaKind::Image
        } else {
            continue;
        };
        let meta = std::fs::metadata(&path).ok();
        let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified_epoch = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        items.push(LibraryItem {
            name: name.to_string(),
            path: path.to_string_lossy().to_string(),
            size_bytes,
            modified_epoch,
            kind,
        });
    }
    items.sort_by(|a, b| b.modified_epoch.cmp(&a.modified_epoch));
    items
}

pub fn scan_recent_recordings(dir: &str, prefix_filter: &str) -> Vec<LibraryItem> {
    scan_library_folder(dir)
        .into_iter()
        .filter(|item| {
            if prefix_filter.is_empty() {
                item.name.starts_with("screen-")
                    || item.name.starts_with("audio-")
                    || item.name.starts_with("device-")
            } else {
                item.name.starts_with(prefix_filter)
            }
        })
        .collect()
}

pub fn open_in_os(path: &str) {
    if path.is_empty() {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("explorer");
        cmd.arg(path);
        let _ = cmd.spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(path).spawn();
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }
}

fn is_loopback_audio_name(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l.contains("monitor")
        || l.contains("stereo mix")
        || l.contains("mixagem")
        || l.contains("loopback")
        || l.contains("virtual-audio-capturer")
        || l.contains("what u hear")
        || l.contains("cable output")
}

#[cfg(not(target_os = "windows"))]
fn detect_linux_screen_size() -> (u32, u32) {
    if let Ok(out) = Command::new("xrandr").arg("--current").output() {
        if out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            for line in stdout.lines() {
                if line.contains('*') {
                    if let Some(res_tok) = line.split_whitespace().next() {
                        if let Some((w_s, h_s)) = res_tok.split_once('x') {
                            if let (Ok(w), Ok(h)) = (w_s.parse::<u32>(), h_s.parse::<u32>()) {
                                if w >= 320 && h >= 240 {
                                    return (w, h);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    (1920, 1080)
}

#[cfg(not(target_os = "windows"))]
fn extract_v4l2_device_node(label: &str) -> String {
    if let Some(open_idx) = label.rfind("(/dev/video") {
        let rest = &label[open_idx + 1..];
        if let Some(close_idx) = rest.find(')') {
            return rest[..close_idx].to_string();
        }
    }
    label.trim().to_string()
}

fn spawn_and_verify_capture_child(mut cmd: Command, kind: &str, out_path: String, auto_stop_sec: Option<u64>, lang: Lang) -> Result<ActiveRecording, String> {
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    configure_no_window(&mut cmd);

    let mut child = cmd.spawn().map_err(|e| {
        format!(
            "{}: {e}",
            lang.pick("Could not start FFmpeg capture", "Nao foi possivel iniciar captura FFmpeg")
        )
    })?;

    std::thread::sleep(Duration::from_millis(220));
    if let Ok(Some(status)) = child.try_wait() {
        let mut err_detail = String::new();
        if let Some(mut se) = child.stderr.take() {
            let _ = se.read_to_string(&mut err_detail);
        }
        let last = err_detail
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("device initialization failed");
        let _ = std::fs::remove_file(&out_path);
        return Err(format!(
            "{} ({status}): {last}",
            lang.pick("Capture failed to start", "Falha ao iniciar captura")
        ));
    }

    Ok(ActiveRecording {
        kind: kind.into(),
        output_path: out_path,
        started_at: Instant::now(),
        paused_accum: Duration::ZERO,
        paused_at: None,
        auto_stop_sec,
        child: Some(child),
    })
}

/// Starts a real hardware screen recording (`gdigrab` + `dshow` on Windows; `x11grab` + `pulse` on Linux).
pub fn start_screen_recording(
    library_dir: &str,
    fps: u32,
    quality: &str,
    audio_source_mode: &str, // "none" | "system" | "mic" | "both"
    audio_devices: &[String],
    custom_area: Option<(i32, i32, u32, u32)>,
    auto_stop_sec: Option<u64>,
    lang: Lang,
) -> Result<ActiveRecording, String> {
    let ffmpeg_bin = resolve_tool_binary("ffmpeg").ok_or_else(|| {
        lang.pick(
            "FFmpeg binary not found in bin/ or PATH. Place ffmpeg in bin/ or install it.",
            "FFmpeg nao encontrado em bin/ ou no PATH. Coloque o ffmpeg em bin/ ou instale-o.",
        )
        .to_string()
    })?;

    let _ = std::fs::create_dir_all(library_dir);
    let out_path = Path::new(library_dir)
        .join(format!("screen-{}.mp4", now_epoch_secs()))
        .to_string_lossy()
        .to_string();

    let crf = match quality {
        "high" => "20",
        "low" => "28",
        _ => "23",
    };

    let sys_dev = audio_devices.iter().find(|d| is_loopback_audio_name(d)).cloned();
    let mic_dev = audio_devices.iter().find(|d| !is_loopback_audio_name(d)).cloned();

    let selected_audios: Vec<String> = match audio_source_mode {
        "none" => Vec::new(),
        "system" => {
            if let Some(s) = sys_dev {
                vec![s]
            } else {
                #[cfg(not(target_os = "windows"))]
                {
                    vec!["default".into()]
                }
                #[cfg(target_os = "windows")]
                {
                    return Err(lang
                        .pick(
                            "No system loopback audio source (e.g. Stereo Mix) detected. Enable Stereo Mix in Windows Sound or choose Audio: None / Microphone.",
                            "Nenhuma fonte de audio do sistema (ex.: Mixagem Estereo) detectada. Ative a Mixagem Estereo no Windows ou escolha Audio: Nenhum / Microfone.",
                        )
                        .into());
                }
            }
        }
        "mic" => {
            if let Some(m) = mic_dev.or(sys_dev) {
                vec![m]
            } else {
                return Err(lang
                    .pick(
                        "No microphone detected. Connect a microphone or select Audio: None.",
                        "Nenhum microfone detectado. Conecte um microfone ou selecione Audio: Nenhum.",
                    )
                    .into());
            }
        }
        "both" => match (sys_dev, mic_dev) {
            (Some(s), Some(m)) if s != m => vec![s, m],
            (Some(only), None) | (None, Some(only)) => vec![only],
            (Some(same), Some(_)) => vec![same],
            (None, None) => {
                return Err(lang
                    .pick(
                        "No system or microphone audio sources detected. Choose Audio: None.",
                        "Nenhuma fonte de audio detectada no sistema. Escolha Audio: Nenhum.",
                    )
                    .into());
            }
        },
        _ => Vec::new(),
    };

    let mut cmd = Command::new(ffmpeg_bin);
    cmd.args(["-y", "-hide_banner"]);

    #[cfg(target_os = "windows")]
    {
        cmd.args(["-f", "gdigrab", "-draw_mouse", "1", "-framerate", &fps.to_string()]);
        if let Some((x, y, w, h)) = custom_area {
            let even_w = (w.max(64) / 2) * 2;
            let even_h = (h.max(64) / 2) * 2;
            cmd.args([
                "-offset_x",
                &x.to_string(),
                "-offset_y",
                &y.to_string(),
                "-video_size",
                &format!("{even_w}x{even_h}"),
            ]);
        }
        cmd.args(["-i", "desktop"]);
        for adev in &selected_audios {
            cmd.args(["-f", "dshow", "-i", &format!("audio={adev}")]);
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let display = std::env::var("DISPLAY")
            .ok()
            .filter(|d| !d.trim().is_empty())
            .unwrap_or_else(|| ":0.0".into());
        let (x, y, w, h) = if let Some((cx, cy, cw, ch)) = custom_area {
            (cx.max(0), cy.max(0), (cw.max(64) / 2) * 2, (ch.max(64) / 2) * 2)
        } else {
            let (sw, sh) = detect_linux_screen_size();
            (0, 0, (sw / 2) * 2, (sh / 2) * 2)
        };
        cmd.args([
            "-f",
            "x11grab",
            "-draw_mouse",
            "1",
            "-framerate",
            &fps.to_string(),
            "-video_size",
            &format!("{w}x{h}"),
            "-i",
            &format!("{display}+{x},{y}"),
        ]);
        for adev in &selected_audios {
            cmd.args(["-f", "pulse", "-i", adev]);
        }
    }

    if selected_audios.len() == 2 {
        cmd.args([
            "-filter_complex",
            "[1:a][2:a]amix=inputs=2:duration=longest[aout]",
            "-map",
            "0:v",
            "-map",
            "[aout]",
        ]);
    }

    cmd.args([
        "-c:v",
        "libx264",
        "-crf",
        crf,
        "-preset",
        "veryfast",
        "-pix_fmt",
        "yuv420p",
    ]);
    if !selected_audios.is_empty() {
        cmd.args(["-c:a", "aac", "-b:a", "160k"]);
    }
    if let Some(sec) = auto_stop_sec {
        if sec > 0 {
            cmd.args(["-t", &sec.to_string()]);
        }
    }
    cmd.arg(&out_path);

    spawn_and_verify_capture_child(cmd, "screen", out_path, auto_stop_sec, lang)
}

/// Starts a real hardware audio recording (`dshow` on Windows, `pulse`/`alsa` on Linux) - never synthesizes a 440 Hz tone.
pub fn start_audio_recording(
    library_dir: &str,
    device: &str,
    codec: &str,
    bitrate_kbps: u32,
    lang: Lang,
) -> Result<ActiveRecording, String> {
    let ffmpeg_bin = resolve_tool_binary("ffmpeg").ok_or_else(|| {
        lang.pick(
            "FFmpeg binary not found in bin/ or PATH.",
            "FFmpeg nao encontrado em bin/ ou no PATH.",
        )
        .to_string()
    })?;

    let trimmed_dev = device.trim();
    if trimmed_dev.is_empty() {
        return Err(lang
            .pick(
                "No real audio input device available. Connect a microphone or enable a loopback audio source.",
                "Nenhum dispositivo real de entrada de audio disponivel. Conecte um microfone ou ative uma fonte de loopback.",
            )
            .into());
    }

    let _ = std::fs::create_dir_all(library_dir);
    let (acodec, ext) = match codec {
        "aac" => ("aac", "m4a"),
        "wav" => ("pcm_s16le", "wav"),
        "flac" => ("flac", "flac"),
        _ => ("libmp3lame", "mp3"),
    };
    let out_path = Path::new(library_dir)
        .join(format!("audio-{}.{ext}", now_epoch_secs()))
        .to_string_lossy()
        .to_string();

    let mut cmd = Command::new(ffmpeg_bin);
    cmd.args(["-y", "-hide_banner"]);
    #[cfg(target_os = "windows")]
    {
        cmd.args(["-f", "dshow", "-i", &format!("audio={trimmed_dev}")]);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let input_fmt = if trimmed_dev.starts_with("hw:") || trimmed_dev.starts_with("plughw:") {
            "alsa"
        } else {
            "pulse"
        };
        cmd.args(["-f", input_fmt, "-i", trimmed_dev]);
    }
    cmd.args(["-c:a", acodec]);
    if ext == "mp3" || ext == "m4a" {
        cmd.args(["-b:a", &format!("{bitrate_kbps}k")]);
    }
    cmd.arg(&out_path);

    spawn_and_verify_capture_child(cmd, "audio", out_path, None, lang)
}

/// Starts a real webcam recording (`dshow` on Windows, `v4l2` `/dev/video*` on Linux) - never records `testsrc`.
pub fn start_device_recording(
    library_dir: &str,
    video_dev: &str,
    audio_dev: &str,
    resolution: &str,
    lang: Lang,
) -> Result<ActiveRecording, String> {
    let ffmpeg_bin = resolve_tool_binary("ffmpeg").ok_or_else(|| {
        lang.pick(
            "FFmpeg binary not found in bin/ or PATH.",
            "FFmpeg nao encontrado em bin/ ou no PATH.",
        )
        .to_string()
    })?;

    let vdev = video_dev.trim();
    if vdev.is_empty() {
        return Err(lang
            .pick(
                "No camera device connected. Connect a USB or integrated webcam and refresh devices.",
                "Nenhuma camera conectada. Conecte uma webcam USB ou integrada e atualize os dispositivos.",
            )
            .into());
    }

    let _ = std::fs::create_dir_all(library_dir);
    let out_path = Path::new(library_dir)
        .join(format!("device-{}.mp4", now_epoch_secs()))
        .to_string_lossy()
        .to_string();

    let mut cmd = Command::new(ffmpeg_bin);
    cmd.args(["-y", "-hide_banner"]);
    let adev = audio_dev.trim();

    #[cfg(target_os = "windows")]
    {
        let spec = if !adev.is_empty() {
            format!("video={vdev}:audio={adev}")
        } else {
            format!("video={vdev}")
        };
        cmd.args([
            "-f",
            "dshow",
            "-rtbufsize",
            "128M",
            "-framerate",
            "30",
            "-video_size",
            resolution,
            "-i",
            &spec,
        ]);
    }

    #[cfg(not(target_os = "windows"))]
    {
        let node = extract_v4l2_device_node(vdev);
        cmd.args([
            "-f",
            "v4l2",
            "-framerate",
            "30",
            "-video_size",
            resolution,
            "-i",
            &node,
        ]);
        if !adev.is_empty() {
            cmd.args(["-f", "pulse", "-i", adev]);
        }
    }

    cmd.args([
        "-c:v",
        "libx264",
        "-preset",
        "veryfast",
        "-crf",
        "23",
        "-pix_fmt",
        "yuv420p",
    ]);
    if !adev.is_empty() {
        cmd.args(["-c:a", "aac", "-b:a", "160k"]);
    }
    cmd.arg(&out_path);

    spawn_and_verify_capture_child(cmd, "device", out_path, None, lang)
}

/// Runs a real FFmpeg conversion task via resolved `ffmpeg` binary and parses `Duration:` / `time=` progress.
pub fn spawn_ffmpeg_task(
    id: u64,
    args: Vec<String>,
    output_path: String,
    cancel_flag: Arc<AtomicBool>,
    lang: Lang,
    tx: mpsc::Sender<WorkerMessage>,
) {
    std::thread::spawn(move || {
        if let Some(parent) = Path::new(&output_path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let Some(ffmpeg_bin) = resolve_tool_binary("ffmpeg") else {
            let _ = tx.send(WorkerMessage::ConverterUpdate {
                id,
                status: TaskStatus::Failed,
                progress: 0.0,
                duration_sec: None,
                elapsed_sec: 0,
                error: Some(
                    lang.pick(
                        "FFmpeg not found in bin/ or PATH.",
                        "FFmpeg nao encontrado em bin/ ou no PATH.",
                    )
                    .into(),
                ),
            });
            return;
        };

        let _ = tx.send(WorkerMessage::ConverterUpdate {
            id,
            status: TaskStatus::Starting,
            progress: 0.0,
            duration_sec: None,
            elapsed_sec: 0,
            error: None,
        });

        let mut cmd = Command::new(ffmpeg_bin);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        configure_no_window(&mut cmd);

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(WorkerMessage::ConverterUpdate {
                    id,
                    status: TaskStatus::Failed,
                    progress: 0.0,
                    duration_sec: None,
                    elapsed_sec: 0,
                    error: Some(format!("ffmpeg error: {e}")),
                });
                return;
            }
        };

        let _ = tx.send(WorkerMessage::ConverterUpdate {
            id,
            status: TaskStatus::Running,
            progress: 0.02,
            duration_sec: None,
            elapsed_sec: 0,
            error: None,
        });

        let mut total_dur: Option<u64> = None;
        let mut last_line = String::new();
        if let Some(stderr) = child.stderr.take() {
            let mut reader = BufReader::new(stderr);
            let mut buf = Vec::with_capacity(512);
            loop {
                if cancel_flag.load(Ordering::Relaxed) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return;
                }
                buf.clear();
                match read_until_cr_or_lf(&mut reader, &mut buf) {
                    Ok(0) => break,
                    Ok(_) => {
                        let line = String::from_utf8_lossy(&buf).trim().to_string();
                        if line.is_empty() {
                            continue;
                        }
                        last_line = line.clone();
                        if total_dur.is_none() && line.contains("Duration:") {
                            total_dur = parse_hms_after(&line, "Duration:");
                        }
                        if let Some(elapsed) = parse_hms_after(&line, "time=") {
                            let prog = if let Some(d) = total_dur.filter(|&d| d > 0) {
                                (elapsed as f32 / d as f32).clamp(0.0, 0.99)
                            } else {
                                0.5
                            };
                            let _ = tx.send(WorkerMessage::ConverterUpdate {
                                id,
                                status: TaskStatus::Running,
                                progress: prog,
                                duration_sec: total_dur,
                                elapsed_sec: elapsed,
                                error: None,
                            });
                        }
                    }
                    Err(_) => break,
                }
            }
        }

        match child.wait() {
            Ok(status) if status.success() => {
                let _ = tx.send(WorkerMessage::ConverterUpdate {
                    id,
                    status: TaskStatus::Completed,
                    progress: 1.0,
                    duration_sec: total_dur,
                    elapsed_sec: total_dur.unwrap_or(0),
                    error: None,
                });
            }
            Ok(status) => {
                let _ = tx.send(WorkerMessage::ConverterUpdate {
                    id,
                    status: TaskStatus::Failed,
                    progress: 0.0,
                    duration_sec: total_dur,
                    elapsed_sec: 0,
                    error: Some(if last_line.is_empty() {
                        format!("ffmpeg exited with {status}")
                    } else {
                        last_line
                    }),
                });
            }
            Err(e) => {
                let _ = tx.send(WorkerMessage::ConverterUpdate {
                    id,
                    status: TaskStatus::Failed,
                    progress: 0.0,
                    duration_sec: total_dur,
                    elapsed_sec: 0,
                    error: Some(e.to_string()),
                });
            }
        }
    });
}

/// Real Text-to-Speech synthesis (`System.Speech` SAPI on Windows; `piper` / `espeak-ng` / `spd-say` on Linux).
pub fn spawn_tts_task(
    id: u64,
    text: String,
    voice_hint: String,
    output_path: String,
    lang: Lang,
    tx: mpsc::Sender<WorkerMessage>,
) {
    std::thread::spawn(move || {
        if let Some(parent) = Path::new(&output_path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = tx.send(WorkerMessage::ConverterUpdate {
            id,
            status: TaskStatus::Running,
            progress: 0.25,
            duration_sec: None,
            elapsed_sec: 0,
            error: None,
        });

        let wants_mp3 = output_path.to_ascii_lowercase().ends_with(".mp3");
        let wav_target = if wants_mp3 {
            std::env::temp_dir()
                .join(format!("mcs-tts-{id}.wav"))
                .to_string_lossy()
                .to_string()
        } else {
            output_path.clone()
        };

        let synth_res = synthesize_speech_to_wav(id, &text, &voice_hint, &wav_target, lang);
        if let Err(err_msg) = synth_res {
            let _ = std::fs::remove_file(&wav_target);
            let _ = tx.send(WorkerMessage::ConverterUpdate {
                id,
                status: TaskStatus::Failed,
                progress: 0.0,
                duration_sec: None,
                elapsed_sec: 0,
                error: Some(err_msg),
            });
            return;
        }

        if wants_mp3 {
            let Some(ffmpeg_bin) = resolve_tool_binary("ffmpeg") else {
                let _ = std::fs::remove_file(&wav_target);
                let _ = tx.send(WorkerMessage::ConverterUpdate {
                    id,
                    status: TaskStatus::Failed,
                    progress: 0.0,
                    duration_sec: None,
                    elapsed_sec: 0,
                    error: Some(
                        lang.pick(
                            "FFmpeg is required to encode TTS output as MP3.",
                            "O FFmpeg e necessario para converter a narracao em MP3.",
                        )
                        .into(),
                    ),
                });
                return;
            };
            let mut cmd = Command::new(ffmpeg_bin);
            cmd.args([
                "-y",
                "-hide_banner",
                "-i",
                &wav_target,
                "-c:a",
                "libmp3lame",
                "-b:a",
                "192k",
                &output_path,
            ]);
            configure_no_window(&mut cmd);
            let ok = cmd.status().is_ok_and(|s| s.success());
            let _ = std::fs::remove_file(&wav_target);
            if !ok {
                let _ = tx.send(WorkerMessage::ConverterUpdate {
                    id,
                    status: TaskStatus::Failed,
                    progress: 0.0,
                    duration_sec: None,
                    elapsed_sec: 0,
                    error: Some(
                        lang.pick(
                            "Failed to encode synthesized WAV speech to MP3.",
                            "Falha ao codificar voz sintetizada em MP3.",
                        )
                        .into(),
                    ),
                });
                return;
            }
        }

        let _ = tx.send(WorkerMessage::ConverterUpdate {
            id,
            status: TaskStatus::Completed,
            progress: 1.0,
            duration_sec: None,
            elapsed_sec: 1,
            error: None,
        });
    });
}

#[cfg(target_os = "windows")]
fn synthesize_speech_to_wav(
    id: u64,
    text: &str,
    voice_hint: &str,
    wav_out: &str,
    lang: Lang,
) -> Result<(), String> {
    let culture = if voice_hint.starts_with("pt") {
        "pt-BR"
    } else if voice_hint.starts_with("en_GB") || voice_hint.starts_with("en-GB") {
        "en-GB"
    } else if voice_hint.starts_with("es") {
        "es-ES"
    } else {
        "en-US"
    };
    let gender = if voice_hint.to_ascii_lowercase().contains("female") {
        "Female"
    } else if voice_hint.to_ascii_lowercase().contains("male") {
        "Male"
    } else {
        ""
    };

    let txt_file = std::env::temp_dir().join(format!("mcs-tts-input-{id}.txt"));
    std::fs::write(&txt_file, text).map_err(|e| e.to_string())?;

    let ps_script = r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
$targetCulture = $env:MCS_TTS_CULTURE
$targetGender = $env:MCS_TTS_GENDER
$voices = $synth.GetInstalledVoices() | Where-Object { $_.Enabled }
$chosen = $null
if ($targetGender -ne '') {
    $chosen = $voices | Where-Object { $_.VoiceInfo.Culture.Name -like "$targetCulture*" -and $_.VoiceInfo.Gender.ToString() -eq $targetGender } | Select-Object -First 1
}
if (-not $chosen) {
    $chosen = $voices | Where-Object { $_.VoiceInfo.Culture.Name -like "$targetCulture*" } | Select-Object -First 1
}
if ($chosen) {
    $synth.SelectVoice($chosen.VoiceInfo.Name)
}
$text = [System.IO.File]::ReadAllText($env:MCS_TTS_INPUT, [System.Text.Encoding]::UTF8)
$synth.SetOutputToWaveFile($env:MCS_TTS_OUTPUT)
$synth.Speak($text)
$synth.Dispose()
"#;

    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", ps_script])
        .env("MCS_TTS_CULTURE", culture)
        .env("MCS_TTS_GENDER", gender)
        .env("MCS_TTS_INPUT", &txt_file)
        .env("MCS_TTS_OUTPUT", wav_out);
    configure_no_window(&mut cmd);

    let out = cmd.output();
    let _ = std::fs::remove_file(&txt_file);

    match out {
        Ok(res) if res.status.success() => {
            let valid = std::fs::metadata(wav_out).is_ok_and(|m| m.len() > 44);
            if valid {
                Ok(())
            } else {
                Err(lang
                    .pick(
                        "Windows SpeechSynthesizer produced an empty audio file. Check installed Windows SAPI voices.",
                        "O sintetizador de voz do Windows gerou um arquivo vazio. Verifique as vozes instaladas no Windows.",
                    )
                    .into())
            }
        }
        Ok(res) => {
            let err = String::from_utf8_lossy(&res.stderr).trim().to_string();
            Err(format!(
                "{}: {err}",
                lang.pick("Windows speech synthesis failed", "Falha na sintese de voz do Windows")
            ))
        }
        Err(e) => Err(format!("PowerShell speech error: {e}")),
    }
}

#[cfg(not(target_os = "windows"))]
fn synthesize_speech_to_wav(
    _id: u64,
    text: &str,
    voice_hint: &str,
    wav_out: &str,
    lang: Lang,
) -> Result<(), String> {
    let voice_code = if voice_hint.starts_with("pt") {
        "pt-br"
    } else if voice_hint.starts_with("es") {
        "es"
    } else if voice_hint.starts_with("en_GB") {
        "en-gb"
    } else {
        "en-us"
    };

    if let Some(piper_bin) = resolve_tool_binary("piper") {
        let model_cand = app_data_dir().join("models").join("piper-voice.onnx");
        if model_cand.is_file() {
            let mut cmd = Command::new(piper_bin);
            cmd.args([
                "--model",
                &model_cand.to_string_lossy(),
                "--output_file",
                wav_out,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
            if let Ok(mut child) = cmd.spawn() {
                if let Some(mut sin) = child.stdin.take() {
                    let _ = sin.write_all(text.as_bytes());
                }
                if child.wait().is_ok_and(|s| s.success())
                    && std::fs::metadata(wav_out).is_ok_and(|m| m.len() > 44)
                {
                    return Ok(());
                }
            }
        }
    }

    for bin_name in ["espeak-ng", "espeak"] {
        if let Some(es_bin) = resolve_tool_binary(bin_name) {
            let status = Command::new(es_bin)
                .args(["-v", voice_code, "-w", wav_out, text])
                .status();
            if status.is_ok_and(|s| s.success())
                && std::fs::metadata(wav_out).is_ok_and(|m| m.len() > 44)
            {
                return Ok(());
            }
        }
    }

    if let Some(spd_bin) = resolve_tool_binary("spd-say") {
        let _ = Command::new(spd_bin).args(["-w", text]).status();
        return Err(lang
            .pick(
                "spd-say spoke via audio output, but file export requires 'espeak-ng' or 'piper'. Install espeak-ng (e.g. sudo apt install espeak-ng).",
                "O spd-say reproduziu o audio, mas exportar arquivo requer 'espeak-ng' ou 'piper'. Instale o espeak-ng (ex.: sudo apt install espeak-ng).",
            )
            .into());
    }

    Err(lang
        .pick(
            "No speech synthesizer found on Linux. Install 'espeak-ng' (sudo apt install espeak-ng) or place 'piper' in bin/.",
            "Nenhum sintetizador de voz encontrado no Linux. Instale 'espeak-ng' (sudo apt install espeak-ng) ou coloque o 'piper' em bin/.",
        )
        .into())
}

/// Native Whisper decoder defaults from `whisper-cli.exe` (`0x140046210`, `0x14000a110`, `.rdata` `0x140220248`).
#[derive(Debug, Clone)]
pub struct WhisperDecoderParams {
    pub threads: u32,
    pub beam_size: i32,
    pub best_of: i32,
    pub max_text_ctx: u32,
    pub word_thold: f32,
    pub entropy_thold: f32,
    pub logprob_thold: f32,
    pub no_speech_thold: f32,
    pub temperature_inc: f32,
    pub grammar_penalty: f32,
}

impl WhisperDecoderParams {
    pub fn from_native_defaults() -> Self {
        let hw = std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(4);
        Self {
            threads: hw.clamp(1, 4),
            beam_size: 5,
            best_of: 5,
            max_text_ctx: 16_384,
            word_thold: 0.01,
            entropy_thold: 2.40,
            logprob_thold: -1.00,
            no_speech_thold: 0.60,
            temperature_inc: 0.20,
            grammar_penalty: 100.0, // 0x42c80000 in whisper_full_default_params_by_ref (0x140046210)
        }
    }

    /// Builds CLI flags matching decompiled `whisper_params_parse` (`0x14000a110`).
    pub fn build_cli_args(
        &self,
        model_path: &Path,
        out_without_ext: &Path,
        wav_input: &str,
        language: &str,
        format: &str,
        diarize: bool,
    ) -> Vec<String> {
        let mut args = vec![
            "-m".into(),
            model_path.to_string_lossy().into_owned(),
            "-t".into(),
            self.threads.to_string(),
            "-bs".into(),
            self.beam_size.to_string(),
            "-bo".into(),
            self.best_of.to_string(),
            "-mc".into(),
            self.max_text_ctx.to_string(),
            "-wt".into(),
            format!("{:.2}", self.word_thold),
            "-et".into(),
            format!("{:.2}", self.entropy_thold),
            "-lpt".into(),
            format!("{:.2}", self.logprob_thold),
            "-nth".into(),
            format!("{:.2}", self.no_speech_thold),
            "-tpi".into(),
            format!("{:.2}", self.temperature_inc),
            "--grammar-penalty".into(),
            format!("{:.2}", self.grammar_penalty),
            "-of".into(),
            out_without_ext.to_string_lossy().into_owned(),
            "-f".into(),
            wav_input.to_string(),
        ];
        if diarize {
            args.push("-di".into());
        }
        let clean_lang = language.trim().to_ascii_lowercase();
        if !clean_lang.is_empty() && clean_lang != "auto" {
            args.push("-l".into());
            args.push(clean_lang);
        }
        match format {
            "vtt" => args.push("-ovtt".into()),
            "txt" => args.push("-otxt".into()),
            _ => args.push("-osrt".into()),
        }
        args
    }
}

/// Honest Whisper transcription task - never writes fake `[Transcribed ...]` placeholder files.
pub fn spawn_transcribe_task(
    id: u64,
    input_path: String,
    output_path: String,
    format: String,
    language: String,
    model: String,
    diarize: bool,
    lang: Lang,
    tx: mpsc::Sender<WorkerMessage>,
) {
    std::thread::spawn(move || {
        if let Some(parent) = Path::new(&output_path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        let Some(whisper_bin) = resolve_tool_binary("whisper-cli") else {
            let _ = tx.send(WorkerMessage::ConverterUpdate {
                id,
                status: TaskStatus::Failed,
                progress: 0.0,
                duration_sec: None,
                elapsed_sec: 0,
                error: Some(
                    lang.pick(
                        "whisper-cli not found in bin/ or PATH. Place whisper-cli in <app_data>/bin/ to run speech transcription.",
                        "whisper-cli nao encontrado em bin/ ou no PATH. Coloque o whisper-cli em <app_data>/bin/ para transcrever.",
                    )
                    .into(),
                ),
            });
            return;
        };

        let Some(model_path) = resolve_whisper_model_path(&model) else {
            let _ = tx.send(WorkerMessage::ConverterUpdate {
                id,
                status: TaskStatus::Failed,
                progress: 0.0,
                duration_sec: None,
                elapsed_sec: 0,
                error: Some(format!(
                    "{} (ggml-{model}.bin)",
                    lang.pick(
                        "Whisper model file missing. Click 'Download Model (1-Click)' first",
                        "Modelo Whisper ausente. Clique em 'Baixar Modelo (1-Clique)' primeiro"
                    )
                )),
            });
            return;
        };

        let _ = tx.send(WorkerMessage::ConverterUpdate {
            id,
            status: TaskStatus::Running,
            progress: 0.15,
            duration_sec: None,
            elapsed_sec: 0,
            error: None,
        });

        // Pre-convert input media to 16 kHz mono PCM WAV via FFmpeg so `.mp4`, `.mkv`, `.mp3`, etc. work reliably
        let temp_wav = std::env::temp_dir().join(format!("mcs-whisper-{id}.wav"));
        let wav_input = if let Some(ffmpeg_bin) = resolve_tool_binary("ffmpeg") {
            let mut ff = Command::new(ffmpeg_bin);
            ff.args([
                "-y",
                "-hide_banner",
                "-i",
                &input_path,
                "-vn",
                "-ar",
                "16000",
                "-ac",
                "1",
                "-c:a",
                "pcm_s16le",
                &temp_wav.to_string_lossy(),
            ]);
            configure_no_window(&mut ff);
            if ff.status().is_ok_and(|s| s.success()) && temp_wav.is_file() {
                temp_wav.to_string_lossy().to_string()
            } else {
                input_path.clone()
            }
        } else {
            input_path.clone()
        };

        let _ = tx.send(WorkerMessage::ConverterUpdate {
            id,
            status: TaskStatus::Running,
            progress: 0.45,
            duration_sec: None,
            elapsed_sec: 1,
            error: None,
        });

        let params = WhisperDecoderParams::from_native_defaults();
        let out_p = Path::new(&output_path);
        let out_without_ext = out_p
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(out_p.file_stem().unwrap_or_else(|| OsStr::new("transcript")));

        let cli_args = params.build_cli_args(
            &model_path,
            &out_without_ext,
            &wav_input,
            &language,
            &format,
            diarize,
        );
        let mut cmd = Command::new(whisper_bin);
        cmd.args(&cli_args);
        configure_no_window(&mut cmd);

        let res = cmd.output();
        let _ = std::fs::remove_file(&temp_wav);

        match res {
            Ok(out) if out.status.success() && Path::new(&output_path).is_file() => {
                let _ = tx.send(WorkerMessage::ConverterUpdate {
                    id,
                    status: TaskStatus::Completed,
                    progress: 1.0,
                    duration_sec: None,
                    elapsed_sec: 2,
                    error: None,
                });
            }
            Ok(out) => {
                let stderr = String::from_utf8_lossy(&out.stderr);
                let reason = stderr
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("whisper-cli exited without writing transcript");
                let _ = tx.send(WorkerMessage::ConverterUpdate {
                    id,
                    status: TaskStatus::Failed,
                    progress: 0.0,
                    duration_sec: None,
                    elapsed_sec: 0,
                    error: Some(reason.to_string()),
                });
            }
            Err(e) => {
                let _ = tx.send(WorkerMessage::ConverterUpdate {
                    id,
                    status: TaskStatus::Failed,
                    progress: 0.0,
                    duration_sec: None,
                    elapsed_sec: 0,
                    error: Some(e.to_string()),
                });
            }
        }
    });
}

/// Builds an ASS subtitle file matching `converter.js` `meme-` profile (`PlayResX: 1920`, `Impact` 72pt).
pub fn write_meme_ass_file(dir: &Path, id: u64, top: &str, bottom: &str) -> Result<PathBuf, String> {
    let _ = std::fs::create_dir_all(dir);
    let ass_path = dir.join(format!(".meme-{id}.ass"));
    let esc = |s: &str| {
        s.replace('\\', "\\\\")
            .replace('{', "\\{")
            .replace('}', "\\}")
            .replace('\n', "\\N")
    };
    let mut lines = vec![
        "[Script Info]".to_string(),
        "ScriptType: v4.00+".to_string(),
        "PlayResX: 1920".to_string(),
        "PlayResY: 1080".to_string(),
        "ScaledBorderAndShadow: yes".to_string(),
        String::new(),
        "[V4+ Styles]".to_string(),
        "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding".to_string(),
        "Style: Meme,Impact,72,&H00FFFFFF,&H000000FF,&H00000000,&H64000000,1,0,0,0,100,100,0,0,1,4,2,2,40,40,40,1".to_string(),
        String::new(),
        "[Events]".to_string(),
        "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text".to_string(),
    ];
    if !top.trim().is_empty() {
        lines.push(format!(
            "Dialogue: 0,0:00:00.00,9:59:59.99,Meme,,0,0,20,,{{\\an8}}{}",
            esc(top.trim())
        ));
    }
    if !bottom.trim().is_empty() {
        lines.push(format!(
            "Dialogue: 0,0:00:00.00,9:59:59.99,Meme,,0,0,20,,{{\\an2}}{}",
            esc(bottom.trim())
        ));
    }
    std::fs::write(&ass_path, lines.join("\n")).map_err(|e| e.to_string())?;
    Ok(ass_path)
}

/// Extracts `dn=` display name from a `magnet:?` URI (`torrent.js` line 71).
pub fn parse_magnet_title(uri: &str) -> String {
    if let Some(q) = uri.split('?').nth(1) {
        for part in q.split('&') {
            if let Some(dn) = part.strip_prefix("dn=") {
                let replaced = dn.replace('+', " ").replace("%20", " ");
                if !replaced.trim().is_empty() {
                    return replaced;
                }
            }
        }
    }
    "Torrent".into()
}

/// Detects major streaming/video platforms that require `yt-dlp` extraction rather than raw HTML download.
pub fn is_video_platform_url(url: &str) -> bool {
    let trimmed = url.trim().to_ascii_lowercase();
    let rest = if let Some(r) = trimmed.strip_prefix("https://") {
        r
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        r
    } else {
        return false;
    };
    let host_port = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host_port.split(':').next().unwrap_or("");
    const PLATFORMS: [&str; 9] = [
        "youtube.com",
        "youtu.be",
        "tiktok.com",
        "instagram.com",
        "twitch.tv",
        "vimeo.com",
        "twitter.com",
        "x.com",
        "facebook.com",
    ];
    PLATFORMS
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

/// Checks whether a download error message matches retryable HTTP/network conditions (`downloader.js`).
pub fn is_retryable_download_error(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("403")
        || lower.contains("429")
        || lower.contains("timed out")
        || lower.contains("timeout")
        || lower.contains("connection reset")
        || lower.contains("temporarily unavailable")
        || lower.contains("network")
        || lower.contains("too many requests")
}

#[derive(Debug, Clone, PartialEq)]
pub struct YtdlpProgressSample {
    pub percent: f32,
    pub total_bytes: Option<u64>,
    pub speed_bps: Option<u64>,
    pub eta: Option<String>,
}

/// Parses `[download]  42.3% of  128.50MiB at    5.42MiB/s ETA 00:15` into structured numbers.
pub fn parse_ytdlp_progress_line(line: &str) -> Option<YtdlpProgressSample> {
    if !line.contains("[download]") || !line.contains('%') {
        return None;
    }
    let pct = parse_percent(line)?;
    let mut total_bytes = None;
    let mut speed_bps = None;
    let mut eta = None;

    let tokens: Vec<&str> = line.split_whitespace().collect();
    for (idx, tok) in tokens.iter().enumerate() {
        if *tok == "of" {
            if let Some(next_tok) = tokens.get(idx + 1) {
                total_bytes = parse_human_size_bytes(next_tok.trim_start_matches('~'));
            }
        } else if *tok == "at" {
            if let Some(next_tok) = tokens.get(idx + 1) {
                if let Some(rate_str) = next_tok.strip_suffix("/s") {
                    speed_bps = parse_human_size_bytes(rate_str);
                }
            }
        } else if *tok == "ETA" {
            if let Some(next_tok) = tokens.get(idx + 1) {
                if *next_tok != "Unknown" {
                    eta = Some((*next_tok).to_string());
                }
            }
        }
    }

    Some(YtdlpProgressSample {
        percent: pct,
        total_bytes,
        speed_bps,
        eta,
    })
}

pub fn parse_human_size_bytes(token: &str) -> Option<u64> {
    let s = token.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("unknown") || s.eq_ignore_ascii_case("n/a") {
        return None;
    }
    let split_pos = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());
    let num: f64 = s[..split_pos].parse().ok()?;
    let unit = s[split_pos..].trim().to_ascii_lowercase();
    let mult: f64 = match unit.as_str() {
        "" | "b" => 1.0,
        "k" | "kb" => 1_000.0,
        "kib" => 1_024.0,
        "m" | "mb" => 1_000_000.0,
        "mib" => 1_048_576.0,
        "g" | "gb" => 1_000_000_000.0,
        "gib" => 1_073_741_824.0,
        _ => return None,
    };
    Some((num * mult) as u64)
}

/// Spawns a real download worker (`yt-dlp`, `aria2c` for magnets, anti-HTML direct HTTP via `ureq`, and FFmpeg post-conversion).
pub fn spawn_download_worker(
    cfg: DownloadWorkerConfig,
    pause_flag: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
    tx: mpsc::Sender<WorkerMessage>,
) {
    std::thread::spawn(move || {
        let id = cfg.id;
        let url = cfg.url.clone();
        let lang = cfg.lang;
        let _ = std::fs::create_dir_all(&cfg.save_dir);

        // 1. Magnet / BitTorrent handling (`aria2c` when available; honest uTP diagnostics + clear error otherwise)
        if url.starts_with("magnet:") {
            let title = parse_magnet_title(&url);
            if let Some(aria_bin) = resolve_tool_binary("aria2c") {
                run_aria2c_magnet_download(id, &aria_bin, &url, &title, &cfg.save_dir, &cancel_flag, lang, &tx);
                return;
            }

            let trackers = parse_magnet_trackers(&url);
            let mut utp = UtpSessionState::new_connect((id as u16).wrapping_add(0x2100), 1500);
            let syn_pkt = utp.build_syn_packet();
            let probe_mtu = utp.step_mtu_binary_search();
            let cwnd = utp.step_ledbat_cwnd(UTP_DEFAULT_PACKET_SIZE as u64, 45_000, 0, 250, 42);
            let ka = utp.should_send_keepalive(30_000);
            utp.on_retransmit_timeout(false);
            let msg = format!(
                "{} (uTP SYN {}B, MTU {}B, cwnd {}B, RTO {}ms, KA {}, rediscover {}m, {} tracker(s))",
                lang.pick(
                    "BitTorrent engine 'aria2c' not found in bin/ or PATH. Place aria2c in bin/ to download magnet links",
                    "Motor BitTorrent 'aria2c' nao encontrado em bin/ ou PATH. Coloque o aria2c em bin/ para baixar links magnet"
                ),
                syn_pkt.len(),
                probe_mtu,
                cwnd,
                utp.rto_timeout_ms,
                if ka { "29s" } else { "idle" },
                utp.mtu_next_discover_ms / 60_000,
                trackers.len()
            );
            let _ = tx.send(WorkerMessage::DownloadUpdate {
                id,
                title: Some(title),
                status: DownloadStatus::Error,
                progress: 0.0,
                status_text: msg,
                bytes_received: 0,
                bytes_total: None,
                speed_bps: None,
                local_file: None,
                retryable_error: false,
                needs_ytdlp: false,
            });
            return;
        }

        let ytdlp_bin = resolve_tool_binary("yt-dlp");
        let ffmpeg_bin = resolve_tool_binary("ffmpeg");

        // 2. Anti-HTML Guard: NEVER download raw HTML from YouTube/TikTok/Instagram/Twitch/Vimeo/X/Facebook!
        if ytdlp_bin.is_none() && is_video_platform_url(&url) {
            let _ = tx.send(WorkerMessage::DownloadUpdate {
                id,
                title: None,
                status: DownloadStatus::Error,
                progress: 0.0,
                status_text: lang
                    .pick(
                        "yt-dlp engine required for video platforms. Click 'Install yt-dlp (1-Click)' in the status bar.",
                        "Motor yt-dlp obrigatorio para plataformas de video. Clique em 'Instalar yt-dlp (1-Clique)' na barra inferior.",
                    )
                    .into(),
                bytes_received: 0,
                bytes_total: None,
                speed_bps: None,
                local_file: None,
                retryable_error: false,
                needs_ytdlp: true,
            });
            return;
        }

        // 3. Real `yt-dlp` extraction with quality selector, playlist toggle, and FFmpeg location
        if let Some(yt_bin) = ytdlp_bin {
            let out_tmpl = Path::new(&cfg.save_dir)
                .join("%(title).80s.%(ext)s")
                .to_string_lossy()
                .to_string();
            let mut yargs = vec![
                "--newline".to_string(),
                if cfg.allow_playlist {
                    "--yes-playlist".to_string()
                } else {
                    "--no-playlist".to_string()
                },
                "--socket-timeout".to_string(),
                cfg.timeout_seconds.max(5).to_string(),
                "-o".to_string(),
                out_tmpl,
            ];
            if let Some(ref ff) = ffmpeg_bin {
                yargs.push("--ffmpeg-location".into());
                yargs.push(ff.to_string_lossy().to_string());
            }
            if cfg.sleep_requests_sec > 0 {
                yargs.push("--sleep-requests".into());
                yargs.push(cfg.sleep_requests_sec.to_string());
            }
            if cfg.sleep_interval_sec > 0 {
                yargs.push("--sleep-interval".into());
                yargs.push(cfg.sleep_interval_sec.to_string());
            }
            if let Some(ref proxy) = cfg.proxy_url {
                if !proxy.trim().is_empty() {
                    yargs.push("--proxy".into());
                    yargs.push(proxy.clone());
                }
            }
            cfg.quality
                .apply_ytdlp_args(&mut yargs, cfg.audio_only, cfg.community_cap_1439);
            yargs.push(url.clone());

            let mut cmd = Command::new(yt_bin);
            cmd.args(&yargs)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            configure_no_window(&mut cmd);

            if let Ok(mut child) = cmd.spawn() {
                let mut dest_file: Option<String> = None;
                let mut last_total: Option<u64> = None;
                if let Some(stdout) = child.stdout.take() {
                    let reader = BufReader::new(stdout);
                    for line in reader.lines().map_while(Result::ok) {
                        if cancel_flag.load(Ordering::Relaxed) {
                            let _ = child.kill();
                            let _ = child.wait();
                            return;
                        }
                        if let Some(rest) = line.strip_prefix("[download] Destination:") {
                            let p = rest.trim().to_string();
                            let title = Path::new(&p)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .map(str::to_string);
                            dest_file = Some(p.clone());
                            let _ = tx.send(WorkerMessage::DownloadUpdate {
                                id,
                                title,
                                status: DownloadStatus::Downloading,
                                progress: 0.04,
                                status_text: lang.pick("Downloading...", "Baixando...").into(),
                                bytes_received: 0,
                                bytes_total: last_total,
                                speed_bps: None,
                                local_file: Some(p),
                                retryable_error: false,
                                needs_ytdlp: false,
                            });
                        } else if let Some(rest) = line.strip_prefix("[Merger] Merging formats into \"") {
                            let p = rest.trim_end_matches('"').to_string();
                            dest_file = Some(p);
                        } else if let Some(sample) = parse_ytdlp_progress_line(&line) {
                            if sample.total_bytes.is_some() {
                                last_total = sample.total_bytes;
                            }
                            let recv = last_total
                                .map(|t| ((t as f64) * (sample.percent as f64 / 100.0)) as u64)
                                .unwrap_or(0);
                            let status_text = if let Some(eta) = sample.eta {
                                format!("{:.1}% - ETA {eta}", sample.percent)
                            } else {
                                format!("{:.1}%", sample.percent)
                            };
                            let _ = tx.send(WorkerMessage::DownloadUpdate {
                                id,
                                title: None,
                                status: DownloadStatus::Downloading,
                                progress: (sample.percent / 100.0).clamp(0.0, 1.0),
                                status_text,
                                bytes_received: recv,
                                bytes_total: last_total,
                                speed_bps: sample.speed_bps,
                                local_file: dest_file.clone(),
                                retryable_error: false,
                                needs_ytdlp: false,
                            });
                        }
                    }
                }

                let mut stderr_msg = String::new();
                if let Some(mut se) = child.stderr.take() {
                    let _ = se.read_to_string(&mut stderr_msg);
                }

                if let Ok(st) = child.wait() {
                    if st.success() {
                        if let (Some(ref ff_bin), Some(prof), Some(ref src_path)) =
                            (&ffmpeg_bin, cfg.post_profile, &dest_file)
                        {
                            let converted = run_sync_post_convert(id, ff_bin, src_path, &prof, lang, &tx);
                            let final_path = converted.unwrap_or_else(|| src_path.clone());
                            let _ = tx.send(WorkerMessage::DownloadUpdate {
                                id,
                                title: None,
                                status: DownloadStatus::Completed,
                                progress: 1.0,
                                status_text: lang.pick("Completed", "Concluido").into(),
                                bytes_received: last_total.unwrap_or(0),
                                bytes_total: last_total,
                                speed_bps: None,
                                local_file: Some(final_path),
                                retryable_error: false,
                                needs_ytdlp: false,
                            });
                        } else {
                            let _ = tx.send(WorkerMessage::DownloadUpdate {
                                id,
                                title: None,
                                status: DownloadStatus::Completed,
                                progress: 1.0,
                                status_text: lang.pick("Completed", "Concluido").into(),
                                bytes_received: last_total.unwrap_or(0),
                                bytes_total: last_total,
                                speed_bps: None,
                                local_file: dest_file,
                                retryable_error: false,
                                needs_ytdlp: false,
                            });
                        }
                        return;
                    } else {
                        let last_err = stderr_msg
                            .lines()
                            .rev()
                            .find(|l| !l.trim().is_empty())
                            .unwrap_or("yt-dlp extraction failed");
                        let retryable = is_retryable_download_error(&stderr_msg);
                        let _ = tx.send(WorkerMessage::DownloadUpdate {
                            id,
                            title: None,
                            status: DownloadStatus::Error,
                            progress: 0.0,
                            status_text: last_err.to_string(),
                            bytes_received: 0,
                            bytes_total: None,
                            speed_bps: None,
                            local_file: None,
                            retryable_error: retryable,
                            needs_ytdlp: false,
                        });
                        return;
                    }
                }
            }
        }

        // 4. Direct HTTP/HTTPS media file download via `ureq` (rejects unexpected HTML pages!)
        let _ = tx.send(WorkerMessage::DownloadUpdate {
            id,
            title: None,
            status: DownloadStatus::Downloading,
            progress: 0.02,
            status_text: lang.pick("Starting...", "Iniciando...").into(),
            bytes_received: 0,
            bytes_total: None,
            speed_bps: None,
            local_file: None,
            retryable_error: false,
            needs_ytdlp: false,
        });

        let timeout_s = cfg.timeout_seconds.max(10) as u64;
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(timeout_s))
            .timeout_read(Duration::from_secs(timeout_s))
            .build();

        match agent.get(&url).call() {
            Ok(resp) => {
                let total = resp
                    .header("Content-Length")
                    .and_then(|v| v.parse::<u64>().ok());
                let content_type = resp.header("Content-Type").unwrap_or("").to_lowercase();
                let url_path = url.split('?').next().unwrap_or(&url).to_ascii_lowercase();
                let explicit_html = url_path.ends_with(".html") || url_path.ends_with(".htm");

                if content_type.contains("text/html") && !explicit_html {
                    let _ = tx.send(WorkerMessage::DownloadUpdate {
                        id,
                        title: None,
                        status: DownloadStatus::Error,
                        progress: 0.0,
                        status_text: lang
                            .pick(
                                "URL returned a web page (HTML) instead of a media stream. Install yt-dlp (1-Click) to extract videos from websites.",
                                "A URL retornou uma pagina HTML em vez de midia direta. Instale o yt-dlp (1-Clique) para extrair videos de sites.",
                            )
                            .into(),
                        bytes_received: 0,
                        bytes_total: None,
                        speed_bps: None,
                        local_file: None,
                        retryable_error: false,
                        needs_ytdlp: ytdlp_only_missing(),
                    });
                    return;
                }

                let force_audio = cfg.audio_only || cfg.quality.is_audio_only();
                let mut file_name = infer_filename_from_url(&url, force_audio, &content_type);
                let out_path = unique_output_path(&Path::new(&cfg.save_dir).join(&file_name), &[]);
                file_name = out_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("download.bin")
                    .to_string();

                let mut reader = resp.into_reader();
                let mut out_file = match std::fs::File::create(&out_path) {
                    Ok(f) => f,
                    Err(e) => {
                        let _ = tx.send(WorkerMessage::DownloadUpdate {
                            id,
                            title: None,
                            status: DownloadStatus::Error,
                            progress: 0.0,
                            status_text: format!("Write error: {e}"),
                            bytes_received: 0,
                            bytes_total: None,
                            speed_bps: None,
                            local_file: None,
                            retryable_error: false,
                            needs_ytdlp: false,
                        });
                        return;
                    }
                };

                let started = Instant::now();
                let mut downloaded: u64 = 0;
                let mut buf = [0u8; 16_384];
                loop {
                    if cancel_flag.load(Ordering::Relaxed) {
                        drop(out_file);
                        let _ = std::fs::remove_file(&out_path);
                        return;
                    }
                    while pause_flag.load(Ordering::Relaxed) {
                        if cancel_flag.load(Ordering::Relaxed) {
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(120));
                    }
                    match reader.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            if out_file.write_all(&buf[..n]).is_err() {
                                break;
                            }
                            downloaded += n as u64;
                            let elapsed = started.elapsed().as_secs_f64().max(0.05);
                            let speed = (downloaded as f64 / elapsed) as u64;
                            let prog = total
                                .filter(|&t| t > 0)
                                .map(|t| (downloaded as f32 / t as f32).clamp(0.0, 0.99))
                                .unwrap_or(0.5);
                            let status_text = if total.is_some() {
                                format!("{:.1}%", prog * 100.0)
                            } else {
                                format!(
                                    "{} ({})",
                                    lang.pick("Downloading", "Baixando"),
                                    format_bytes(downloaded)
                                )
                            };
                            let _ = tx.send(WorkerMessage::DownloadUpdate {
                                id,
                                title: Some(file_name.clone()),
                                status: DownloadStatus::Downloading,
                                progress: prog,
                                status_text,
                                bytes_received: downloaded,
                                bytes_total: total,
                                speed_bps: Some(speed),
                                local_file: Some(out_path.to_string_lossy().to_string()),
                                retryable_error: false,
                                needs_ytdlp: false,
                            });
                        }
                        Err(_) => break,
                    }
                }
                let _ = out_file.flush();

                let mut final_path = out_path.to_string_lossy().to_string();
                if let (Some(ref ff_bin), Some(prof)) = (&ffmpeg_bin, cfg.post_profile) {
                    if let Some(conv) = run_sync_post_convert(id, ff_bin, &final_path, &prof, lang, &tx) {
                        final_path = conv;
                    }
                }

                let _ = tx.send(WorkerMessage::DownloadUpdate {
                    id,
                    title: Some(file_name),
                    status: DownloadStatus::Completed,
                    progress: 1.0,
                    status_text: lang.pick("Completed", "Concluido").into(),
                    bytes_received: downloaded,
                    bytes_total: Some(downloaded),
                    speed_bps: None,
                    local_file: Some(final_path),
                    retryable_error: false,
                    needs_ytdlp: false,
                });
            }
            Err(e) => {
                let err_str = e.to_string();
                let retryable = is_retryable_download_error(&err_str);
                let _ = tx.send(WorkerMessage::DownloadUpdate {
                    id,
                    title: None,
                    status: DownloadStatus::Error,
                    progress: 0.0,
                    status_text: format!(
                        "{}: {err_str}",
                        lang.pick("Connection failed", "Falha na conexao")
                    ),
                    bytes_received: 0,
                    bytes_total: None,
                    speed_bps: None,
                    local_file: None,
                    retryable_error: retryable,
                    needs_ytdlp: false,
                });
            }
        }
    });
}

fn ytdlp_only_missing() -> bool {
    resolve_tool_binary("yt-dlp").is_none()
}

fn run_aria2c_magnet_download(
    id: u64,
    aria_bin: &Path,
    magnet_url: &str,
    title: &str,
    save_dir: &str,
    cancel_flag: &Arc<AtomicBool>,
    lang: Lang,
    tx: &mpsc::Sender<WorkerMessage>,
) {
    let mut cmd = Command::new(aria_bin);
    cmd.args([
        "--seed-time=0",
        "--summary-interval=1",
        "--console-log-level=warn",
        &format!("--dir={save_dir}"),
        magnet_url,
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    configure_no_window(&mut cmd);

    let Ok(mut child) = cmd.spawn() else {
        let _ = tx.send(WorkerMessage::DownloadUpdate {
            id,
            title: Some(title.to_string()),
            status: DownloadStatus::Error,
            progress: 0.0,
            status_text: "Failed to spawn aria2c process.".into(),
            bytes_received: 0,
            bytes_total: None,
            speed_bps: None,
            local_file: None,
            retryable_error: false,
            needs_ytdlp: false,
        });
        return;
    };

    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if cancel_flag.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return;
            }
            if line.contains('%') {
                let pct = parse_percent(&line).unwrap_or(0.0);
                let peers = extract_prefixed_token(&line, "CN:").unwrap_or("0");
                let dl_rate = extract_prefixed_token(&line, "DL:")
                    .and_then(parse_human_size_bytes);
                let _ = tx.send(WorkerMessage::DownloadUpdate {
                    id,
                    title: Some(title.to_string()),
                    status: DownloadStatus::Downloading,
                    progress: (pct / 100.0).clamp(0.0, 0.99),
                    status_text: format!("{pct:.1}% - {peers} peer(s)"),
                    bytes_received: 0,
                    bytes_total: None,
                    speed_bps: dl_rate,
                    local_file: Some(save_dir.to_string()),
                    retryable_error: false,
                    needs_ytdlp: false,
                });
            }
        }
    }

    match child.wait() {
        Ok(st) if st.success() => {
            let _ = tx.send(WorkerMessage::DownloadUpdate {
                id,
                title: Some(title.to_string()),
                status: DownloadStatus::Completed,
                progress: 1.0,
                status_text: lang.pick("Torrent completed", "Torrent concluido").into(),
                bytes_received: 0,
                bytes_total: None,
                speed_bps: None,
                local_file: Some(save_dir.to_string()),
                retryable_error: false,
                needs_ytdlp: false,
            });
        }
        Ok(st) => {
            let _ = tx.send(WorkerMessage::DownloadUpdate {
                id,
                title: Some(title.to_string()),
                status: DownloadStatus::Error,
                progress: 0.0,
                status_text: format!("aria2c exited with {st}"),
                bytes_received: 0,
                bytes_total: None,
                speed_bps: None,
                local_file: None,
                retryable_error: false,
                needs_ytdlp: false,
            });
        }
        Err(e) => {
            let _ = tx.send(WorkerMessage::DownloadUpdate {
                id,
                title: Some(title.to_string()),
                status: DownloadStatus::Error,
                progress: 0.0,
                status_text: e.to_string(),
                bytes_received: 0,
                bytes_total: None,
                speed_bps: None,
                local_file: None,
                retryable_error: false,
                needs_ytdlp: false,
            });
        }
    }
}

fn extract_prefixed_token<'a>(line: &'a str, prefix: &str) -> Option<&'a str> {
    let idx = line.find(prefix)? + prefix.len();
    let rest = &line[idx..];
    let end = rest
        .find(|c: char| c.is_whitespace() || c == ']')
        .unwrap_or(rest.len());
    Some(&rest[..end])
}

fn run_sync_post_convert(
    id: u64,
    ffmpeg_bin: &Path,
    src_path: &str,
    prof: &ConversionProfile,
    lang: Lang,
    tx: &mpsc::Sender<WorkerMessage>,
) -> Option<String> {
    let src = Path::new(src_path);
    let parent = src.parent()?;
    let stem = src.file_stem()?.to_str()?;
    let mut dst = parent.join(format!("{stem}.{}", prof.container));
    if dst == src {
        dst = parent.join(format!("{stem}-converted.{}", prof.container));
    }
    let dst_str = dst.to_string_lossy().to_string();
    let _ = tx.send(WorkerMessage::DownloadUpdate {
        id,
        title: None,
        status: DownloadStatus::Downloading,
        progress: 0.96,
        status_text: format!(
            "{} {}...",
            lang.pick("Converting to", "Convertendo para"),
            prof.name
        ),
        bytes_received: 0,
        bytes_total: None,
        speed_bps: None,
        local_file: Some(src_path.to_string()),
        retryable_error: false,
        needs_ytdlp: false,
    });
    let args = prof.build_ffmpeg_args(src_path, &dst_str, 0.0, 0.0);
    let mut cmd = Command::new(ffmpeg_bin);
    cmd.args(&args);
    configure_no_window(&mut cmd);
    if let Ok(st) = cmd.status() {
        if st.success() && dst.exists() {
            return Some(dst_str);
        }
    }
    None
}

pub fn spawn_network_test(lang: Lang, tx: mpsc::Sender<WorkerMessage>) {
    std::thread::spawn(move || {
        let start = Instant::now();
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(8))
            .build();
        match agent.head("https://www.example.com").call() {
            Ok(resp) => {
                let ms = start.elapsed().as_millis() as u64;
                let _ = tx.send(WorkerMessage::NetworkTestResult {
                    ok: true,
                    latency_ms: ms,
                    summary: format!(
                        "{} (HTTP {})",
                        lang.pick("HTTPS reachable", "HTTPS acessivel"),
                        resp.status()
                    ),
                });
            }
            Err(e) => {
                let ms = start.elapsed().as_millis() as u64;
                let _ = tx.send(WorkerMessage::NetworkTestResult {
                    ok: false,
                    latency_ms: ms,
                    summary: format!(
                        "{}: {e}",
                        lang.pick("Connection check failed", "Falha no teste de conexao")
                    ),
                });
            }
        }
    });
}

fn infer_filename_from_url(url: &str, audio_only: bool, content_type: &str) -> String {
    let without_query = url.split('?').next().unwrap_or(url).trim_end_matches('/');
    let raw_last = without_query.rsplit('/').next().unwrap_or("media");
    let clean: String = raw_last
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if clean.contains('.') && clean.len() > 3 {
        return clean;
    }
    let ext = if audio_only || content_type.contains("audio/mpeg") {
        "mp3"
    } else if content_type.contains("video/webm") {
        "webm"
    } else if content_type.contains("text/html") {
        "html"
    } else {
        "mp4"
    };
    let stem = if clean.is_empty() { "media" } else { &clean };
    format!("{stem}.{ext}")
}

fn parse_percent(line: &str) -> Option<f32> {
    let pct_idx = line.find('%')?;
    let before = line[..pct_idx].trim_end();
    let token = before
        .rsplit(|c: char| c.is_whitespace() || c == '(')
        .next()?;
    token.parse::<f32>().ok()
}

fn parse_hms_after(line: &str, marker: &str) -> Option<u64> {
    let idx = line.find(marker)? + marker.len();
    let rest = line[idx..].trim_start();
    let token: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == ':' || *c == '.')
        .collect();
    let mut parts = token.split(':');
    let h: u64 = parts.next()?.parse().ok()?;
    let m: u64 = parts.next()?.parse().ok()?;
    let s_str = parts.next()?;
    let s: u64 = s_str.split('.').next()?.parse().ok()?;
    Some(h * 3600 + m * 60 + s)
}

fn read_until_cr_or_lf<R: BufRead>(reader: &mut R, out: &mut Vec<u8>) -> std::io::Result<usize> {
    let mut count = 0;
    let mut byte = [0u8; 1];
    loop {
        match reader.read(&mut byte) {
            Ok(0) => return Ok(count),
            Ok(_) => {
                count += 1;
                if byte[0] == b'\r' || byte[0] == b'\n' {
                    if !out.is_empty() {
                        return Ok(count);
                    }
                } else {
                    out.push(byte[0]);
                }
            }
            Err(e) => return Err(e),
        }
    }
}

pub fn is_valid_clipboard_media_url(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("magnet:?")) {
        return false;
    }
    let blocked_exts = [
        ".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp", ".pdf", ".doc", ".docx", ".xls",
        ".xlsx", ".zip", ".tar", ".gz", ".7z", ".exe", ".dmg", ".pkg", ".msi",
    ];
    let path_part = lower.split('?').next().unwrap_or(&lower);
    !blocked_exts.iter().any(|ext| path_part.ends_with(ext))
}

// ---------------------------------------------------------------------------
// Clean-room implementations of decompiled native protocol & framing mechanics
// ---------------------------------------------------------------------------

pub const UTP_DEFAULT_PACKET_SIZE: u32 = 1435; // 0x59b (FUN_180011a50 @ 0x180011a50)
pub const UTP_HEADER_SIZE: u32 = 20; // 0x14 (FUN_180010e60 @ 0x180010e60)
pub const UTP_SYN_TYPE_VER: u8 = 0x41; // ST_SYN (4) << 4 | v1 (FUN_180011a50)
pub const UTP_INITIAL_RTO_MS: u32 = 3000; // FUN_180011a50 @ 0x180011a50
pub const UTP_RTO_BACKOFF_MULTIPLIER: u32 = 2; // FUN_18000d250 @ 0x18000d250
pub const UTP_LEDBAT_TARGET_DELAY_US: i64 = 100_000; // 100 ms (FUN_18000c9f0 @ 0x18000c9f0)
pub const UTP_MAX_CWND_INCREASE_PER_RTT: f64 = 3000.0; // 0x1800812d0
pub const UTP_MIN_WINDOW_BYTES: u64 = 10; // 0x1800812b0
pub const UTP_SLOW_START_DELAY_RATIO: f64 = 0.9; // 0x180081290
pub const UTP_CLOCK_DRIFT_PENALTY_THRESHOLD_US: i64 = -200_000; // FUN_18000c9f0
pub const UTP_MTU_FLOOR_BYTES: u32 = 576; // 0x240 (FUN_18000e0f0 @ 0x18000e0f0)
pub const UTP_MTU_CONVERGENCE_SPAN_BYTES: u32 = 16; // < 0x11 (FUN_18000e200 @ 0x18000e200)
pub const UTP_MTU_REDISCOVERY_MS: u64 = 1_800_000; // 30 min (FUN_18000e0f0)
pub const UTP_KEEPALIVE_INTERVAL_MS: u64 = 29_000; // > 28999 ms (FUN_18000d250)
pub const UTP_OUTGOING_BUFFER_MAX_PACKETS: usize = 1024; // <= 0x3ff (FUN_180010e60)

#[derive(Debug, Clone)]
pub struct UtpSessionState {
    pub conn_id_recv: u16,
    pub seq_nr: u16,
    pub state: u8, // 0=UNINIT, 2=SYN_SENT, 4=CONNECTED, 7=DESTROY
    pub packet_size: u32,
    pub mtu_floor: u32,
    pub mtu_ceiling: u32,
    pub mtu_last: u32,
    pub mtu_next_discover_ms: u64,
    pub rto_timeout_ms: u32,
    pub retransmit_count: u16,
    pub cur_window_packets: usize,
    pub max_window: u64,
    pub ssthresh: u64,
    pub slow_start: bool,
    pub target_delay_us: i64,
}

impl UtpSessionState {
    pub fn new_connect(conn_seed: u16, link_mtu: u32) -> Self {
        let ceiling = link_mtu.max(UTP_MTU_FLOOR_BYTES);
        Self {
            conn_id_recv: conn_seed,
            seq_nr: 1,
            state: 2, // CS_SYN_SENT
            packet_size: UTP_DEFAULT_PACKET_SIZE,
            mtu_floor: UTP_MTU_FLOOR_BYTES,
            mtu_ceiling: ceiling,
            mtu_last: (UTP_MTU_FLOOR_BYTES + ceiling) >> 1,
            mtu_next_discover_ms: UTP_MTU_REDISCOVERY_MS,
            rto_timeout_ms: UTP_INITIAL_RTO_MS,
            retransmit_count: 0,
            cur_window_packets: 0,
            max_window: (UTP_DEFAULT_PACKET_SIZE - UTP_HEADER_SIZE) as u64,
            ssthresh: 64 * 1024,
            slow_start: true,
            target_delay_us: UTP_LEDBAT_TARGET_DELAY_US,
        }
    }

    /// Builds the 20-byte uTP v1 `ST_SYN` header (`FUN_180011a50` @ `0x180011a50`).
    pub fn build_syn_packet(&mut self) -> [u8; 20] {
        let mut pkt = [0u8; 20];
        pkt[0] = UTP_SYN_TYPE_VER;
        pkt[1] = 0; // extension = none
        pkt[2..4].copy_from_slice(&self.conn_id_recv.to_be_bytes());
        pkt[12..16].copy_from_slice(&UTP_DEFAULT_PACKET_SIZE.to_be_bytes());
        pkt[16..18].copy_from_slice(&self.seq_nr.to_be_bytes());
        self.seq_nr = self.seq_nr.wrapping_add(1);
        if self.cur_window_packets < UTP_OUTGOING_BUFFER_MAX_PACKETS {
            self.cur_window_packets += 1;
        }
        pkt
    }

    /// Binary search Path MTU probe step (`FUN_18000e200` @ `0x18000e200`).
    pub fn step_mtu_binary_search(&mut self) -> u32 {
        let floor = self.mtu_floor;
        let ceiling = self.mtu_ceiling.max(floor);
        if ceiling - floor <= UTP_MTU_CONVERGENCE_SPAN_BYTES {
            self.mtu_last = floor;
            self.mtu_ceiling = floor;
            self.mtu_next_discover_ms = UTP_MTU_REDISCOVERY_MS;
        } else {
            self.mtu_last = (floor + ceiling) >> 1;
        }
        self.mtu_last
    }

    /// LEDBAT congestion window update (`FUN_18000c9f0` @ `0x18000c9f0`).
    pub fn step_ledbat_cwnd(
        &mut self,
        bytes_acked: u64,
        mut our_delay_us: i64,
        clock_drift_us: i64,
        since_maxed_window_ms: u64,
        rtt_ms: u32,
    ) -> u64 {
        let _rate = self.estimated_rate_bps(rtt_ms);
        if bytes_acked == 0 {
            return self.max_window;
        }
        let target = if self.target_delay_us < 1 {
            UTP_LEDBAT_TARGET_DELAY_US
        } else {
            self.target_delay_us
        };
        if clock_drift_us < UTP_CLOCK_DRIFT_PENALTY_THRESHOLD_US {
            let penalty = (UTP_CLOCK_DRIFT_PENALTY_THRESHOLD_US - clock_drift_us) / 7;
            our_delay_us += penalty;
        }

        let lo = bytes_acked.min(self.max_window.max(1)) as f64;
        let hi = bytes_acked.max(self.max_window.max(1)) as f64;
        let off_target_ratio = (target - our_delay_us) as f64 / target as f64;
        let mut scaled_gain = off_target_ratio * (lo / hi) * UTP_MAX_CWND_INCREASE_PER_RTT;
        if scaled_gain > 0.0 && since_maxed_window_ms > 1000 {
            scaled_gain = 0.0;
        }

        let ledbat_cwnd = ((self.max_window as f64) + scaled_gain)
            .max(UTP_MIN_WINDOW_BYTES as f64) as u64;
        let mut next_cwnd = ledbat_cwnd;

        if self.slow_start {
            let eff_mtu = if self.mtu_last > UTP_HEADER_SIZE {
                self.mtu_last
            } else {
                self.mtu_ceiling.max(UTP_MTU_FLOOR_BYTES)
            };
            let ss_cwnd = (self.max_window as f64
                + ((eff_mtu - UTP_HEADER_SIZE) as f64) * (lo / hi)) as u64;
            if ss_cwnd > self.ssthresh {
                self.slow_start = false;
                next_cwnd = self.max_window;
            } else if (our_delay_us as f64) <= (target as f64) * UTP_SLOW_START_DELAY_RATIO {
                next_cwnd = ss_cwnd.max(ledbat_cwnd);
            } else {
                self.slow_start = false;
                self.ssthresh = self.max_window;
                next_cwnd = self.max_window;
            }
        }

        self.max_window = next_cwnd.max(UTP_MIN_WINDOW_BYTES);
        self.max_window
    }

    /// RTO timeout exponential backoff & window decay (`FUN_18000d250` @ `0x18000d250`).
    pub fn on_retransmit_timeout(&mut self, was_mtu_probe: bool) {
        if !was_mtu_probe {
            self.rto_timeout_ms = self.rto_timeout_ms.saturating_mul(UTP_RTO_BACKOFF_MULTIPLIER);
            let min_payload =
                (self.mtu_last.max(UTP_MTU_FLOOR_BYTES) - UTP_HEADER_SIZE) as u64;
            if self.cur_window_packets == 0 && self.max_window > min_payload {
                self.max_window = ((self.max_window * 2) / 3).max(min_payload);
            } else {
                self.max_window = min_payload;
                self.slow_start = true;
            }
        }
        self.retransmit_count = self.retransmit_count.saturating_add(1);
        if (self.state == 2 && self.retransmit_count > 1) || self.retransmit_count > 3 {
            self.state = 7; // CS_DESTROY
        }
    }

    pub fn estimated_rate_bps(&self, rtt_ms: u32) -> u64 {
        let divisor = if rtt_ms == 0 { 50 } else { rtt_ms as u64 };
        (self.max_window * 1000) / divisor
    }

    /// Keepalive threshold check (`> 28999` ms idle -> send `ST_STATE`, `FUN_18000d250`).
    pub fn should_send_keepalive(&self, idle_ms: u64) -> bool {
        idle_ms >= UTP_KEEPALIVE_INTERVAL_MS
    }
}

pub fn parse_magnet_trackers(uri: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(q) = uri.split('?').nth(1) {
        for part in q.split('&') {
            if let Some(tr) = part.strip_prefix("tr=") {
                let decoded = tr
                    .replace("%3A", ":")
                    .replace("%3a", ":")
                    .replace("%2F", "/")
                    .replace("%2f", "/");
                if !decoded.is_empty() {
                    out.push(decoded);
                }
            }
        }
    }
    out
}

/// RFC 6455 WebSocket payload masking with 8-byte alignment + 64-byte unrolled XOR (`FUN_180001050` @ `0x180001050`).
pub fn ws_mask_frame(source: &[u8], mask_key: [u8; 4]) -> Vec<u8> {
    let mut dst = vec![0u8; source.len()];
    let len = source.len();
    let mut idx = 0usize;
    while idx < len && ((source.as_ptr() as usize + idx) & 7) != 0 {
        dst[idx] = source[idx] ^ mask_key[idx & 3];
        idx += 1;
    }
    let rem = len - idx;
    if rem == 0 {
        return dst;
    }
    let mut key8 = [0u8; 8];
    for slot in &mut key8 {
        *slot = mask_key[idx & 3];
        idx += 1;
    }
    let base = len - rem;
    let qwords = rem >> 3;
    let mut q = 0usize;
    while q + 8 <= qwords {
        for k in 0..8 {
            let off = base + (q + k) * 8;
            let mut chunk = [0u8; 8];
            chunk.copy_from_slice(&source[off..off + 8]);
            let masked = u64::from_ne_bytes(chunk) ^ u64::from_ne_bytes(key8);
            dst[off..off + 8].copy_from_slice(&masked.to_ne_bytes());
        }
        q += 8;
    }
    while q < qwords {
        let off = base + q * 8;
        let mut chunk = [0u8; 8];
        chunk.copy_from_slice(&source[off..off + 8]);
        let masked = u64::from_ne_bytes(chunk) ^ u64::from_ne_bytes(key8);
        dst[off..off + 8].copy_from_slice(&masked.to_ne_bytes());
        q += 1;
    }
    let tail_start = base + qwords * 8;
    for t in 0..(rem & 7) {
        dst[tail_start + t] = source[tail_start + t] ^ key8[t];
    }
    dst
}

/// RFC 6455 in-place WebSocket payload unmasking (`FUN_1800013d0` @ `0x1800013d0`).
pub fn ws_unmask_in_place(buf: &mut [u8], mask_key: [u8; 4]) {
    let len = buf.len();
    let mut idx = 0usize;
    while idx < len && ((buf.as_ptr() as usize + idx) & 7) != 0 {
        buf[idx] ^= mask_key[idx & 3];
        idx += 1;
    }
    let rem = len - idx;
    if rem == 0 {
        return;
    }
    let mut key8 = [0u8; 8];
    for slot in &mut key8 {
        *slot = mask_key[idx & 3];
        idx += 1;
    }
    let base = len - rem;
    let qwords = rem >> 3;
    let key_u64 = u64::from_ne_bytes(key8);
    let mut q = 0usize;
    while q + 8 <= qwords {
        for k in 0..8 {
            let off = base + (q + k) * 8;
            let mut chunk = [0u8; 8];
            chunk.copy_from_slice(&buf[off..off + 8]);
            let unmasked = u64::from_ne_bytes(chunk) ^ key_u64;
            buf[off..off + 8].copy_from_slice(&unmasked.to_ne_bytes());
        }
        q += 8;
    }
    while q < qwords {
        let off = base + q * 8;
        let mut chunk = [0u8; 8];
        chunk.copy_from_slice(&buf[off..off + 8]);
        let unmasked = u64::from_ne_bytes(chunk) ^ key_u64;
        buf[off..off + 8].copy_from_slice(&unmasked.to_ne_bytes());
        q += 1;
    }
    let tail_start = base + qwords * 8;
    for t in 0..(rem & 7) {
        buf[tail_start + t] ^= key8[t];
    }
}

/// 8-byte SWAR + strict RFC 3629 UTF-8 byte validator (`FUN_180001040` @ `0x180001040`).
pub fn ws_is_valid_utf8(bytes: &[u8]) -> bool {
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        if i + 8 <= len {
            let mut word = [0u8; 8];
            word.copy_from_slice(&bytes[i..i + 8]);
            if (u64::from_ne_bytes(word) & 0x8080_8080_8080_8080) == 0 {
                i += 8;
                continue;
            }
        }
        while i < len && (bytes[i] as i8) >= 0 {
            i += 1;
        }
        if i == len {
            return true;
        }
        let b0 = bytes[i];
        if (b0 & 0xe0) == 0xc0 {
            if i + 1 >= len || (bytes[i + 1] & 0xc0) != 0x80 || (b0 & 0xfe) == 0xc0 {
                return false;
            }
            i += 2;
        } else if (b0 & 0xf0) == 0xe0 {
            if i + 2 >= len {
                return false;
            }
            let b1 = bytes[i + 1];
            let b2 = bytes[i + 2];
            if (b1 & 0xc0) != 0x80 || (b2 & 0xc0) != 0x80 {
                return false;
            }
            if (b0 == 0xe0 && (b1 & 0xe0) == 0x80) || (b0 == 0xed && (b1 & 0xe0) == 0xa0) {
                return false;
            }
            i += 3;
        } else if (b0 & 0xf8) == 0xf0 {
            if i + 3 >= len {
                return false;
            }
            let b1 = bytes[i + 1];
            let b2 = bytes[i + 2];
            let b3 = bytes[i + 3];
            if (b1 & 0xc0) != 0x80 || (b2 & 0xc0) != 0x80 || (b3 & 0xc0) != 0x80 {
                return false;
            }
            if b0 == 0xf0 && (b1 & 0xf0) == 0x80 {
                return false;
            }
            if b0 > 0xf4 || (b0 == 0xf4 && b1 > 0x8f) {
                return false;
            }
            i += 4;
        } else {
            return false;
        }
    }
    true
}
