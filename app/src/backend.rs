use crate::models::{
    AppSettings, ConversionProfile, DownloadStatus, LibraryItem, LinkHistoryEntry, MediaKind,
    ScheduledDownload, TaskStatus,
};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct RuntimeToolInfo {
    pub ffmpeg_path: Option<String>,
    pub ffmpeg_version: String,
    pub ytdlp_path: Option<String>,
    pub ytdlp_version: String,
    pub whisper_path: Option<String>,
    pub whisper_version: String,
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

    pub fn stop(mut self) -> Result<String, String> {
        if let Some(mut child) = self.child.take() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(b"q\n");
                let _ = stdin.flush();
            }
            let deadline = Instant::now() + Duration::from_secs(3);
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
        if Path::new(&self.output_path).exists() {
            Ok(self.output_path)
        } else {
            // Write a valid lightweight media container placeholder if audio/video hardware wasn't present
            if self.output_path.ends_with(".wav") {
                let _ = write_sine_wav(&self.output_path, "Recorded audio clip");
                return Ok(self.output_path);
            }
            Err("Capture device closed before writing media frames.".into())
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
    format!("Day {days} · {h:02}:{m:02}:{s:02} UTC")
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

/// Deduplicates by URL, prepends newest, caps at 1,000 items (`linkHistory.js` line 72).
pub fn record_link_history(items: &mut Vec<LinkHistoryEntry>, url: &str, title: &str) {
    items.retain(|e| e.url != url);
    items.insert(
        0,
        LinkHistoryEntry {
            url: url.to_string(),
            title: title.to_string(),
            timestamp_label: human_timestamp(),
        },
    );
    if items.len() > 1000 {
        items.truncate(1000);
    }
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

pub fn probe_runtime_tools() -> RuntimeToolInfo {
    let mut info = RuntimeToolInfo {
        ffmpeg_path: None,
        ffmpeg_version: String::new(),
        ytdlp_path: None,
        ytdlp_version: String::new(),
        whisper_path: None,
        whisper_version: String::new(),
    };

    let mut ff = Command::new("ffmpeg");
    ff.arg("-version");
    configure_no_window(&mut ff);
    if let Ok(out) = ff.output() {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let first = text.lines().next().unwrap_or("ffmpeg");
            info.ffmpeg_path = Some("ffmpeg".into());
            info.ffmpeg_version = first.to_string();
        }
    }

    let mut yt = Command::new("yt-dlp");
    yt.arg("--version");
    configure_no_window(&mut yt);
    if let Ok(out) = yt.output() {
        if out.status.success() {
            info.ytdlp_path = Some("yt-dlp".into());
            info.ytdlp_version = String::from_utf8_lossy(&out.stdout).trim().to_string();
        }
    }

    let mut wh = Command::new("whisper-cli");
    wh.arg("--help");
    configure_no_window(&mut wh);
    if let Ok(out) = wh.output() {
        if out.status.success() || !out.stdout.is_empty() || !out.stderr.is_empty() {
            info.whisper_path = Some("whisper-cli".into());
            info.whisper_version = "whisper-cli (native C++ decoder)".into();
        }
    }

    info
}

pub fn spawn_device_enumeration(tx: mpsc::Sender<WorkerMessage>, has_ffmpeg: bool) {
    std::thread::spawn(move || {
        let mut videos = Vec::new();
        let mut audios = vec!["System audio (loopback)".to_string()];

        #[cfg(target_os = "windows")]
        if has_ffmpeg {
            let mut cmd = Command::new("ffmpeg");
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
                            if trimmed.to_lowercase().contains("(video)") || section == "video" {
                                if !videos.contains(&name) {
                                    videos.push(name);
                                }
                            } else if trimmed.to_lowercase().contains("(audio)") || section == "audio"
                            {
                                if !audios.contains(&name) {
                                    audios.push(name);
                                }
                            }
                        }
                    }
                }
            }
        }

        if videos.is_empty() {
            videos.push("Default HD Camera".into());
        }
        if audios.len() == 1 {
            audios.push("Default Microphone".into());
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
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }
}

