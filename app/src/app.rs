use crate::backend::{
    self, ActiveRecording, DownloadWorkerConfig, RuntimeToolInfo, WorkerMessage,
};
use crate::i18n::Lang;
use crate::icons::{self, Icon};
use crate::models::{
    builtin_profiles, AppModule, AppSettings, ConversionProfile, ConverterTask, ConverterTool,
    DownloadFilter, DownloadItem, DownloadQuality, DownloadStatus, LibraryItem, LinkHistoryEntry,
    ModalKind, ScheduledDownload, SettingsTab, TaskStatus,
};
use crate::theme::{self, AccentTheme, Palette};
use egui::{Color32, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, Vec2};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

pub struct DownloadFlags {
    pub pause: Arc<AtomicBool>,
    pub cancel: Arc<AtomicBool>,
}

pub struct MediaCatcherApp {
    // Screenshot automation
    pub screenshot_target: Option<PathBuf>,
    pub frame_count: u32,
    pub screenshot_requested: bool,

    // Navigation & shell state
    pub current_module: AppModule,
    pub nav_history: Vec<AppModule>,
    pub nav_index: usize,
    pub is_drawer_open: bool,
    pub is_overflow_open: bool,
    pub active_modal: Option<ModalKind>,
    pub toast_message: Option<(String, Instant)>,

    // Settings & profiles
    pub settings: AppSettings,
    pub profiles: Vec<ConversionProfile>,
    pub settings_tab: SettingsTab,

    // Runtime tools, 1-click installers & background channels
    pub runtime_tools: RuntimeToolInfo,
    pub ytdlp_installing: bool,
    pub ytdlp_install_progress: f32,
    pub ytdlp_install_status: String,
    pub whisper_downloading_model: Option<String>,
    pub whisper_download_progress: f32,
    pub whisper_download_status: String,
    pub worker_tx: mpsc::Sender<WorkerMessage>,
    pub worker_rx: mpsc::Receiver<WorkerMessage>,
    pub next_id: u64,

    // Downloader state
    pub url_input: String,
    pub selected_profile_idx: usize, // 0 = Original file (No Conversion), 1..=N = profiles[idx-1]
    pub is_dl_options_open: bool,
    pub is_dl_split_open: bool,
    pub dl_search_query: String,
    pub dl_filter: DownloadFilter,
    pub downloads: Vec<DownloadItem>,
    pub dl_flags: HashMap<u64, DownloadFlags>,

    // Clipboard monitor state (1800ms poll, 40-entry dedup ring)
    pub last_clipboard_poll: Instant,
    pub last_clipboard_text: String,
    pub seen_clipboard_urls: VecDeque<String>,

    // Scheduler state (15000ms tick)
    pub scheduled_items: Vec<ScheduledDownload>,
    pub last_scheduler_tick: Instant,
    pub sched_url_input: String,
    pub sched_delay_minutes: u32,
    pub sched_recurrence: String,
    pub sched_audio_only: bool,

    // Batch downloads dialog state
    pub batch_text_input: String,
    pub batch_audio_only: bool,

    // Library state
    pub library_items: Vec<LibraryItem>,
    pub library_search: String,
    pub library_kind_filter: String, // "all" | "video" | "audio" | "image"

    // Link history
    pub link_history: Vec<LinkHistoryEntry>,
    pub history_search: String,

    // Video Converter state (11 tools)
    pub active_converter_tool: ConverterTool,
    pub converter_tasks: Vec<ConverterTask>,
    pub converter_cancels: HashMap<u64, Arc<AtomicBool>>,
    pub queue_expanded: bool,
    pub conv_input_file: String,
    pub conv_second_file: String,
    pub conv_join_files: Vec<String>,
    pub conv_profile_idx: usize,
    pub conv_clip_start_sec: f64,
    pub conv_clip_dur_sec: f64,
    pub conv_mp3_bitrate: u32,
    pub conv_mp3_normalize: bool,
    pub conv_mp3_tags: bool,
    pub conv_short_aspect: String, // "9:16" | "1:1" | "4:5"
    pub conv_split_start: String,
    pub conv_split_end: String,
    pub conv_resize_preset: String,
    pub conv_chroma_hex: String,
    pub conv_chroma_similarity: f32,
    pub conv_audio_mode: String, // "replace" | "mix"
    pub conv_meme_top: String,
    pub conv_meme_bottom: String,
    pub conv_trans_format: String,
    pub conv_trans_lang: String,
    pub conv_tts_text: String,
    pub conv_tts_voice: String,
    pub conv_tts_format: String, // "wav" | "mp3"
    pub conv_tts_speaker: u32,

    // Screen Recorder, Audio Capture & Device Capture state
    pub active_recording: Option<ActiveRecording>,
    pub video_devices: Vec<String>,
    pub audio_devices: Vec<String>,
    pub sr_mode: String, // "full" | "window" | "area"
    pub sr_area_x: i32,
    pub sr_area_y: i32,
    pub sr_area_w: u32,
    pub sr_area_h: u32,
    pub sr_quality: String, // "high" | "medium" | "low"
    pub sr_fps: u32,
    pub sr_audio_source: String, // "none" | "system" | "mic" | "both"
    pub sr_auto_stop: bool,
    pub sr_auto_stop_minutes: u32,
    pub sr_recent: Vec<LibraryItem>,

    pub ac_selected_device: String,
    pub ac_codec: String, // "mp3" | "aac" | "wav" | "flac"
    pub ac_bitrate: u32,
    pub ac_recent: Vec<LibraryItem>,

    pub dc_video_device: String,
    pub dc_audio_device: String,
    pub dc_resolution: String,
    pub dc_recent: Vec<LibraryItem>,

    // Diagnostics & network test
    pub net_test_status: String,
    pub net_test_running: bool,
    pub allow_immediate_close: bool,
}

impl MediaCatcherApp {
    pub fn new(cc: &eframe::CreationContext<'_>, screenshot_target: Option<PathBuf>) -> Self {
        let settings = if screenshot_target.is_some() {
            let mut s = AppSettings::default();
            s.language = "en".into();
            s.default_save_path = "~/Videos/MediaCatcher".into();
            s.my_library_path = "~/Videos/MediaCatcher".into();
            s
        } else {
            backend::load_settings()
        };
        let accent = AccentTheme::from_index(settings.color_theme);
        let pal = Palette::build(settings.dark_theme, accent);
        pal.apply(&cc.egui_ctx);

        let (worker_tx, worker_rx) = mpsc::channel();
        let runtime_tools = if screenshot_target.is_some() {
            RuntimeToolInfo {
                ffmpeg_path: Some(PathBuf::from("ffmpeg")),
                ffmpeg_version: "ffmpeg".into(),
                ffprobe_path: None,
                ytdlp_path: None,
                ytdlp_version: String::new(),
                whisper_path: None,
                whisper_version: String::new(),
                aria2c_path: None,
                aria2c_version: String::new(),
            }
        } else {
            let tools = backend::probe_runtime_tools();
            backend::spawn_device_enumeration(worker_tx.clone(), tools.ffmpeg_path.clone());
            tools
        };

        let profiles = builtin_profiles();
        let link_history = if screenshot_target.is_some() {
            Vec::new()
        } else {
            backend::load_link_history()
        };
        let scheduled_items = if screenshot_target.is_some() {
            Vec::new()
        } else {
            backend::load_scheduled()
        };
        let library_items = if screenshot_target.is_some() {
            Vec::new()
        } else {
            backend::scan_library_folder(&settings.my_library_path)
        };
        let sr_recent = if screenshot_target.is_some() {
            Vec::new()
        } else {
            backend::scan_recent_recordings(&settings.my_library_path, "screen-")
        };
        let ac_recent = if screenshot_target.is_some() {
            Vec::new()
        } else {
            backend::scan_recent_recordings(&settings.my_library_path, "audio-")
        };
        let dc_recent = if screenshot_target.is_some() {
            Vec::new()
        } else {
            backend::scan_recent_recordings(&settings.my_library_path, "device-")
        };

        let lang = Lang::from_code(&settings.language);

        Self {
            screenshot_target,
            frame_count: 0,
            screenshot_requested: false,

            current_module: AppModule::Downloader,
            nav_history: vec![AppModule::Downloader],
            nav_index: 0,
            is_drawer_open: false,
            is_overflow_open: false,
            active_modal: None,
            toast_message: None,

            settings,
            profiles,
            settings_tab: SettingsTab::General,

            runtime_tools,
            ytdlp_installing: false,
            ytdlp_install_progress: 0.0,
            ytdlp_install_status: String::new(),
            whisper_downloading_model: None,
            whisper_download_progress: 0.0,
            whisper_download_status: String::new(),
            worker_tx,
            worker_rx,
            next_id: 1,

            url_input: String::new(),
            selected_profile_idx: 0,
            is_dl_options_open: false,
            is_dl_split_open: false,
            dl_search_query: String::new(),
            dl_filter: DownloadFilter::All,
            downloads: Vec::new(),
            dl_flags: HashMap::new(),

            last_clipboard_poll: Instant::now(),
            last_clipboard_text: String::new(),
            seen_clipboard_urls: VecDeque::new(),

            scheduled_items,
            last_scheduler_tick: Instant::now(),
            sched_url_input: String::new(),
            sched_delay_minutes: 15,
            sched_recurrence: "once".into(),
            sched_audio_only: false,

            batch_text_input: String::new(),
            batch_audio_only: false,

            library_items,
            library_search: String::new(),
            library_kind_filter: "all".into(),

            link_history,
            history_search: String::new(),

            active_converter_tool: ConverterTool::Multi,
            converter_tasks: Vec::new(),
            converter_cancels: HashMap::new(),
            queue_expanded: false,
            conv_input_file: String::new(),
            conv_second_file: String::new(),
            conv_join_files: Vec::new(),
            conv_profile_idx: 0,
            conv_clip_start_sec: 0.0,
            conv_clip_dur_sec: 0.0,
            conv_mp3_bitrate: 320,
            conv_mp3_normalize: false,
            conv_mp3_tags: true,
            conv_short_aspect: "9:16".into(),
            conv_split_start: "00:00:00".into(),
            conv_split_end: "00:00:30".into(),
            conv_resize_preset: "1280x720".into(),
            conv_chroma_hex: "00FF00".into(),
            conv_chroma_similarity: 0.30,
            conv_audio_mode: "replace".into(),
            conv_meme_top: "TOP CAPTION".into(),
            conv_meme_bottom: "BOTTOM CAPTION".into(),
            conv_trans_format: "srt".into(),
            conv_trans_lang: "auto".into(),
            conv_tts_text: "Welcome to Media Catcher Studio narration synthesis.".into(),
            conv_tts_voice: "en_US - Default Voice (Female)".into(),
            conv_tts_format: "wav".into(),
            conv_tts_speaker: 0,

            active_recording: None,
            video_devices: Vec::new(),
            audio_devices: Vec::new(),
            sr_mode: "full".into(),
            sr_area_x: 100,
            sr_area_y: 100,
            sr_area_w: 1280,
            sr_area_h: 720,
            sr_quality: "high".into(),
            sr_fps: 30,
            sr_audio_source: "none".into(),
            sr_auto_stop: false,
            sr_auto_stop_minutes: 5,
            sr_recent,

            ac_selected_device: String::new(),
            ac_codec: "mp3".into(),
            ac_bitrate: 192,
            ac_recent,

            dc_video_device: String::new(),
            dc_audio_device: String::new(),
            dc_resolution: "1280x720".into(),
            dc_recent,

            net_test_status: lang
                .pick(
                    "Click Run Test to check HTTPS reachability and latency.",
                    "Clique em Executar Teste para verificar alcance HTTPS e latencia.",
                )
                .into(),
            net_test_running: false,
            allow_immediate_close: false,
        }
    }

    #[inline]
    pub fn lang(&self) -> Lang {
        Lang::from_code(&self.settings.language)
    }

    pub fn set_lang(&mut self, lang: Lang) {
        self.settings.language = lang.code().to_string();
        self.persist_settings();
    }

    pub fn display_save_path(&self) -> String {
        backend::sanitize_display_path(
            &self.settings.default_save_path,
            self.screenshot_target.is_some(),
        )
    }

    pub fn display_library_path(&self) -> String {
        backend::sanitize_display_path(
            &self.settings.my_library_path,
            self.screenshot_target.is_some(),
        )
    }

    pub fn palette(&self) -> Palette {
        Palette::build(
            self.settings.dark_theme,
            AccentTheme::from_index(self.settings.color_theme),
        )
    }

    pub fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast_message = Some((msg.into(), Instant::now()));
    }

    pub fn persist_settings(&self) {
        if self.screenshot_target.is_none() {
            backend::save_settings(&self.settings);
        }
    }

    pub fn start_ytdlp_one_click_install(&mut self) {
        if self.ytdlp_installing {
            return;
        }
        self.ytdlp_installing = true;
        self.ytdlp_install_progress = 0.02;
        self.ytdlp_install_status = self
            .lang()
            .pick("Downloading yt-dlp...", "Baixando yt-dlp...")
            .into();
        backend::spawn_ytdlp_installer(self.lang(), self.worker_tx.clone());
    }

    pub fn start_whisper_model_download(&mut self, model: &str) {
        if self.whisper_downloading_model.is_some() {
            return;
        }
        let m = model.trim().to_string();
        self.whisper_downloading_model = Some(m.clone());
        self.whisper_download_progress = 0.01;
        self.whisper_download_status = format!("ggml-{m}.bin...");
        backend::spawn_whisper_model_downloader(m, self.lang(), self.worker_tx.clone());
    }

    pub fn navigate_to(&mut self, module: AppModule) {
        self.is_drawer_open = false;
        self.is_overflow_open = false;
        if module == self.current_module {
            return;
        }
        self.nav_history.truncate(self.nav_index + 1);
        self.nav_history.push(module);
        self.nav_index = self.nav_history.len() - 1;
        self.current_module = module;
        if module == AppModule::Library {
            self.refresh_library();
        }
    }

    pub fn navigate_back(&mut self) {
        if self.nav_index > 0 {
            self.nav_index -= 1;
            self.current_module = self.nav_history[self.nav_index];
        }
    }

    pub fn navigate_forward(&mut self) {
        if self.nav_index + 1 < self.nav_history.len() {
            self.nav_index += 1;
            self.current_module = self.nav_history[self.nav_index];
        }
    }

    pub fn refresh_library(&mut self) {
        self.library_items = backend::scan_library_folder(&self.settings.my_library_path);
        self.sr_recent = backend::scan_recent_recordings(&self.settings.my_library_path, "screen-");
        self.ac_recent = backend::scan_recent_recordings(&self.settings.my_library_path, "audio-");
        self.dc_recent = backend::scan_recent_recordings(&self.settings.my_library_path, "device-");
    }

    pub fn refresh_devices(&mut self) {
        backend::spawn_device_enumeration(
            self.worker_tx.clone(),
            self.runtime_tools.ffmpeg_path.clone(),
        );
    }

    pub fn paste_into_url(&mut self) {
        if let Ok(mut cb) = arboard::Clipboard::new() {
            if let Ok(text) = cb.get_text() {
                let trimmed = text.trim().to_string();
                if !trimmed.is_empty() {
                    self.url_input = trimmed;
                }
            }
        }
    }

    fn effective_download_slots(&self) -> usize {
        let base = self.settings.simultaneous_downloads.max(1) as usize;
        if self.settings.license_tier == "free" {
            base.min(2)
        } else {
            base
        }
    }

    pub fn enqueue_download(
        &mut self,
        raw_url: &str,
        audio_only: bool,
        override_profile: Option<String>,
    ) {
        let lang = self.lang();
        let url = raw_url.trim().to_string();
        if url.is_empty() {
            self.show_toast(lang.pick(
                "Paste a video URL or magnet link first.",
                "Cole uma URL de video ou link magnet primeiro.",
            ));
            return;
        }
        let id = self.next_id;
        self.next_id += 1;

        let is_torrent = url.starts_with("magnet:");
        let quality = if audio_only {
            DownloadQuality::AudioMp3_320
        } else {
            self.settings.download_quality
        };
        let allow_playlist = self.settings.allow_playlist;

        let chosen_profile: Option<ConversionProfile> = if let Some(ref pname) = override_profile {
            self.profiles.iter().find(|p| &p.name == pname).cloned()
        } else if self.selected_profile_idx > 0 {
            self.profiles.get(self.selected_profile_idx - 1).cloned()
        } else {
            None
        };

        let title = if is_torrent {
            backend::parse_magnet_title(&url)
        } else {
            url.clone()
        };

        let active_count = self
            .downloads
            .iter()
            .filter(|d| d.status == DownloadStatus::Downloading)
            .count();
        let max_slots = self.effective_download_slots();

        let initial_status = if active_count < max_slots {
            DownloadStatus::Downloading
        } else {
            DownloadStatus::Queued
        };
        let status_text = if initial_status == DownloadStatus::Queued {
            format!(
                "{} (max {})",
                lang.pick("Queued", "Na fila"),
                max_slots
            )
        } else {
            lang.pick("Starting...", "Iniciando...").into()
        };

        self.downloads.insert(
            0,
            DownloadItem {
                id,
                url: url.clone(),
                title: title.clone(),
                status: initial_status,
                progress: 0.0,
                status_text,
                profile_name: chosen_profile.as_ref().map(|p| p.name.clone()),
                audio_only: audio_only || quality.is_audio_only(),
                quality,
                allow_playlist,
                is_torrent,
                bytes_received: 0,
                bytes_total: None,
                speed_bps: None,
                local_file_path: None,
                retry_attempt: 0,
                next_retry_epoch_sec: None,
            },
        );

        if !self.settings.disable_links_history {
            backend::record_link_history(&mut self.link_history, &url, &title);
        }

        if initial_status == DownloadStatus::Downloading {
            self.start_download_worker_for(
                id,
                url,
                audio_only || quality.is_audio_only(),
                quality,
                allow_playlist,
                chosen_profile,
            );
        }
    }

    fn start_download_worker_for(
        &mut self,
        id: u64,
        url: String,
        audio_only: bool,
        quality: DownloadQuality,
        allow_playlist: bool,
        profile: Option<ConversionProfile>,
    ) {
        let pause = Arc::new(AtomicBool::new(false));
        let cancel = Arc::new(AtomicBool::new(false));
        self.dl_flags.insert(
            id,
            DownloadFlags {
                pause: Arc::clone(&pause),
                cancel: Arc::clone(&cancel),
            },
        );
        let proxy_url = if self.settings.use_proxy && !self.settings.proxy_address.trim().is_empty()
        {
            Some(format!(
                "http://{}:{}",
                self.settings.proxy_address.trim(),
                self.settings.proxy_port
            ))
        } else {
            None
        };
        let cfg = DownloadWorkerConfig {
            id,
            url,
            save_dir: self.settings.default_save_path.clone(),
            audio_only,
            quality,
            allow_playlist,
            community_cap_1439: self.settings.license_tier == "free"
                && matches!(quality, DownloadQuality::Best),
            post_profile: profile,
            timeout_seconds: self.settings.timeout_seconds,
            sleep_requests_sec: self.settings.sleep_interval_requests,
            sleep_interval_sec: self.settings.sleep_interval,
            proxy_url,
            lang: self.lang(),
        };
        backend::spawn_download_worker(cfg, pause, cancel, self.worker_tx.clone());
    }

    pub fn pump_download_queue(&mut self) {
        let lang = self.lang();
        let max_slots = self.effective_download_slots();
        let mut active = self
            .downloads
            .iter()
            .filter(|d| d.status == DownloadStatus::Downloading)
            .count();

        let mut to_start = Vec::new();
        for item in &mut self.downloads {
            if active >= max_slots {
                break;
            }
            if item.status == DownloadStatus::Queued {
                item.status = DownloadStatus::Downloading;
                item.status_text = lang.pick("Starting...", "Iniciando...").into();
                let prof = item
                    .profile_name
                    .as_ref()
                    .and_then(|n| self.profiles.iter().find(|p| &p.name == n).cloned());
                to_start.push((
                    item.id,
                    item.url.clone(),
                    item.audio_only,
                    item.quality,
                    item.allow_playlist,
                    prof,
                ));
                active += 1;
            }
        }
        for (id, url, audio_only, quality, allow_playlist, prof) in to_start {
            self.start_download_worker_for(id, url, audio_only, quality, allow_playlist, prof);
        }
    }

    pub fn enqueue_ffmpeg_conversion(
        &mut self,
        tool: ConverterTool,
        input_label: String,
        desired_output: PathBuf,
        args: Vec<String>,
    ) {
        let active_outs: Vec<String> = self
            .converter_tasks
            .iter()
            .filter(|t| {
                matches!(
                    t.status,
                    TaskStatus::Waiting | TaskStatus::Starting | TaskStatus::Running
                )
            })
            .map(|t| t.output_path.clone())
            .collect();
        let unique = backend::unique_output_path(&desired_output, &active_outs);
        let out_str = unique.to_string_lossy().to_string();

        let mut final_args = args;
        if let Some(last) = final_args.last_mut() {
            *last = out_str.clone();
        }

        let id = self.next_id;
        self.next_id += 1;
        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.converter_cancels.insert(id, Arc::clone(&cancel_flag));
        self.converter_tasks.insert(
            0,
            ConverterTask {
                id,
                tool,
                input_label,
                output_path: out_str.clone(),
                status: TaskStatus::Waiting,
                progress: 0.0,
                duration_sec: None,
                elapsed_sec: 0,
                error: None,
            },
        );
        self.queue_expanded = true;
        backend::spawn_ffmpeg_task(
            id,
            final_args,
            out_str,
            cancel_flag,
            self.lang(),
            self.worker_tx.clone(),
        );
    }

    fn process_background_events(&mut self) {
        let lang = self.lang();
        let now = backend::now_epoch_secs();
        let mut completed_or_freed = false;
        let mut prompt_ytdlp_install = false;

        while let Ok(msg) = self.worker_rx.try_recv() {
            match msg {
                WorkerMessage::DownloadUpdate {
                    id,
                    title,
                    status,
                    progress,
                    status_text,
                    bytes_received,
                    bytes_total,
                    speed_bps,
                    local_file,
                    retryable_error,
                    needs_ytdlp,
                } => {
                    let auto_retry_enabled = self.settings.auto_retry_on_blocked;
                    let max_attempts = self.settings.auto_retry_max_attempts.max(1);
                    let delay_sec = self.settings.auto_retry_delay_seconds.max(10) as u64;

                    if let Some(item) = self.downloads.iter_mut().find(|d| d.id == id) {
                        if let Some(t) = title {
                            if !t.is_empty() {
                                item.title = t;
                            }
                        }
                        item.progress = progress;
                        if bytes_received > 0 {
                            item.bytes_received = bytes_received;
                        }
                        if bytes_total.is_some() {
                            item.bytes_total = bytes_total;
                        }
                        item.speed_bps = speed_bps;
                        if local_file.is_some() {
                            item.local_file_path = local_file;
                        }

                        if status == DownloadStatus::Error
                            && retryable_error
                            && auto_retry_enabled
                            && item.retry_attempt < max_attempts
                        {
                            item.retry_attempt += 1;
                            item.status = DownloadStatus::RetryPending;
                            item.next_retry_epoch_sec = Some(now + delay_sec);
                            item.status_text = format!(
                                "{} {}s ({}/{}) - {}",
                                lang.pick("Auto-retry in", "Nova tentativa em"),
                                delay_sec,
                                item.retry_attempt,
                                max_attempts,
                                status_text
                            );
                            completed_or_freed = true;
                        } else {
                            item.status = status;
                            item.status_text = status_text;
                            if status == DownloadStatus::Completed || status == DownloadStatus::Error
                            {
                                item.next_retry_epoch_sec = None;
                                completed_or_freed = true;
                            }
                        }
                    }
                    if needs_ytdlp {
                        prompt_ytdlp_install = true;
                    }
                }
                WorkerMessage::ConverterUpdate {
                    id,
                    status,
                    progress,
                    duration_sec,
                    elapsed_sec,
                    error,
                } => {
                    if let Some(task) = self.converter_tasks.iter_mut().find(|t| t.id == id) {
                        task.status = status;
                        task.progress = progress;
                        if duration_sec.is_some() {
                            task.duration_sec = duration_sec;
                        }
                        task.elapsed_sec = elapsed_sec;
                        task.error = error;
                        if status == TaskStatus::Completed {
                            completed_or_freed = true;
                        }
                    }
                }
                WorkerMessage::DevicesEnumerated {
                    video_devices,
                    audio_devices,
                } => {
                    self.dc_video_device = video_devices.first().cloned().unwrap_or_default();
                    self.video_devices = video_devices;

                    self.ac_selected_device = audio_devices.first().cloned().unwrap_or_default();
                    self.dc_audio_device = audio_devices.first().cloned().unwrap_or_default();
                    self.audio_devices = audio_devices;
                }
                WorkerMessage::NetworkTestResult {
                    ok,
                    latency_ms,
                    summary,
                } => {
                    self.net_test_running = false;
                    self.net_test_status = if ok {
                        format!(
                            "{} - {summary} ({latency_ms} ms)",
                            lang.pick("Connected", "Conectado")
                        )
                    } else {
                        format!("{summary} ({latency_ms} ms)")
                    };
                }
                WorkerMessage::YtdlpInstallProgress {
                    progress,
                    status_text,
                } => {
                    self.ytdlp_installing = true;
                    self.ytdlp_install_progress = progress;
                    self.ytdlp_install_status = status_text;
                }
                WorkerMessage::YtdlpInstallFinished {
                    ok,
                    binary_path,
                    version,
                    message,
                } => {
                    self.ytdlp_installing = false;
                    self.ytdlp_install_progress = if ok { 1.0 } else { 0.0 };
                    self.ytdlp_install_status.clear();
                    if ok {
                        self.runtime_tools.ytdlp_path = binary_path;
                        self.runtime_tools.ytdlp_version = version;
                    }
                    self.show_toast(message);
                }
                WorkerMessage::WhisperModelProgress {
                    model,
                    progress,
                    status_text,
                } => {
                    self.whisper_downloading_model = Some(model);
                    self.whisper_download_progress = progress;
                    self.whisper_download_status = status_text;
                }
                WorkerMessage::WhisperModelFinished {
                    model,
                    ok,
                    model_path,
                    message,
                } => {
                    self.whisper_downloading_model = None;
                    self.whisper_download_progress = 0.0;
                    self.whisper_download_status.clear();
                    if ok {
                        self.settings.whisper_model_size = model;
                        backend::save_settings(&self.settings);
                    }
                    let toast = if let Some(path) = model_path {
                        format!("{message} [{}]", path.display())
                    } else {
                        message
                    };
                    self.show_toast(toast);
                }
            }
        }

        if prompt_ytdlp_install {
            self.show_toast(lang.pick(
                "yt-dlp is required for video sites. Click 'Install yt-dlp (1-Click)' in the bottom bar!",
                "O yt-dlp e necessario para sites de video. Clique em 'Instalar yt-dlp (1-Clique)' na barra inferior!",
            ));
        }

        // Tick active `DownloadStatus::RetryPending` countdowns and re-queue due items
        let max_attempts = self.settings.auto_retry_max_attempts.max(1);
        let mut retry_due = false;
        for item in &mut self.downloads {
            if item.status == DownloadStatus::RetryPending {
                if let Some(fire_at) = item.next_retry_epoch_sec {
                    if now >= fire_at {
                        item.next_retry_epoch_sec = None;
                        item.status = DownloadStatus::Queued;
                        item.status_text = format!(
                            "{} ({}/{})",
                            lang.pick("Retrying now...", "Tentando novamente..."),
                            item.retry_attempt,
                            max_attempts
                        );
                        retry_due = true;
                    } else {
                        let rem = fire_at - now;
                        item.status_text = format!(
                            "{} {}s ({}/{})",
                            lang.pick("Auto-retry in", "Nova tentativa em"),
                            rem,
                            item.retry_attempt,
                            max_attempts
                        );
                    }
                }
            }
        }

        if completed_or_freed || retry_due {
            self.pump_download_queue();
            if completed_or_freed {
                self.refresh_library();
            }
        }

        // Auto-stop recording timer check
        let should_auto_stop = if let Some(ref rec) = self.active_recording {
            if let Some(limit) = rec.auto_stop_sec {
                !rec.is_paused() && rec.elapsed_seconds() >= limit
            } else {
                false
            }
        } else {
            false
        };
        if should_auto_stop {
            self.stop_active_recording();
        }

        if self.screenshot_target.is_some() {
            return;
        }

        // Clipboard monitor (every 1800 ms, ring cap 40)
        if self.settings.enable_clipboard_monitor
            && self.last_clipboard_poll.elapsed() >= Duration::from_millis(1800)
        {
            self.last_clipboard_poll = Instant::now();
            if let Ok(mut cb) = arboard::Clipboard::new() {
                if let Ok(txt) = cb.get_text() {
                    if txt != self.last_clipboard_text {
                        self.last_clipboard_text = txt.clone();
                        let trimmed = txt.trim().to_string();
                        if backend::is_valid_clipboard_media_url(&trimmed)
                            && !self.seen_clipboard_urls.contains(&trimmed)
                        {
                            self.seen_clipboard_urls.push_back(trimmed.clone());
                            if self.seen_clipboard_urls.len() > 40 {
                                self.seen_clipboard_urls.pop_front();
                            }
                            self.url_input = trimmed.clone();
                            self.show_toast(format!(
                                "{}: {trimmed}",
                                lang.pick(
                                    "Detected media link in clipboard",
                                    "Link de midia detectado na area de transferencia"
                                )
                            ));
                        }
                    }
                }
            }
        }

        // Scheduler tick (every 15,000 ms)
        if self.last_scheduler_tick.elapsed() >= Duration::from_millis(15_000) {
            self.last_scheduler_tick = Instant::now();
            let mut fired = Vec::new();
            let mut changed = false;
            for item in &mut self.scheduled_items {
                if item.status == "pending" && item.fire_at_epoch_sec <= now {
                    fired.push((
                        item.url.clone(),
                        item.audio_only,
                        if item.profile_name.is_empty() {
                            None
                        } else {
                            Some(item.profile_name.clone())
                        },
                    ));
                    if item.recurrence == "daily" {
                        item.fire_at_epoch_sec = now + 86_400;
                    } else if item.recurrence == "weekly" {
                        item.fire_at_epoch_sec = now + 7 * 86_400;
                    } else {
                        item.status = "done".into();
                    }
                    changed = true;
                }
            }
            if changed {
                backend::save_scheduled(&self.scheduled_items);
            }
            for (u, ao, prof) in fired {
                self.enqueue_download(&u, ao, prof);
            }
        }
    }

    pub fn stop_active_recording(&mut self) {
        let lang = self.lang();
        if let Some(rec) = self.active_recording.take() {
            match rec.stop(lang) {
                Ok(path) => {
                    let fname = Path::new(&path)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("recording");
                    self.show_toast(format!(
                        "{}: {fname}",
                        lang.pick("Saved recording", "Gravacao salva")
                    ));
                }
                Err(e) => {
                    self.show_toast(e);
                }
            }
            self.refresh_library();
        }
    }

    fn handle_keyboard_shortcuts(&mut self, ctx: &egui::Context) {
        let mut nav_target = None;
        let mut paste_dl = false;
        let mut stop_rec = false;
        let mut pause_rec = false;

        ctx.input(|i| {
            if i.modifiers.ctrl && !i.modifiers.shift {
                if i.key_pressed(egui::Key::Num1) {
                    nav_target = Some(AppModule::Downloader);
                } else if i.key_pressed(egui::Key::Num2) {
                    nav_target = Some(AppModule::Library);
                } else if i.key_pressed(egui::Key::Num3) {
                    nav_target = Some(AppModule::Converter);
                } else if i.key_pressed(egui::Key::Num4) {
                    nav_target = Some(AppModule::Recorder);
                } else if i.key_pressed(egui::Key::Num5) {
                    nav_target = Some(AppModule::Audio);
                } else if i.key_pressed(egui::Key::Num6) {
                    nav_target = Some(AppModule::Device);
                } else if i.key_pressed(egui::Key::N) {
                    nav_target = Some(AppModule::Downloader);
                }
            }
            if i.modifiers.ctrl && i.modifiers.shift {
                if i.key_pressed(egui::Key::V) {
                    paste_dl = true;
                } else if i.key_pressed(egui::Key::F9) {
                    stop_rec = true;
                } else if i.key_pressed(egui::Key::F8) {
                    pause_rec = true;
                }
            }
        });

        if let Some(m) = nav_target {
            self.navigate_to(m);
        }
        if paste_dl {
            self.navigate_to(AppModule::Downloader);
            self.paste_into_url();
            let u = self.url_input.clone();
            if !u.is_empty() {
                self.enqueue_download(&u, false, None);
                self.url_input.clear();
            }
        }
        if stop_rec && self.active_recording.is_some() {
            self.stop_active_recording();
        }
        if pause_rec {
            if let Some(ref mut rec) = self.active_recording {
                rec.toggle_pause();
            }
        }
    }

    fn draw_top_bar(&mut self, ctx: &egui::Context, pal: &Palette) {
        let lang = self.lang();
        egui::TopBottomPanel::top("top_app_bar")
            .exact_height(50.0)
            .frame(egui::Frame::NONE.fill(pal.window_bg))
            .show(ctx, |ui| {
                let bar_rect = Rect::from_min_size(
                    ui.min_rect().min,
                    Vec2::new(ui.available_width(), 44.0),
                );
                ui.painter().rect_filled(bar_rect, CornerRadius::ZERO, pal.surface);
                ui.painter().line_segment(
                    [
                        Pos2::new(bar_rect.left(), bar_rect.bottom()),
                        Pos2::new(bar_rect.right(), bar_rect.bottom()),
                    ],
                    Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 95)),
                );

                // Left controls: Menu, Back, Forward
                let mut left_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(Rect::from_min_size(
                            bar_rect.min + Vec2::new(10.0, 4.0),
                            Vec2::new(180.0, 36.0),
                        ))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                if theme::icon_button(
                    &mut left_ui,
                    36.0,
                    Icon::Menu,
                    22.0,
                    pal.text,
                    lang.pick("Main menu", "Menu principal"),
                    pal,
                )
                .clicked()
                {
                    self.is_drawer_open = !self.is_drawer_open;
                    self.is_overflow_open = false;
                }
                left_ui.add_space(16.0);
                let back_color = if self.nav_index > 0 {
                    pal.text
                } else {
                    pal.text_faint
                };
                if theme::icon_button(
                    &mut left_ui,
                    36.0,
                    Icon::ArrowLeft,
                    22.0,
                    back_color,
                    lang.pick("Back", "Voltar"),
                    pal,
                )
                .clicked()
                {
                    self.navigate_back();
                }
                left_ui.add_space(10.0);
                let fwd_color = if self.nav_index + 1 < self.nav_history.len() {
                    pal.text
                } else {
                    pal.text_faint
                };
                if theme::icon_button(
                    &mut left_ui,
                    36.0,
                    Icon::ArrowRight,
                    22.0,
                    fwd_color,
                    lang.pick("Forward", "Avancar"),
                    pal,
                )
                .clicked()
                {
                    self.navigate_forward();
                }

                // Centered module title (20px) + subtle module accent dot
                let mod_accent = self.current_module.accent(pal);
                let title_font = egui::FontId::proportional(20.0);
                let galley = ui.painter().layout_no_wrap(
                    self.current_module.header_title(lang).to_string(),
                    title_font,
                    pal.text,
                );
                let title_pos = Pos2::new(
                    bar_rect.center().x - galley.size().x * 0.5,
                    bar_rect.center().y - galley.size().y * 0.5,
                );
                ui.painter().circle_filled(
                    Pos2::new(title_pos.x - 10.0, bar_rect.center().y),
                    3.5,
                    mod_accent,
                );
                ui.painter().galley(title_pos, galley, pal.text);

                // Right controls: discrete `EN | PT` language pill + DotsVertical overflow button
                let mut right_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(Rect::from_min_size(
                            Pos2::new(bar_rect.right() - 140.0, bar_rect.top() + 4.0),
                            Vec2::new(128.0, 36.0),
                        ))
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                if theme::icon_button(
                    &mut right_ui,
                    36.0,
                    Icon::DotsVertical,
                    20.0,
                    pal.text,
                    lang.pick(
                        "Theme, tools, and diagnostics",
                        "Tema, ferramentas e diagnostico",
                    ),
                    pal,
                )
                .clicked()
                {
                    self.is_overflow_open = !self.is_overflow_open;
                    self.is_drawer_open = false;
                }

                right_ui.add_space(6.0);
                // Segmented EN | PT pill
                let (pill_rect, _) =
                    right_ui.allocate_exact_size(Vec2::new(66.0, 24.0), Sense::hover());
                right_ui
                    .painter()
                    .rect_filled(pill_rect, CornerRadius::same(12), pal.card);
                let en_half = Rect::from_min_max(
                    pill_rect.min,
                    Pos2::new(pill_rect.center().x, pill_rect.bottom()),
                );
                let pt_half = Rect::from_min_max(
                    Pos2::new(pill_rect.center().x, pill_rect.top()),
                    pill_rect.max,
                );
                let en_resp = right_ui.interact(
                    en_half,
                    egui::Id::new("top_lang_en"),
                    Sense::click(),
                );
                let pt_resp = right_ui.interact(
                    pt_half,
                    egui::Id::new("top_lang_pt"),
                    Sense::click(),
                );
                if lang == Lang::En {
                    right_ui
                        .painter()
                        .rect_filled(en_half, CornerRadius::same(12), pal.accent);
                } else {
                    right_ui
                        .painter()
                        .rect_filled(pt_half, CornerRadius::same(12), pal.accent);
                }
                let en_g = right_ui.painter().layout_no_wrap(
                    "EN".into(),
                    egui::FontId::proportional(11.0),
                    if lang == Lang::En {
                        Color32::WHITE
                    } else {
                        pal.text_2
                    },
                );
                let pt_g = right_ui.painter().layout_no_wrap(
                    "PT".into(),
                    egui::FontId::proportional(11.0),
                    if lang == Lang::Pt {
                        Color32::WHITE
                    } else {
                        pal.text_2
                    },
                );
                right_ui.painter().galley(
                    en_half.center() - en_g.size() * 0.5,
                    en_g,
                    Color32::WHITE,
                );
                right_ui.painter().galley(
                    pt_half.center() - pt_g.size() * 0.5,
                    pt_g,
                    Color32::WHITE,
                );
                if en_resp.on_hover_text("English").clicked() {
                    self.set_lang(Lang::En);
                }
                if pt_resp.on_hover_text("Portugues (Brasil)").clicked() {
                    self.set_lang(Lang::Pt);
                }
            });
    }

    fn draw_status_bar(&mut self, ctx: &egui::Context, pal: &Palette) {
        let lang = self.lang();
        egui::TopBottomPanel::bottom("bottom_status_bar")
            .exact_height(26.0)
            .frame(
                egui::Frame::NONE
                    .fill(pal.window_bg)
                    .inner_margin(Margin::symmetric(20, 2)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let ff_ready = self.runtime_tools.ffmpeg_path.is_some();
                    let pill_color = if ff_ready {
                        Color32::from_rgb(0x66, 0xBB, 0x6A)
                    } else {
                        pal.warning
                    };
                    let pill_bg = theme::with_alpha(pill_color, 34);
                    egui::Frame::NONE
                        .fill(pill_bg)
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::symmetric(9, 2))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (dot_rect, _) =
                                    ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                                ui.painter().circle_filled(dot_rect.center(), 3.0, pill_color);
                                ui.label(
                                    egui::RichText::new(if ff_ready {
                                        lang.pick("FFmpeg engine ready", "Motor FFmpeg pronto")
                                    } else {
                                        lang.pick("Direct HTTP mode", "Modo HTTP direto")
                                    })
                                    .size(11.0)
                                    .strong()
                                    .color(pill_color),
                                );
                            });
                        });

                    // 1-Click yt-dlp bootstrap button / status pill
                    if self.ytdlp_installing {
                        egui::Frame::NONE
                            .fill(theme::with_alpha(pal.accent, 38))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(Margin::symmetric(9, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} ({:.0}%)",
                                        self.ytdlp_install_status,
                                        self.ytdlp_install_progress * 100.0
                                    ))
                                    .size(11.0)
                                    .color(pal.accent_light),
                                );
                            });
                    } else if self.runtime_tools.ytdlp_path.is_none() {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(lang.pick(
                                        "Install yt-dlp Engine (1-Click)",
                                        "Instalar Motor yt-dlp (1-Clique)",
                                    ))
                                    .size(11.0)
                                    .strong()
                                    .color(Color32::WHITE),
                                )
                                .fill(pal.accent)
                                .corner_radius(CornerRadius::same(9)),
                            )
                            .on_hover_text(lang.pick(
                                "Download official standalone yt-dlp binary into <app_data>/bin",
                                "Baixar o binario oficial do yt-dlp para <app_data>/bin",
                            ))
                            .clicked()
                        {
                            self.start_ytdlp_one_click_install();
                        }
                    } else {
                        let yt_col = Color32::from_rgb(0x42, 0xA5, 0xF5);
                        egui::Frame::NONE
                            .fill(theme::with_alpha(yt_col, 30))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(Margin::symmetric(9, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(lang.pick("yt-dlp ready", "yt-dlp pronto"))
                                        .size(11.0)
                                        .strong()
                                        .color(yt_col),
                                );
                            });
                    }

                    if self.settings.enable_clipboard_monitor {
                        egui::Frame::NONE
                            .fill(theme::with_alpha(pal.accent_light, 34))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(Margin::symmetric(9, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(lang.pick(
                                        "Clipboard monitor active",
                                        "Monitor de area de transferencia ativo",
                                    ))
                                    .size(11.0)
                                    .color(pal.accent_light),
                                );
                            });
                    }

                    let pending_sched = self
                        .scheduled_items
                        .iter()
                        .filter(|s| s.status == "pending")
                        .count();
                    if pending_sched > 0 {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(format!(
                                        "{pending_sched} {}",
                                        lang.pick("scheduled", "agendado(s)")
                                    ))
                                    .size(11.0)
                                    .color(pal.warning),
                                )
                                .fill(theme::with_alpha(pal.warning, 30))
                                .corner_radius(CornerRadius::same(9)),
                            )
                            .clicked()
                        {
                            self.active_modal = Some(ModalKind::ScheduledList);
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let about_resp = ui.add(
                            egui::Label::new(
                                egui::RichText::new("Media Catcher Studio - v1.0.0")
                                    .size(11.0)
                                    .color(pal.text_2),
                            )
                            .sense(Sense::click()),
                        );
                        if about_resp
                            .on_hover_text(lang.pick(
                                "About Media Catcher Studio",
                                "Sobre o Media Catcher Studio",
                            ))
                            .clicked()
                        {
                            self.active_modal = Some(ModalKind::About);
                        }
                    });
                });
            });
    }

    fn draw_left_rail(&mut self, ctx: &egui::Context, pal: &Palette) {
        let lang = self.lang();
        egui::SidePanel::left("left_nav_rail")
            .exact_width(98.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(pal.window_bg))
            .show(ctx, |ui| {
                let avail = ui.max_rect();
                let rail_rect = Rect::from_min_max(
                    Pos2::new(avail.left(), avail.top() + 4.0),
                    Pos2::new(avail.left() + 94.0, avail.bottom() - 4.0),
                );
                ui.painter().rect_filled(
                    rail_rect,
                    CornerRadius {
                        nw: 0,
                        sw: 0,
                        ne: 16,
                        se: 16,
                    },
                    pal.surface,
                );

                let mut rail_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rail_rect)
                        .layout(egui::Layout::top_down(egui::Align::Center)),
                );

                rail_ui.add_space(14.0);
                let (logo_rect, logo_resp) =
                    rail_ui.allocate_exact_size(Vec2::splat(48.0), Sense::click());
                icons::paint_app_emblem(rail_ui.painter(), logo_rect, pal.accent);
                if logo_resp.on_hover_text("Media Catcher Studio").clicked() {
                    self.active_modal = Some(ModalKind::About);
                }
                rail_ui.add_space(10.0);

                let (div_rect, _) =
                    rail_ui.allocate_exact_size(Vec2::new(62.0, 1.0), Sense::hover());
                rail_ui
                    .painter()
                    .rect_filled(div_rect, CornerRadius::ZERO, pal.divider);
                rail_ui.add_space(6.0);

                for module in AppModule::PRIMARY {
                    let selected = self.current_module == module;
                    let (item_rect, resp) =
                        rail_ui.allocate_exact_size(Vec2::new(82.0, 58.0), Sense::click());
                    if resp.clicked() {
                        self.navigate_to(module);
                    }

                    let pill_rect = Rect::from_center_size(
                        Pos2::new(item_rect.center().x, item_rect.top() + 18.0),
                        Vec2::new(60.0, 34.0),
                    );
                    if selected {
                        rail_ui
                            .painter()
                            .rect_filled(pill_rect, CornerRadius::same(17), pal.accent);
                    } else if resp.hovered() {
                        rail_ui
                            .painter()
                            .rect_filled(pill_rect, CornerRadius::same(17), pal.hover_bg);
                    }

                    let icon_col = if selected {
                        Color32::WHITE
                    } else if resp.hovered() {
                        theme::with_alpha(pal.text, 215)
                    } else {
                        theme::with_alpha(pal.text, 130)
                    };
                    icons::paint_icon(rail_ui.painter(), pill_rect, module.icon(), 20.0, icon_col);

                    let label_col = if selected {
                        pal.text
                    } else {
                        theme::with_alpha(pal.text, 135)
                    };
                    let font = egui::FontId::proportional(10.8);
                    let galley = rail_ui.painter().layout_no_wrap(
                        module.title(lang).to_string(),
                        font,
                        label_col,
                    );
                    rail_ui.painter().galley(
                        Pos2::new(
                            item_rect.center().x - galley.size().x * 0.5,
                            pill_rect.bottom() + 4.0,
                        ),
                        galley,
                        label_col,
                    );
                    rail_ui.add_space(2.0);
                }
            });
    }

    fn draw_overflow_popover(&mut self, ctx: &egui::Context, pal: &Palette) {
        if !self.is_overflow_open {
            return;
        }
        let lang = self.lang();
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("overflow_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (_, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                if resp.clicked() {
                    self.is_overflow_open = false;
                }
            });

        egui::Area::new(egui::Id::new("overflow_menu_card"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new((screen.right() - 284.0).max(16.0), 52.0))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.card)
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(8))
                    .stroke(Stroke::new(1.0_f32, pal.divider))
                    .show(ui, |ui| {
                        ui.set_width(256.0);
                        if Self::menu_row_btn(
                            ui,
                            Icon::Refresh,
                            lang.pick("Check for updates", "Verificar atualizacoes"),
                            pal,
                        ) {
                            self.is_overflow_open = false;
                            self.show_toast(lang.pick(
                                "You are running the latest version (v1.0.0).",
                                "Voce esta usando a versao mais recente (v1.0.0).",
                            ));
                        }
                        if Self::menu_row_btn(
                            ui,
                            Icon::Info,
                            lang.pick("Diagnostics & Engines", "Diagnostico e Motores"),
                            pal,
                        ) {
                            self.is_overflow_open = false;
                            self.active_modal = Some(ModalKind::Diagnostics);
                        }
                        if Self::menu_row_btn(
                            ui,
                            Icon::Link,
                            lang.pick("Test internet connection", "Testar conexao com a internet"),
                            pal,
                        ) {
                            self.is_overflow_open = false;
                            self.active_modal = Some(ModalKind::NetworkTest);
                        }
                        if Self::menu_row_btn(
                            ui,
                            Icon::Info,
                            lang.pick("About", "Sobre"),
                            pal,
                        ) {
                            self.is_overflow_open = false;
                            self.active_modal = Some(ModalKind::About);
                        }
                        if Self::menu_row_btn(
                            ui,
                            Icon::Monitor,
                            lang.pick("Reset window size", "Redefinir tamanho da janela"),
                            pal,
                        ) {
                            self.is_overflow_open = false;
                            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(
                                1160.0, 700.0,
                            )));
                        }

                        ui.add_space(4.0);
                        Self::thin_divider(ui, pal);
                        ui.add_space(4.0);

                        let (mode_icon, mode_label) = if self.settings.dark_theme {
                            (Icon::Sun, lang.pick("Light mode", "Modo claro"))
                        } else {
                            (Icon::Moon, lang.pick("Dark mode", "Modo escuro"))
                        };
                        if Self::menu_row_btn(ui, mode_icon, mode_label, pal) {
                            self.settings.dark_theme = !self.settings.dark_theme;
                            self.palette().apply(ctx);
                            self.persist_settings();
                            self.is_overflow_open = false;
                        }

                        ui.add_space(4.0);
                        Self::thin_divider(ui, pal);
                        ui.add_space(6.0);

                        ui.label(
                            egui::RichText::new(lang.pick("Theme color", "Cor do tema"))
                                .size(12.5)
                                .color(pal.text_2),
                        );
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            for theme in AccentTheme::ALL {
                                let (sw_rect, resp) =
                                    ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
                                ui.painter()
                                    .circle_filled(sw_rect.center(), 17.0, theme.accent());
                                let is_sel = self.settings.color_theme == theme.index();
                                if is_sel {
                                    ui.painter().circle_stroke(
                                        sw_rect.center(),
                                        17.0,
                                        Stroke::new(2.5_f32, Color32::WHITE),
                                    );
                                }
                                icons::paint_icon(
                                    ui.painter(),
                                    sw_rect,
                                    if is_sel { Icon::Check } else { Icon::Palette },
                                    15.0,
                                    Color32::WHITE,
                                );
                                if resp.on_hover_text(theme.label()).clicked() {
                                    self.settings.color_theme = theme.index();
                                    self.palette().apply(ctx);
                                    self.persist_settings();
                                }
                            }
                        });
                    });
            });
    }

    fn draw_drawer(&mut self, ctx: &egui::Context, pal: &Palette) {
        if !self.is_drawer_open {
            return;
        }
        let lang = self.lang();
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("drawer_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 140),
                );
                if resp.clicked() {
                    self.is_drawer_open = false;
                }
            });

        egui::Area::new(egui::Id::new("slide_out_drawer"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let drawer_rect = Rect::from_min_size(screen.min, Vec2::new(300.0, screen.height()));
                ui.painter()
                    .rect_filled(drawer_rect, CornerRadius::ZERO, pal.surface);

                let mut d_ui = ui.new_child(egui::UiBuilder::new().max_rect(drawer_rect));
                egui::Frame::NONE
                    .fill(pal.accent)
                    .inner_margin(Margin::symmetric(20, 16))
                    .show(&mut d_ui, |ui| {
                        ui.set_width(260.0);
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
                            icons::paint_app_emblem(ui.painter(), r, pal.accent_dark);
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new("Media Catcher Studio")
                                        .size(16.0)
                                        .strong()
                                        .color(Color32::WHITE),
                                );
                                ui.label(
                                    egui::RichText::new("v1.0.0")
                                        .size(12.0)
                                        .color(Color32::from_rgba_unmultiplied(255, 255, 255, 210)),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::icon_button(
                                    ui,
                                    32.0,
                                    Icon::Close,
                                    18.0,
                                    Color32::WHITE,
                                    lang.pick("Close menu", "Fechar menu"),
                                    pal,
                                )
                                .clicked()
                                {
                                    self.is_drawer_open = false;
                                }
                            });
                        });
                    });

                egui::ScrollArea::vertical()
                    .max_height(screen.height() - 80.0)
                    .show(&mut d_ui, |ui| {
                        ui.set_width(300.0);
                        egui::Frame::NONE
                            .inner_margin(Margin::symmetric(12, 10))
                            .show(ui, |ui| {
                                for m in AppModule::PRIMARY {
                                    if Self::drawer_item(
                                        ui,
                                        m.icon(),
                                        m.header_title(lang),
                                        self.current_module == m,
                                        pal,
                                    ) {
                                        self.navigate_to(m);
                                    }
                                }

                                ui.add_space(6.0);
                                Self::thin_divider(ui, pal);
                                ui.add_space(6.0);

                                for m in AppModule::SECONDARY {
                                    if Self::drawer_item(
                                        ui,
                                        m.icon(),
                                        m.header_title(lang),
                                        self.current_module == m,
                                        pal,
                                    ) {
                                        self.navigate_to(m);
                                    }
                                }

                                ui.add_space(6.0);
                                Self::thin_divider(ui, pal);
                                ui.add_space(6.0);

                                if Self::drawer_item(
                                    ui,
                                    Icon::Paste,
                                    lang.pick("Batch downloads", "Downloads em lote"),
                                    false,
                                    pal,
                                ) {
                                    self.is_drawer_open = false;
                                    self.active_modal = Some(ModalKind::BatchDownloads);
                                }
                                let sched_label = {
                                    let cnt = self
                                        .scheduled_items
                                        .iter()
                                        .filter(|s| s.status == "pending")
                                        .count();
                                    let base = lang.pick(
                                        "Scheduled downloads",
                                        "Downloads agendados",
                                    );
                                    if cnt > 0 {
                                        format!("{base} ({cnt})")
                                    } else {
                                        base.to_string()
                                    }
                                };
                                if Self::drawer_item(ui, Icon::Clock, &sched_label, false, pal) {
                                    self.is_drawer_open = false;
                                    self.active_modal = Some(ModalKind::ScheduledList);
                                }
                                if Self::drawer_item(
                                    ui,
                                    Icon::QrCode,
                                    lang.pick("Share with mobile", "Compartilhar no celular"),
                                    false,
                                    pal,
                                ) {
                                    self.is_drawer_open = false;
                                    let target = if !self.url_input.trim().is_empty() {
                                        self.url_input.trim().to_string()
                                    } else {
                                        self.display_save_path()
                                    };
                                    self.active_modal = Some(ModalKind::QrShare(target));
                                }
                                if Self::drawer_item(
                                    ui,
                                    Icon::Cast,
                                    lang.pick("Cast to...", "Transmitir para..."),
                                    false,
                                    pal,
                                ) {
                                    self.is_drawer_open = false;
                                    let sample = self
                                        .library_items
                                        .first()
                                        .map(|i| i.name.clone())
                                        .unwrap_or_else(|| "Library Media".into());
                                    self.active_modal = Some(ModalKind::CastTo(sample));
                                }

                                ui.add_space(6.0);
                                Self::thin_divider(ui, pal);
                                ui.add_space(6.0);

                                if Self::drawer_item(
                                    ui,
                                    Icon::Info,
                                    lang.pick("Diagnostics & Engines", "Diagnostico e Motores"),
                                    false,
                                    pal,
                                ) {
                                    self.is_drawer_open = false;
                                    self.active_modal = Some(ModalKind::Diagnostics);
                                }
                                if Self::drawer_item(
                                    ui,
                                    Icon::Info,
                                    lang.pick("About", "Sobre"),
                                    false,
                                    pal,
                                ) {
                                    self.is_drawer_open = false;
                                    self.active_modal = Some(ModalKind::About);
                                }
                            });
                    });
            });
    }

    fn draw_modals(&mut self, ctx: &egui::Context, pal: &Palette) {
        let Some(modal) = self.active_modal.clone() else {
            return;
        };
        let lang = self.lang();
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("modal_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (r, _) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    r,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 155),
                );
            });

        let mut close_modal = false;
        let title = match &modal {
            ModalKind::About => lang.pick("About Media Catcher Studio", "Sobre o Media Catcher Studio"),
            ModalKind::BatchDownloads => lang.pick("Batch Downloads", "Downloads em Lote"),
            ModalKind::ScheduleNew => lang.pick("Schedule Download", "Agendar Download"),
            ModalKind::ScheduledList => lang.pick("Scheduled Downloads", "Downloads Agendados"),
            ModalKind::Diagnostics => lang.pick("System Diagnostics & Engines", "Diagnostico do Sistema e Motores"),
            ModalKind::NetworkTest => lang.pick("Internet Connection Test", "Teste de Conexao com a Internet"),
            ModalKind::QrShare(_) => lang.pick("Share with Mobile (LAN QR)", "Compartilhar no Celular (QR na Rede)"),
            ModalKind::CastTo(_) => lang.pick("Cast to DLNA / UPnP Device", "Transmitir para Dispositivo DLNA / UPnP"),
            ModalKind::CloseConfirm => lang.pick("Quit Application?", "Sair do Aplicativo?"),
        };

        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::NONE
                    .fill(pal.card)
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(20))
                    .stroke(Stroke::new(1.0_f32, pal.control_border)),
            )
            .show(ctx, |ui| {
                ui.set_width(500.0);
                match modal {
                    ModalKind::About => {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                            icons::paint_app_emblem(ui.painter(), r, pal.accent);
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new("Media Catcher Studio")
                                        .size(19.0)
                                        .strong(),
                                );
                                ui.label(
                                    egui::RichText::new(lang.pick(
                                        "Version 1.0.0 - Native Desktop Media Suite",
                                        "Versao 1.0.0 - Suite Nativa de Midia para Desktop",
                                    ))
                                    .size(12.0)
                                    .color(pal.text_2),
                                );
                            });
                        });
                        ui.add_space(12.0);
                        theme::card_frame(pal, 12).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(format!(
                                "{}: {} ({})",
                                lang.pick("Platform", "Plataforma"),
                                std::env::consts::OS,
                                std::env::consts::ARCH
                            ));
                            ui.add_space(4.0);
                            ui.label(format!(
                                "FFmpeg: {}",
                                if self.runtime_tools.ffmpeg_path.is_some() {
                                    &self.runtime_tools.ffmpeg_version
                                } else {
                                    lang.pick("Not found in bin/ or PATH", "Nao encontrado em bin/ ou PATH")
                                }
                            ));
                            ui.add_space(4.0);
                            ui.label(format!(
                                "yt-dlp: {}",
                                if self.runtime_tools.ytdlp_path.is_some() {
                                    &self.runtime_tools.ytdlp_version
                                } else {
                                    lang.pick("Not installed (1-Click available)", "Nao instalado (1-Clique disponivel)")
                                }
                            ));
                            ui.add_space(4.0);
                            ui.label(format!(
                                "{}: {}",
                                lang.pick("Built-in conversion profiles", "Perfis integrados de conversao"),
                                self.profiles.len()
                            ));
                        });
                        ui.add_space(12.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(lang.pick("Close", "Fechar"))
                                            .color(Color32::WHITE)
                                            .strong(),
                                    )
                                    .fill(pal.accent)
                                    .min_size(Vec2::new(90.0, 36.0)),
                                )
                                .clicked()
                            {
                                close_modal = true;
                            }
                        });
                    }
                    ModalKind::BatchDownloads => {
                        ui.label(
                            egui::RichText::new(lang.pick(
                                "Paste one URL or magnet link per line, or load links from a text file:",
                                "Cole uma URL ou link magnet por linha, ou importe de um arquivo:",
                            ))
                            .size(12.5)
                            .color(pal.text_2),
                        );
                        ui.add_space(8.0);
                        ui.add(
                            egui::TextEdit::multiline(&mut self.batch_text_input)
                                .desired_rows(7)
                                .desired_width(f32::INFINITY)
                                .hint_text("https://example.com/video1.mp4\nhttps://example.com/video2.mp4"),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if theme::tool_button(
                                ui,
                                Some(Icon::FolderOpen),
                                lang.pick("Import .txt / .m3u", "Importar .txt / .m3u"),
                                false,
                                pal,
                            )
                            .clicked()
                            {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter("URL lists", &["txt", "m3u", "csv"])
                                    .pick_file()
                                {
                                    if let Ok(content) = std::fs::read_to_string(path) {
                                        self.batch_text_input = content;
                                    }
                                }
                            }
                            ui.checkbox(
                                &mut self.batch_audio_only,
                                lang.pick("Extract audio only (MP3)", "Extrair somente audio (MP3)"),
                            );
                        });
                        let urls: Vec<String> = self
                            .batch_text_input
                            .lines()
                            .map(str::trim)
                            .filter(|l| {
                                l.starts_with("http://")
                                    || l.starts_with("https://")
                                    || l.starts_with("magnet:?")
                            })
                            .map(str::to_string)
                            .collect();
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} {}",
                                    urls.len(),
                                    lang.pick("valid link(s) detected", "link(s) valido(s) detectado(s)")
                                ))
                                .size(12.0)
                                .color(pal.text_2),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add_enabled(
                                        !urls.is_empty(),
                                        egui::Button::new(
                                            egui::RichText::new(format!(
                                                "{} ({})",
                                                lang.pick("Queue downloads", "Enfileirar downloads"),
                                                urls.len()
                                            ))
                                            .color(Color32::WHITE)
                                            .strong(),
                                        )
                                        .fill(pal.accent)
                                        .min_size(Vec2::new(150.0, 36.0)),
                                    )
                                    .clicked()
                                {
                                    let cap = if self.settings.license_tier == "free" {
                                        10usize
                                    } else {
                                        urls.len()
                                    };
                                    let ao = self.batch_audio_only;
                                    for u in urls.into_iter().take(cap) {
                                        self.enqueue_download(&u, ao, None);
                                    }
                                    self.batch_text_input.clear();
                                    self.navigate_to(AppModule::Downloader);
                                    close_modal = true;
                                }
                                if theme::tool_button(
                                    ui,
                                    None,
                                    lang.pick("Cancel", "Cancelar"),
                                    false,
                                    pal,
                                )
                                .clicked()
                                {
                                    close_modal = true;
                                }
                            });
                        });
                    }
                    ModalKind::ScheduleNew => {
                        ui.label(lang.pick("URL to schedule:", "URL para agendar:"));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.sched_url_input)
                                .desired_width(f32::INFINITY)
                                .hint_text("https://..."),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(lang.pick("Start after (minutes):", "Iniciar apos (minutos):"));
                            ui.add(
                                egui::DragValue::new(&mut self.sched_delay_minutes).range(1..=1440),
                            );
                            ui.add_space(12.0);
                            ui.label(lang.pick("Recurrence:", "Recorrencia:"));
                            egui::ComboBox::from_id_salt("sched_rec_cb")
                                .selected_text(&self.sched_recurrence)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.sched_recurrence,
                                        "once".into(),
                                        lang.pick("Once", "Uma vez"),
                                    );
                                    ui.selectable_value(
                                        &mut self.sched_recurrence,
                                        "daily".into(),
                                        lang.pick("Daily", "Diario"),
                                    );
                                    ui.selectable_value(
                                        &mut self.sched_recurrence,
                                        "weekly".into(),
                                        lang.pick("Weekly", "Semanal"),
                                    );
                                });
                        });
                        ui.add_space(6.0);
                        ui.checkbox(
                            &mut self.sched_audio_only,
                            lang.pick("Download as audio only (MP3)", "Baixar somente audio (MP3)"),
                        );
                        ui.add_space(12.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_enabled(
                                    !self.sched_url_input.trim().is_empty(),
                                    egui::Button::new(
                                        egui::RichText::new(lang.pick("Schedule", "Agendar"))
                                            .color(Color32::WHITE)
                                            .strong(),
                                    )
                                    .fill(pal.accent)
                                    .min_size(Vec2::new(110.0, 36.0)),
                                )
                                .clicked()
                            {
                                let id = self.next_id;
                                self.next_id += 1;
                                let delay_sec = (self.sched_delay_minutes as u64) * 60;
                                let prof_name = if self.selected_profile_idx > 0 {
                                    self.profiles
                                        .get(self.selected_profile_idx - 1)
                                        .map(|p| p.name.clone())
                                        .unwrap_or_default()
                                } else {
                                    String::new()
                                };
                                self.scheduled_items.push(ScheduledDownload {
                                    id,
                                    url: self.sched_url_input.trim().to_string(),
                                    title: self.sched_url_input.trim().to_string(),
                                    scheduled_in_seconds: delay_sec,
                                    fire_at_epoch_sec: backend::now_epoch_secs() + delay_sec,
                                    recurrence: self.sched_recurrence.clone(),
                                    audio_only: self.sched_audio_only,
                                    profile_name: prof_name,
                                    save_path: self.settings.default_save_path.clone(),
                                    status: "pending".into(),
                                });
                                backend::save_scheduled(&self.scheduled_items);
                                self.show_toast(lang.pick(
                                    "Download scheduled.",
                                    "Download agendado.",
                                ));
                                close_modal = true;
                            }
                            if theme::tool_button(
                                ui,
                                None,
                                lang.pick("Cancel", "Cancelar"),
                                false,
                                pal,
                            )
                            .clicked()
                            {
                                close_modal = true;
                            }
                        });
                    }
                    ModalKind::ScheduledList => {
                        if self.scheduled_items.is_empty() {
                            ui.label(
                                egui::RichText::new(lang.pick(
                                    "No scheduled downloads yet.",
                                    "Nenhum download agendado ainda.",
                                ))
                                .color(pal.text_2),
                            );
                        } else {
                            let mut fire_now_id = None;
                            let mut remove_id = None;
                            egui::ScrollArea::vertical()
                                .max_height(260.0)
                                .show(ui, |ui| {
                                    for item in &mut self.scheduled_items {
                                        egui::Frame::NONE
                                            .fill(pal.surface)
                                            .corner_radius(CornerRadius::same(8))
                                            .inner_margin(Margin::same(10))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.vertical(|ui| {
                                                        ui.label(
                                                            egui::RichText::new(&item.title).strong(),
                                                        );
                                                        ui.label(
                                                            egui::RichText::new(format!(
                                                                "{} - status: {}",
                                                                item.recurrence, item.status
                                                            ))
                                                            .size(11.0)
                                                            .color(pal.text_2),
                                                        );
                                                    });
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            if theme::tool_button(
                                                                ui,
                                                                Some(Icon::Trash),
                                                                lang.pick("Remove", "Remover"),
                                                                false,
                                                                pal,
                                                            )
                                                            .clicked()
                                                            {
                                                                remove_id = Some(item.id);
                                                            }
                                                            if item.status == "pending"
                                                                && theme::tool_button(
                                                                    ui,
                                                                    Some(Icon::Play),
                                                                    lang.pick("Fire now", "Iniciar agora"),
                                                                    false,
                                                                    pal,
                                                                )
                                                                .clicked()
                                                            {
                                                                fire_now_id = Some(item.id);
                                                            }
                                                        },
                                                    );
                                                });
                                            });
                                        ui.add_space(4.0);
                                    }
                                });
                            if let Some(fid) = fire_now_id {
                                if let Some(it) =
                                    self.scheduled_items.iter_mut().find(|s| s.id == fid)
                                {
                                    let u = it.url.clone();
                                    let ao = it.audio_only;
                                    let p = if it.profile_name.is_empty() {
                                        None
                                    } else {
                                        Some(it.profile_name.clone())
                                    };
                                    it.status = "done".into();
                                    backend::save_scheduled(&self.scheduled_items);
                                    self.enqueue_download(&u, ao, p);
                                }
                            }
                            if let Some(rid) = remove_id {
                                self.scheduled_items.retain(|s| s.id != rid);
                                backend::save_scheduled(&self.scheduled_items);
                            }
                        }
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if theme::tool_button(
                                ui,
                                Some(Icon::Clock),
                                lang.pick("Add scheduled URL", "Agendar nova URL"),
                                false,
                                pal,
                            )
                            .clicked()
                            {
                                self.sched_url_input = self.url_input.clone();
                                self.active_modal = Some(ModalKind::ScheduleNew);
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::tool_button(
                                    ui,
                                    None,
                                    lang.pick("Close", "Fechar"),
                                    true,
                                    pal,
                                )
                                .clicked()
                                {
                                    close_modal = true;
                                }
                            });
                        });
                    }
                    ModalKind::Diagnostics => {
                        let save_writable =
                            std::fs::create_dir_all(&self.settings.default_save_path).is_ok();
                        let sample_ws =
                            b"{\"event\":\"share:ready\",\"protocol\":\"ws-v13\",\"utf8\":true}";
                        let mask_key = [0x37, 0xfa, 0x21, 0x3d];
                        let mut framed = backend::ws_mask_frame(sample_ws, mask_key);
                        backend::ws_unmask_in_place(&mut framed, mask_key);
                        let ws_codec_ok =
                            framed.as_slice() == sample_ws && backend::ws_is_valid_utf8(&framed);
                        let mut utp_probe = backend::UtpSessionState::new_connect(0x4100, 1500);
                        let syn_hdr = utp_probe.build_syn_packet();
                        let utp_detail = format!(
                            "SYN {}B - pkt {}B - LEDBAT {}ms - RTO {}ms - MTU floor {}B",
                            syn_hdr.len(),
                            utp_probe.packet_size,
                            backend::UTP_LEDBAT_TARGET_DELAY_US / 1000,
                            utp_probe.rto_timeout_ms,
                            backend::UTP_MTU_FLOOR_BYTES
                        );
                        let model_present =
                            backend::resolve_whisper_model_path(&self.settings.whisper_model_size)
                                .is_some();
                        let whisper_detail = format!(
                            "CLI: {} | ggml-{}.bin: {}",
                            if self.runtime_tools.whisper_path.is_some() {
                                "OK"
                            } else {
                                lang.pick("not in bin/", "ausente em bin/")
                            },
                            self.settings.whisper_model_size,
                            if model_present {
                                "OK"
                            } else {
                                lang.pick("missing", "ausente")
                            }
                        );
                        let aria_detail = if self.runtime_tools.aria2c_path.is_some() {
                            self.runtime_tools.aria2c_version.clone()
                        } else {
                            lang.pick(
                                "Optional - place aria2c in bin/ or PATH for magnet torrents",
                                "Opcional - coloque aria2c em bin/ ou PATH para torrents magnet",
                            )
                            .into()
                        };
                        let disp_save = self.display_save_path();

                        for (label, ok, detail) in [
                            (
                                lang.pick("FFmpeg media engine", "Motor de midia FFmpeg"),
                                self.runtime_tools.ffmpeg_path.is_some(),
                                if self.runtime_tools.ffmpeg_path.is_some() {
                                    self.runtime_tools.ffmpeg_version.as_str()
                                } else {
                                    lang.pick("Not detected in bin/ or PATH", "Nao detectado em bin/ ou PATH")
                                },
                            ),
                            (
                                lang.pick("yt-dlp video site extractor", "Extrator de sites yt-dlp"),
                                self.runtime_tools.ytdlp_path.is_some(),
                                if self.runtime_tools.ytdlp_path.is_some() {
                                    self.runtime_tools.ytdlp_version.as_str()
                                } else {
                                    lang.pick(
                                        "Not installed - click 1-Click Install below",
                                        "Nao instalado - clique em Instalar em 1-Clique abaixo",
                                    )
                                },
                            ),
                            (
                                lang.pick("Whisper speech transcription", "Transcricao de voz Whisper"),
                                self.runtime_tools.whisper_path.is_some() && model_present,
                                whisper_detail.as_str(),
                            ),
                            (
                                lang.pick("aria2c BitTorrent engine", "Motor BitTorrent aria2c"),
                                self.runtime_tools.aria2c_path.is_some(),
                                aria_detail.as_str(),
                            ),
                            (
                                lang.pick("uTP LEDBAT & WebSocket engines", "Motores nativos uTP LEDBAT e WebSocket"),
                                ws_codec_ok,
                                utp_detail.as_str(),
                            ),
                            (
                                lang.pick("Save folder writable", "Pasta de destino gravavel"),
                                save_writable,
                                disp_save.as_str(),
                            ),
                        ] {
                            egui::Frame::NONE
                                .fill(pal.surface)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(9))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let col = if ok { pal.success } else { pal.warning };
                                        let (ic_r, _) =
                                            ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                        icons::paint_icon(
                                            ui.painter(),
                                            ic_r,
                                            if ok { Icon::Check } else { Icon::Info },
                                            14.0,
                                            col,
                                        );
                                        ui.add_space(4.0);
                                        ui.vertical(|ui| {
                                            ui.label(egui::RichText::new(label).strong());
                                            ui.label(
                                                egui::RichText::new(detail)
                                                    .size(11.0)
                                                    .color(pal.text_2),
                                            );
                                        });
                                    });
                                });
                            ui.add_space(5.0);
                        }

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if self.runtime_tools.ytdlp_path.is_none() {
                                if ui
                                    .add_enabled(
                                        !self.ytdlp_installing,
                                        egui::Button::new(
                                            egui::RichText::new(if self.ytdlp_installing {
                                                lang.pick("Installing yt-dlp...", "Instalando yt-dlp...")
                                            } else {
                                                lang.pick(
                                                    "Install yt-dlp Engine (1-Click)",
                                                    "Instalar Motor yt-dlp (1-Clique)",
                                                )
                                            })
                                            .color(Color32::WHITE)
                                            .strong(),
                                        )
                                        .fill(pal.accent)
                                        .corner_radius(CornerRadius::same(8)),
                                    )
                                    .clicked()
                                {
                                    self.start_ytdlp_one_click_install();
                                }
                            }
                            if theme::tool_button(
                                ui,
                                Some(Icon::Refresh),
                                lang.pick("Re-scan bin/ & PATH", "Reescanear bin/ e PATH"),
                                false,
                                pal,
                            )
                            .clicked()
                            {
                                self.runtime_tools = backend::probe_runtime_tools();
                                self.refresh_devices();
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::tool_button(
                                    ui,
                                    None,
                                    lang.pick("Close", "Fechar"),
                                    true,
                                    pal,
                                )
                                .clicked()
                                {
                                    close_modal = true;
                                }
                            });
                        });
                    }
                    ModalKind::NetworkTest => {
                        ui.label(&self.net_test_status);
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(
                                    !self.net_test_running,
                                    egui::Button::new(
                                        egui::RichText::new(if self.net_test_running {
                                            lang.pick("Testing...", "Testando...")
                                        } else {
                                            lang.pick("Run Test", "Executar Teste")
                                        })
                                        .color(Color32::WHITE)
                                        .strong(),
                                    )
                                    .fill(pal.accent)
                                    .min_size(Vec2::new(120.0, 34.0)),
                                )
                                .clicked()
                            {
                                self.net_test_running = true;
                                self.net_test_status = lang
                                    .pick(
                                        "Testing HTTPS reachability...",
                                        "Testando conectividade HTTPS...",
                                    )
                                    .into();
                                backend::spawn_network_test(lang, self.worker_tx.clone());
                            }
                            if theme::tool_button(
                                ui,
                                None,
                                lang.pick("Close", "Fechar"),
                                false,
                                pal,
                            )
                            .clicked()
                            {
                                close_modal = true;
                            }
                        });
                    }
                    ModalKind::QrShare(target) => {
                        let valid_utf8 = backend::ws_is_valid_utf8(target.as_bytes());
                        let masked_token =
                            backend::ws_mask_frame(target.as_bytes(), [0x5a, 0xa5, 0x3c, 0xc3]);
                        ui.label(lang.pick(
                            "Local network share target:",
                            "Destino de compartilhamento na rede local:",
                        ));
                        ui.label(egui::RichText::new(&target).size(12.0).color(pal.accent_light));
                        ui.label(
                            egui::RichText::new(format!(
                                "WebSocket frame ready ({}B masked - UTF-8 valid: {})",
                                masked_token.len(),
                                if valid_utf8 { "yes" } else { "no" }
                            ))
                            .size(11.0)
                            .color(pal.text_2),
                        );
                        ui.add_space(10.0);
                        ui.vertical_centered(|ui| {
                            let (qr_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(132.0), Sense::hover());
                            ui.painter()
                                .rect_filled(qr_rect, CornerRadius::same(8), Color32::WHITE);
                            let cell = 10.0;
                            let origin = qr_rect.min + Vec2::splat(11.0);
                            for row in 0..11 {
                                for col in 0..11 {
                                    let finder = (row < 3 && col < 3)
                                        || (row < 3 && col >= 8)
                                        || (row >= 8 && col < 3);
                                    let hash_bit =
                                        ((row * 31 + col * 17 + target.len()) % 3) == 0;
                                    if finder || hash_bit {
                                        let r = Rect::from_min_size(
                                            origin
                                                + Vec2::new(col as f32 * cell, row as f32 * cell),
                                            Vec2::splat(cell - 1.0),
                                        );
                                        ui.painter().rect_filled(
                                            r,
                                            CornerRadius::same(1),
                                            Color32::from_rgb(20, 19, 32),
                                        );
                                    }
                                }
                            }
                        });
                        ui.add_space(10.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::tool_button(
                                ui,
                                None,
                                lang.pick("Close", "Fechar"),
                                true,
                                pal,
                            )
                            .clicked()
                            {
                                close_modal = true;
                            }
                        });
                    }
                    ModalKind::CastTo(item_name) => {
                        ui.horizontal(|ui| {
                            let (badge_r, _) =
                                ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                            ui.painter()
                                .circle_filled(badge_r.center(), 16.0, pal.module_cast);
                            icons::paint_icon(
                                ui.painter(),
                                badge_r,
                                Icon::Cast,
                                17.0,
                                Color32::WHITE,
                            );
                            ui.add_space(6.0);
                            ui.label(format!(
                                "{} \"{item_name}\"...",
                                lang.pick(
                                    "Searching LAN for DLNA / UPnP renderers for",
                                    "Procurando dispositivos DLNA / UPnP na rede para"
                                )
                            ));
                        });
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(lang.pick(
                                "Ensure your Smart TV or speaker is connected to the same local Wi-Fi network.",
                                "Verifique se sua Smart TV ou caixa de som esta conectada na mesma rede Wi-Fi local.",
                            ))
                            .size(12.0)
                            .color(pal.text_2),
                        );
                        ui.add_space(12.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::tool_button(
                                ui,
                                None,
                                lang.pick("Close", "Fechar"),
                                true,
                                pal,
                            )
                            .clicked()
                            {
                                close_modal = true;
                            }
                        });
                    }
                    ModalKind::CloseConfirm => {
                        ui.label(lang.pick(
                            "Are you sure you want to quit Media Catcher Studio?",
                            "Tem certeza de que deseja fechar o Media Catcher Studio?",
                        ));
                        ui.add_space(14.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(lang.pick("Quit", "Sair"))
                                            .color(Color32::WHITE)
                                            .strong(),
                                    )
                                    .fill(pal.danger)
                                    .min_size(Vec2::new(90.0, 34.0)),
                                )
                                .clicked()
                            {
                                self.allow_immediate_close = true;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            if theme::tool_button(
                                ui,
                                None,
                                lang.pick("Keep running", "Continuar aberto"),
                                false,
                                pal,
                            )
                            .clicked()
                            {
                                close_modal = true;
                            }
                        });
                    }
                }
            });

        if close_modal {
            self.active_modal = None;
        }
    }

    fn draw_toast(&mut self, ctx: &egui::Context, pal: &Palette) {
        let Some((ref text, when)) = self.toast_message else {
            return;
        };
        if when.elapsed() > Duration::from_secs(5) {
            self.toast_message = None;
            return;
        }
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("toast_banner"))
            .order(egui::Order::Tooltip)
            .fixed_pos(Pos2::new(screen.right() - 380.0, screen.bottom() - 74.0))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.card)
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 10))
                    .stroke(Stroke::new(1.0_f32, pal.accent))
                    .show(ui, |ui| {
                        ui.set_max_width(350.0);
                        ui.label(egui::RichText::new(text).size(12.5).color(pal.text));
                    });
            });
    }

    fn thin_divider(ui: &mut egui::Ui, pal: &Palette) {
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::ZERO, pal.divider);
    }

    fn menu_row_btn(ui: &mut egui::Ui, icon: Icon, label: &str, pal: &Palette) -> bool {
        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), pal.hover_bg);
        }
        let ic_rect = Rect::from_center_size(
            Pos2::new(rect.left() + 18.0, rect.center().y),
            Vec2::splat(18.0),
        );
        icons::paint_icon(ui.painter(), ic_rect, icon, 17.0, pal.text);
        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            egui::FontId::proportional(13.5),
            pal.text,
        );
        ui.painter().galley(
            Pos2::new(rect.left() + 38.0, rect.center().y - galley.size().y * 0.5),
            galley,
            pal.text,
        );
        resp.clicked()
    }

    fn drawer_item(
        ui: &mut egui::Ui,
        icon: Icon,
        label: &str,
        active: bool,
        pal: &Palette,
    ) -> bool {
        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
        if active {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), pal.selection_bg);
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), pal.hover_bg);
        }
        let ic_rect = Rect::from_center_size(
            Pos2::new(rect.left() + 20.0, rect.center().y),
            Vec2::splat(20.0),
        );
        icons::paint_icon(ui.painter(), ic_rect, icon, 19.0, pal.text);
        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            egui::FontId::proportional(14.0),
            pal.text,
        );
        ui.painter().galley(
            Pos2::new(rect.left() + 46.0, rect.center().y - galley.size().y * 0.5),
            galley,
            pal.text,
        );
        resp.clicked()
    }
}