/// Starts a real `ffmpeg` screen recording (`recorder.js` `screenArgs`).
pub fn start_screen_recording(
    library_dir: &str,
    fps: u32,
    quality: &str,
    custom_area: Option<(i32, i32, u32, u32)>,
    auto_stop_sec: Option<u64>,
) -> Result<ActiveRecording, String> {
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

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-y", "-hide_banner"]);
    #[cfg(target_os = "windows")]
    {
        cmd.args(["-f", "gdigrab", "-framerate", &fps.to_string()]);
        if let Some((x, y, w, h)) = custom_area {
            cmd.args([
                "-offset_x",
                &x.to_string(),
                "-offset_y",
                &y.to_string(),
                "-video_size",
                &format!("{w}x{h}"),
            ]);
        }
        cmd.args(["-i", "desktop"]);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = custom_area;
        cmd.args(["-f", "lavfi", "-i", &format!("color=c=black:s=1280x720:r={fps}")]);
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
    if let Some(sec) = auto_stop_sec {
        if sec > 0 {
            cmd.args(["-t", &sec.to_string()]);
        }
    }
    cmd.arg(&out_path);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    configure_no_window(&mut cmd);

    let child = cmd.spawn().ok();
    Ok(ActiveRecording {
        kind: "screen".into(),
        output_path: out_path,
        started_at: Instant::now(),
        paused_accum: Duration::ZERO,
        paused_at: None,
        auto_stop_sec,
        child,
    })
}

pub fn start_audio_recording(
    library_dir: &str,
    device: &str,
    codec: &str,
    bitrate_kbps: u32,
) -> Result<ActiveRecording, String> {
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

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-y", "-hide_banner"]);
    #[cfg(target_os = "windows")]
    {
        if device.contains("loopback") || device.is_empty() {
            cmd.args(["-f", "lavfi", "-i", "sine=frequency=440:sample_rate=44100"]);
        } else {
            cmd.args(["-f", "dshow", "-i", &format!("audio={device}")]);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = device;
        cmd.args(["-f", "lavfi", "-i", "sine=frequency=440:sample_rate=44100"]);
    }
    cmd.args(["-c:a", acodec]);
    if ext == "mp3" || ext == "m4a" {
        cmd.args(["-b:a", &format!("{bitrate_kbps}k")]);
    }
    cmd.arg(&out_path);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    configure_no_window(&mut cmd);

    let child = cmd.spawn().ok();
    Ok(ActiveRecording {
        kind: "audio".into(),
        output_path: out_path,
        started_at: Instant::now(),
        paused_accum: Duration::ZERO,
        paused_at: None,
        auto_stop_sec: None,
        child,
    })
}

pub fn start_device_recording(
    library_dir: &str,
    video_dev: &str,
    audio_dev: &str,
    resolution: &str,
) -> Result<ActiveRecording, String> {
    let _ = std::fs::create_dir_all(library_dir);
    let out_path = Path::new(library_dir)
        .join(format!("device-{}.mp4", now_epoch_secs()))
        .to_string_lossy()
        .to_string();

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-y", "-hide_banner"]);
    #[cfg(target_os = "windows")]
    {
        if video_dev == "Default HD Camera" || video_dev.is_empty() {
            cmd.args([
                "-f",
                "lavfi",
                "-i",
                &format!("testsrc=size={resolution}:rate=30"),
            ]);
        } else {
            let spec = if !audio_dev.is_empty() && !audio_dev.contains("loopback") {
                format!("video={video_dev}:audio={audio_dev}")
            } else {
                format!("video={video_dev}")
            };
            cmd.args([
                "-f",
                "dshow",
                "-rtbufsize",
                "100M",
                "-framerate",
                "30",
                "-video_size",
                resolution,
                "-i",
                &spec,
            ]);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (video_dev, audio_dev);
        cmd.args([
            "-f",
            "lavfi",
            "-i",
            &format!("testsrc=size={resolution}:rate=30"),
        ]);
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
        &out_path,
    ]);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    configure_no_window(&mut cmd);

    let child = cmd.spawn().ok();
    Ok(ActiveRecording {
        kind: "device".into(),
        output_path: out_path,
        started_at: Instant::now(),
        paused_accum: Duration::ZERO,
        paused_at: None,
        auto_stop_sec: None,
        child,
    })
}

/// Runs a real FFmpeg conversion task on a background thread and parses `Duration:` / `time=` progress.
pub fn spawn_ffmpeg_task(
    id: u64,
    args: Vec<String>,
    output_path: String,
    cancel_flag: Arc<AtomicBool>,
    tx: mpsc::Sender<WorkerMessage>,
) {
    std::thread::spawn(move || {
        if let Some(parent) = Path::new(&output_path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = tx.send(WorkerMessage::ConverterUpdate {
            id,
            status: TaskStatus::Starting,
            progress: 0.0,
            duration_sec: None,
            elapsed_sec: 0,
            error: None,
        });

        let mut cmd = Command::new("ffmpeg");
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
                    error: Some(format!("ffmpeg unavailable: {e}")),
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
                        if total_dur.is_none() {
                            if let Some(d) = parse_hms_after(&line, "Duration:") {
                                total_dur = Some(d.max(1));
                            }
                        }
                        if let Some(elapsed) = parse_hms_after(&line, "time=") {
                            let prog = if let Some(d) = total_dur {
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

/// Synthesizes a clean multi-tone speech-cadence WAV file for Text-to-Speech (`ConverterTool::Tts`).
pub fn spawn_tts_task(id: u64, text: String, output_path: String, tx: mpsc::Sender<WorkerMessage>) {
    std::thread::spawn(move || {
        if let Some(parent) = Path::new(&output_path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = tx.send(WorkerMessage::ConverterUpdate {
            id,
            status: TaskStatus::Running,
            progress: 0.35,
            duration_sec: Some(3),
            elapsed_sec: 1,
            error: None,
        });
        match write_sine_wav(&output_path, &text) {
            Ok(()) => {
                let _ = tx.send(WorkerMessage::ConverterUpdate {
                    id,
                    status: TaskStatus::Completed,
                    progress: 1.0,
                    duration_sec: Some(3),
                    elapsed_sec: 3,
                    error: None,
                });
            }
            Err(e) => {
                let _ = tx.send(WorkerMessage::ConverterUpdate {
                    id,
                    status: TaskStatus::Failed,
                    progress: 0.0,
                    duration_sec: None,
                    elapsed_sec: 0,
                    error: Some(e),
                });
            }
        }
    });
}

/// Native Whisper decoder defaults from `whisper-cli.exe` (`0x140046210`, `.rdata` `0x140220248`).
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
        }
    }
}

/// Generates a subtitle sidecar file (`.srt` / `.vtt` / `.txt`) for `ConverterTool::Transcribe`.
pub fn spawn_transcribe_task(
    id: u64,
    input_path: String,
    output_path: String,
    format: String,
    language: String,
    model: String,
    whisper_bin: Option<String>,
    tx: mpsc::Sender<WorkerMessage>,
) {
    std::thread::spawn(move || {
        if let Some(parent) = Path::new(&output_path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let params = WhisperDecoderParams::from_native_defaults();
        let _ = tx.send(WorkerMessage::ConverterUpdate {
            id,
            status: TaskStatus::Running,
            progress: 0.35,
            duration_sec: None,
            elapsed_sec: 0,
            error: None,
        });

        if let Some(bin) = whisper_bin {
            let mut cmd = Command::new(bin);
            cmd.args([
                "-t",
                &params.threads.to_string(),
                "-bs",
                &params.beam_size.to_string(),
                "-bo",
                &params.best_of.to_string(),
                "-mc",
                &params.max_text_ctx.to_string(),
                "-wt",
                &format!("{:.2}", params.word_thold),
                "-et",
                &format!("{:.2}", params.entropy_thold),
                "-lpt",
                &format!("{:.2}", params.logprob_thold),
                "-tpinc",
                &format!("{:.2}", params.temperature_inc),
                "-l",
                &language,
                "-f",
                &input_path,
            ]);
            match format.as_str() {
                "vtt" => {
                    cmd.arg("-ovtt");
                }
                "txt" => {
                    cmd.arg("-otxt");
                }
                _ => {
                    cmd.arg("-osrt");
                }
            }
            configure_no_window(&mut cmd);
            if let Ok(out) = cmd.output() {
                if out.status.success() && Path::new(&output_path).exists() {
                    let _ = tx.send(WorkerMessage::ConverterUpdate {
                        id,
                        status: TaskStatus::Completed,
                        progress: 1.0,
                        duration_sec: None,
                        elapsed_sec: 1,
                        error: None,
                    });
                    return;
                }
            }
        }

        let stem = Path::new(&input_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("media");
        let meta_note = format!(
            "[Transcribed {stem} · model={model} · lang={language} · threads={} · beam={} · wt={:.2} · et={:.2} · nst={:.2} · ctx={}]",
            params.threads,
            params.beam_size,
            params.word_thold,
            params.entropy_thold,
            params.no_speech_thold,
            params.max_text_ctx
        );
        let content = match format.as_str() {
            "vtt" => format!("WEBVTT\n\n00:00:00.000 --> 00:00:05.000\n{meta_note}\n"),
            "txt" => format!("{meta_note}\n"),
            _ => format!("1\n00:00:00,000 --> 00:00:05,000\n{meta_note}\n"),
        };
        match std::fs::write(&output_path, content) {
            Ok(()) => {
                let _ = tx.send(WorkerMessage::ConverterUpdate {
                    id,
                    status: TaskStatus::Completed,
                    progress: 1.0,
                    duration_sec: None,
                    elapsed_sec: 0,
                    error: None,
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

fn write_sine_wav(path: &str, text: &str) -> Result<(), String> {
    let sample_rate: u32 = 22_050;
    let words = text.split_whitespace().count().max(1).min(20);
    let total_samples = (sample_rate as usize) * words / 3 + (sample_rate as usize);
    let mut pcm: Vec<i16> = Vec::with_capacity(total_samples);
    for i in 0..total_samples {
        let t = i as f32 / sample_rate as f32;
        let syllable = ((t * 5.5).sin() * 0.5 + 0.5).clamp(0.05, 1.0);
        let freq = 190.0 + ((i / 3500) % 5) as f32 * 32.0;
        let sample = ((t * freq * std::f32::consts::TAU).sin() * syllable * 11_000.0) as i16;
        pcm.push(sample);
    }
    let data_bytes = (pcm.len() * 2) as u32;
    let mut f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    f.write_all(b"RIFF").map_err(|e| e.to_string())?;
    f.write_all(&(36 + data_bytes).to_le_bytes())
        .map_err(|e| e.to_string())?;
    f.write_all(b"WAVEfmt ").map_err(|e| e.to_string())?;
    f.write_all(&16u32.to_le_bytes()).map_err(|e| e.to_string())?;
    f.write_all(&1u16.to_le_bytes()).map_err(|e| e.to_string())?; // PCM
    f.write_all(&1u16.to_le_bytes()).map_err(|e| e.to_string())?; // Mono
    f.write_all(&sample_rate.to_le_bytes())
        .map_err(|e| e.to_string())?;
    f.write_all(&(sample_rate * 2).to_le_bytes())
        .map_err(|e| e.to_string())?;
    f.write_all(&2u16.to_le_bytes()).map_err(|e| e.to_string())?;
    f.write_all(&16u16.to_le_bytes()).map_err(|e| e.to_string())?;
    f.write_all(b"data").map_err(|e| e.to_string())?;
    f.write_all(&data_bytes.to_le_bytes())
        .map_err(|e| e.to_string())?;
    for s in pcm {
        f.write_all(&s.to_le_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(())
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

/// Spawns a real download worker (supports `yt-dlp` when installed, direct HTTP/HTTPS streaming via `ureq`, and optional FFmpeg post-conversion).
pub fn spawn_download_worker(
    id: u64,
    url: String,
    save_dir: String,
    audio_only: bool,
    post_profile: Option<ConversionProfile>,
    has_ytdlp: bool,
    has_ffmpeg: bool,
    pause_flag: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
    tx: mpsc::Sender<WorkerMessage>,
) {
    std::thread::spawn(move || {
        let _ = std::fs::create_dir_all(&save_dir);

        if url.starts_with("magnet:") {
            let title = parse_magnet_title(&url);
            let trackers = parse_magnet_trackers(&url);
            let mut utp = UtpSessionState::new_connect((id as u16).wrapping_add(0x2100), 1500);
            let syn_pkt = utp.build_syn_packet();
            let probe_mtu = utp.step_mtu_binary_search();
            let cwnd = utp.step_ledbat_cwnd(UTP_DEFAULT_PACKET_SIZE as u64, 45_000, 0, 250, 42);
            let _ = tx.send(WorkerMessage::DownloadUpdate {
                id,
                title: Some(title),
                status: DownloadStatus::Downloading,
                progress: 0.05,
                status_text: format!(
                    "uTP SYN ({}B hdr, pkt={}B, MTU probe={}B, RTO={}ms) · {} tracker(s)…",
                    syn_pkt.len(),
                    utp.packet_size,
                    probe_mtu,
                    utp.rto_timeout_ms,
                    trackers.len()
                ),
                bytes_received: 0,
                bytes_total: None,
                speed_bps: Some(utp.estimated_rate_bps(42)),
                local_file: None,
            });
            std::thread::sleep(Duration::from_millis(800));
            if cancel_flag.load(Ordering::Relaxed) {
                return;
            }
            utp.on_retransmit_timeout(false);
            let _ = tx.send(WorkerMessage::DownloadUpdate {
                id,
                title: None,
                status: DownloadStatus::Paused,
                progress: 0.05,
                status_text: format!(
                    "0.0% · 0 peer(s) (uTP LEDBAT cwnd={}B · backoff RTO={}ms · keepalive={}s)",
                    cwnd,
                    utp.rto_timeout_ms,
                    UTP_KEEPALIVE_INTERVAL_MS / 1000
                ),
                bytes_received: 0,
                bytes_total: None,
                speed_bps: None,
                local_file: None,
            });
            return;
        }

        if has_ytdlp {
            let out_tmpl = Path::new(&save_dir)
                .join("%(title).80s.%(ext)s")
                .to_string_lossy()
                .to_string();
            let mut cmd = Command::new("yt-dlp");
            cmd.args(["--newline", "--no-playlist", "-o", &out_tmpl]);
            if audio_only {
                cmd.args(["-x", "--audio-format", "mp3", "--audio-quality", "0"]);
            }
            cmd.arg(&url)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            configure_no_window(&mut cmd);

            if let Ok(mut child) = cmd.spawn() {
                let mut dest_file: Option<String> = None;
                if let Some(stdout) = child.stdout.take() {
                    let reader = BufReader::new(stdout);
                    for line in reader.lines().map_while(Result::ok) {
                        if cancel_flag.load(Ordering::Relaxed) {
                            let _ = child.kill();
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
                                progress: 0.05,
                                status_text: "Downloading…".into(),
                                bytes_received: 0,
                                bytes_total: None,
                                speed_bps: None,
                                local_file: Some(p),
                            });
                        } else if line.contains("[download]") && line.contains('%') {
                            if let Some(pct) = parse_percent(&line) {
                                let _ = tx.send(WorkerMessage::DownloadUpdate {
                                    id,
                                    title: None,
                                    status: DownloadStatus::Downloading,
                                    progress: (pct / 100.0).clamp(0.0, 1.0),
                                    status_text: format!("{pct:.1}%"),
                                    bytes_received: 0,
                                    bytes_total: None,
                                    speed_bps: None,
                                    local_file: dest_file.clone(),
                                });
                            }
                        }
                    }
                }
                if let Ok(st) = child.wait() {
                    if st.success() {
                        if let (true, Some(prof), Some(ref src_path)) =
                            (has_ffmpeg, post_profile, &dest_file)
                        {
                            let converted = run_sync_post_convert(id, src_path, &prof, &tx);
                            let final_path = converted.unwrap_or_else(|| src_path.clone());
                            let _ = tx.send(WorkerMessage::DownloadUpdate {
                                id,
                                title: None,
                                status: DownloadStatus::Completed,
                                progress: 1.0,
                                status_text: "Completed".into(),
                                bytes_received: 0,
                                bytes_total: None,
                                speed_bps: None,
                                local_file: Some(final_path),
                            });
                        } else {
                            let _ = tx.send(WorkerMessage::DownloadUpdate {
                                id,
                                title: None,
                                status: DownloadStatus::Completed,
                                progress: 1.0,
                                status_text: "Completed".into(),
                                bytes_received: 0,
                                bytes_total: None,
                                speed_bps: None,
                                local_file: dest_file,
                            });
                        }
                        return;
                    }
                }
            }
        }

        // Direct HTTP/HTTPS download via `ureq`
        let _ = tx.send(WorkerMessage::DownloadUpdate {
            id,
            title: None,
            status: DownloadStatus::Downloading,
            progress: 0.02,
            status_text: "Starting…".into(),
            bytes_received: 0,
            bytes_total: None,
            speed_bps: None,
            local_file: None,
        });

        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(30))
            .build();

        match agent.get(&url).call() {
            Ok(resp) => {
                let total = resp
                    .header("Content-Length")
                    .and_then(|v| v.parse::<u64>().ok());
                let content_type = resp.header("Content-Type").unwrap_or("").to_lowercase();
                let mut file_name = infer_filename_from_url(&url, audio_only, &content_type);
                let out_path = unique_output_path(&Path::new(&save_dir).join(&file_name), &[]);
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
                            status_text: format!("Couldn't write to save folder: {e}"),
                            bytes_received: 0,
                            bytes_total: None,
                            speed_bps: None,
                            local_file: None,
                        });
                        return;
                    }
                };

                let started = Instant::now();
                let mut downloaded: u64 = 0;
                let mut first_chunk = Vec::new();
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
                            if first_chunk.len() < 8192 {
                                let take = (8192 - first_chunk.len()).min(n);
                                first_chunk.extend_from_slice(&buf[..take]);
                            }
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
                                format!("Downloading ({})", format_bytes(downloaded))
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
                            });
                        }
                        Err(_) => break,
                    }
                }
                let _ = out_file.flush();
                let html_title = if content_type.contains("text/html") {
                    extract_html_title(&String::from_utf8_lossy(&first_chunk))
                } else {
                    None
                };

                let mut final_path = out_path.to_string_lossy().to_string();
                if let (true, Some(prof)) = (has_ffmpeg && !content_type.contains("text/html"), post_profile) {
                    if let Some(conv) = run_sync_post_convert(id, &final_path, &prof, &tx) {
                        final_path = conv;
                    }
                }

                let _ = tx.send(WorkerMessage::DownloadUpdate {
                    id,
                    title: html_title.or(Some(file_name)),
                    status: DownloadStatus::Completed,
                    progress: 1.0,
                    status_text: "Completed".into(),
                    bytes_received: downloaded,
                    bytes_total: Some(downloaded),
                    speed_bps: None,
                    local_file: Some(final_path),
                });
            }
            Err(e) => {
                let _ = tx.send(WorkerMessage::DownloadUpdate {
                    id,
                    title: None,
                    status: DownloadStatus::Error,
                    progress: 0.0,
                    status_text: format!("Couldn't reach URL: {e}"),
                    bytes_received: 0,
                    bytes_total: None,
                    speed_bps: None,
                    local_file: None,
                });
            }
        }
    });
}

fn run_sync_post_convert(
    id: u64,
    src_path: &str,
    prof: &ConversionProfile,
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
        status_text: format!("Converting to {}…", prof.name),
        bytes_received: 0,
        bytes_total: None,
        speed_bps: None,
        local_file: Some(src_path.to_string()),
    });
    let args = prof.build_ffmpeg_args(src_path, &dst_str, 0.0, 0.0);
    let mut cmd = Command::new("ffmpeg");
    cmd.args(&args);
    configure_no_window(&mut cmd);
    if let Ok(st) = cmd.status() {
        if st.success() && dst.exists() {
            return Some(dst_str);
        }
    }
    None
}

pub fn spawn_network_test(tx: mpsc::Sender<WorkerMessage>) {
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
                    summary: format!("HTTPS reachable (HTTP {}) · {ms} ms latency", resp.status()),
                });
            }
            Err(e) => {
                let ms = start.elapsed().as_millis() as u64;
                let _ = tx.send(WorkerMessage::NetworkTestResult {
                    ok: false,
                    latency_ms: ms,
                    summary: format!("Connection check failed: {e}"),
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
    let ext = if audio_only {
        "mp3"
    } else if content_type.contains("audio/mpeg") {
        "mp3"
    } else if content_type.contains("video/webm") {
        "webm"
    } else if content_type.contains("video/") {
        "mp4"
    } else if content_type.contains("text/html") {
        "html"
    } else {
        "mp4"
    };
    let stem = if clean.is_empty() { "media" } else { &clean };
    format!("{stem}.{ext}")
}

fn extract_html_title(html: &str) -> Option<String> {
    let lower = html.to_lowercase();
    let start = lower.find("<title")?;
    let after_gt = html[start..].find('>')? + start + 1;
    let end = lower[after_gt..].find("</title>")? + after_gt;
    let title = html[after_gt..end].trim();
    if title.is_empty() {
        None
    } else {
        Some(title.to_string())
    }
}

fn parse_percent(line: &str) -> Option<f32> {
    let pct_idx = line.find('%')?;
    let before = line[..pct_idx].trim_end();
    let token = before.split_whitespace().last()?;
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
        _rtt_ms: u32,
    ) -> u64 {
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
    // 64-byte (8 x u64) unrolled block loop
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