impl eframe::App for MediaCatcherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(target_path) = self.screenshot_target.clone() {
            let mut captured = None;
            ctx.input(|i| {
                for event in &i.raw.events {
                    if let egui::Event::Screenshot { image, .. } = event {
                        captured = Some(Arc::clone(image));
                    }
                }
            });
            if let Some(img) = captured {
                if let Some(parent) = target_path.parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                }
                let [w, h] = img.size;
                let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, rgba) {
                    let _ = buf.save(&target_path);
                }
                self.screenshot_target = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }

        self.process_background_events();
        self.handle_keyboard_shortcuts(ctx);

        let pal = self.palette();

        self.draw_top_bar(ctx, &pal);
        self.draw_status_bar(ctx, &pal);
        self.draw_left_rail(ctx, &pal);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(pal.window_bg).inner_margin(Margin::same(8)))
            .show(ctx, |ui| match self.current_module {
                AppModule::Downloader => crate::views::draw_downloader(self, ui, &pal),
                AppModule::Library => crate::views::draw_library(self, ui, &pal),
                AppModule::Converter => crate::views::draw_converter(self, ui, &pal),
                AppModule::Recorder => crate::views::draw_screen_recorder(self, ui, &pal),
                AppModule::Audio => crate::views::draw_audio_capture(self, ui, &pal),
                AppModule::Device => crate::views::draw_device_capture(self, ui, &pal),
                AppModule::LinkHistory => crate::views::draw_link_history(self, ui, &pal),
                AppModule::Settings => crate::views::draw_settings(self, ctx, ui, &pal),
            });

        self.draw_overflow_popover(ctx, &pal);
        self.draw_drawer(ctx, &pal);
        self.draw_modals(ctx, &pal);
        self.draw_toast(ctx, &pal);

        let has_live_work = self.active_recording.is_some()
            || self.ytdlp_installing
            || self.whisper_downloading_model.is_some()
            || self.downloads.iter().any(|d| {
                matches!(
                    d.status,
                    DownloadStatus::Downloading | DownloadStatus::RetryPending
                )
            })
            || self
                .converter_tasks
                .iter()
                .any(|t| matches!(t.status, TaskStatus::Starting | TaskStatus::Running));
        if has_live_work {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        if self.screenshot_target.is_none()
            && !self.allow_immediate_close
            && self.settings.confirm_on_close
            && has_live_work
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.active_modal = Some(ModalKind::CloseConfirm);
        }

        if self.screenshot_target.is_some() {
            self.frame_count += 1;
            if self.frame_count >= 120 && !self.screenshot_requested {
                self.screenshot_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::UserData::default(),
                ));
            } else if self.frame_count > 130 && self.frame_count % 15 == 0 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::UserData::default(),
                ));
            }
            ctx.request_repaint();
        }
    }
}
