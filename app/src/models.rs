use crate::i18n::Lang;
use crate::icons::Icon;
use crate::theme::Palette;
use egui::Color32;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppModule {
    Downloader,
    Library,
    Converter,
    Recorder,
    Audio,
    Device,
    LinkHistory,
    Settings,
}

impl AppModule {
    pub const PRIMARY: [AppModule; 6] = [
        AppModule::Downloader,
        AppModule::Library,
        AppModule::Converter,
        AppModule::Recorder,
        AppModule::Audio,
        AppModule::Device,
    ];

    pub const SECONDARY: [AppModule; 2] = [AppModule::LinkHistory, AppModule::Settings];

    pub fn title(self, lang: Lang) -> &'static str {
        match self {
            Self::Downloader => lang.pick("Downloader", "Downloads"),
            Self::Library => lang.pick("My Library", "Biblioteca"),
            Self::Converter => lang.pick("Video Converter", "Conversor"),
            Self::Recorder => lang.pick("Screen Recorder", "Gravar Tela"),
            Self::Audio => lang.pick("Audio Capture", "Audio"),
            Self::Device => lang.pick("Device Capture", "Camera"),
            Self::LinkHistory => lang.pick("Link History", "Historico de Links"),
            Self::Settings => lang.pick("Settings", "Configuracoes"),
        }
    }

    pub fn header_title(self, lang: Lang) -> &'static str {
        match self {
            Self::Downloader => lang.pick("Downloader", "Gerenciador de Downloads"),
            Self::Library => lang.pick("My Library", "Minha Biblioteca"),
            Self::Converter => lang.pick("Video Converter", "Conversor de Video"),
            Self::Recorder => lang.pick("Screen Recorder", "Gravador de Tela"),
            Self::Audio => lang.pick("Audio Capture", "Captura de Audio"),
            Self::Device => lang.pick("Device Capture", "Captura de Dispositivo"),
            Self::LinkHistory => lang.pick("Link History", "Historico de Links"),
            Self::Settings => lang.pick("Settings", "Configuracoes"),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Downloader => Icon::CloudDownload,
            Self::Library => Icon::Library,
            Self::Converter => Icon::Video,
            Self::Recorder => Icon::Monitor,
            Self::Audio => Icon::Microphone,
            Self::Device => Icon::Camera,
            Self::LinkHistory => Icon::Clock,
            Self::Settings => Icon::Settings,
        }
    }

    pub fn accent(self, pal: &Palette) -> Color32 {
        match self {
            Self::Downloader => pal.accent,
            Self::Library => pal.module_library,
            Self::Converter => pal.module_converter,
            Self::Recorder => pal.module_recorder,
            Self::Audio => pal.module_audio,
            Self::Device => pal.module_device,
            Self::LinkHistory | Self::Settings => pal.accent,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DownloadQuality {
    #[default]
    Best,
    P1080,
    P720,
    P480,
    AudioMp3_320,
}

impl DownloadQuality {
    pub const ALL: [DownloadQuality; 5] = [
        Self::Best,
        Self::P1080,
        Self::P720,
        Self::P480,
        Self::AudioMp3_320,
    ];

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Best => lang.pick("Best / 4K", "Melhor / 4K"),
            Self::P1080 => "1080p",
            Self::P720 => "720p",
            Self::P480 => "480p",
            Self::AudioMp3_320 => lang.pick("Audio Only (MP3 320k)", "Somente Audio (MP3 320k)"),
        }
    }

    pub fn is_audio_only(self) -> bool {
        matches!(self, Self::AudioMp3_320)
    }

    pub fn apply_ytdlp_args(self, args: &mut Vec<String>, force_audio_only: bool, community_cap_1439: bool) {
        if force_audio_only || self.is_audio_only() {
            args.extend([
                "-x".to_string(),
                "--audio-format".to_string(),
                "mp3".to_string(),
                "--audio-quality".to_string(),
                "320K".to_string(),
            ]);
            return;
        }
        let selector = match self {
            Self::Best => {
                if community_cap_1439 {
                    "bestvideo[height<=1439]+bestaudio/best[height<=1439]/best"
                } else {
                    "bestvideo+bestaudio/best"
                }
            }
            Self::P1080 => "bestvideo[height<=1080]+bestaudio/best[height<=1080]/best",
            Self::P720 => "bestvideo[height<=720]+bestaudio/best[height<=720]/best",
            Self::P480 => "bestvideo[height<=480]+bestaudio/best[height<=480]/best",
            Self::AudioMp3_320 => "bestaudio/best",
        };
        args.push("-f".to_string());
        args.push(selector.to_string());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConverterTool {
    Multi,
    Mp3,
    Short,
    Join,
    Split,
    Resize,
    Chroma,
    AudioTrack,
    Meme,
    Transcribe,
    Tts,
}

impl ConverterTool {
    pub const ALL: [ConverterTool; 11] = [
        Self::Multi,
        Self::Mp3,
        Self::Short,
        Self::Join,
        Self::Split,
        Self::Resize,
        Self::Chroma,
        Self::AudioTrack,
        Self::Meme,
        Self::Transcribe,
        Self::Tts,
    ];

    pub fn name(self, lang: Lang) -> &'static str {
        match self {
            Self::Multi => lang.pick("Convert", "Converter"),
            Self::Mp3 => lang.pick("Extract MP3", "Extrair MP3"),
            Self::Short => lang.pick("Short / Reel", "Short / Reel"),
            Self::Join => lang.pick("Join", "Juntar"),
            Self::Split => lang.pick("Split", "Cortar"),
            Self::Resize => lang.pick("Resize", "Redimensionar"),
            Self::Chroma => lang.pick("Chroma Key", "Chroma Key"),
            Self::AudioTrack => lang.pick("Audio Track", "Faixa de Audio"),
            Self::Meme => lang.pick("Meme", "Meme"),
            Self::Transcribe => lang.pick("Transcribe", "Transcrever"),
            Self::Tts => lang.pick("Text to Speech", "Texto em Voz"),
        }
    }

    pub fn description(self, lang: Lang) -> &'static str {
        match self {
            Self::Multi => lang.pick("Any format -> 23+ profiles", "Qualquer formato -> 23+ perfis"),
            Self::Mp3 => lang.pick("Rip audio track from media", "Extrair audio em alta qualidade"),
            Self::Short => lang.pick("Crop & trim for vertical video", "Recortar para video vertical"),
            Self::Join => lang.pick("Concatenate multiple clips", "Unir varios clipes em um so"),
            Self::Split => lang.pick("Trim a time range out of a clip", "Cortar trecho por tempo"),
            Self::Resize => lang.pick("Scale video to any resolution", "Alterar resolucao do video"),
            Self::Chroma => lang.pick("Replace greenscreen background", "Remover fundo verde"),
            Self::AudioTrack => lang.pick("Replace or mix audio into video", "Trocar ou mixar trilha de audio"),
            Self::Meme => lang.pick("Top / bottom Impact-font text", "Legendas superior e inferior"),
            Self::Transcribe => lang.pick("Speech -> subtitles", "Fala -> legendas SRT/VTT/TXT"),
            Self::Tts => lang.pick("Generate narration audio", "Sintetizar voz falada real"),
        }
    }

    pub fn empty_queue_label(self, lang: Lang) -> &'static str {
        match self {
            Self::Multi => lang.pick("No conversions yet.", "Nenhuma conversao ainda."),
            Self::Mp3 => lang.pick("No MP3 conversions yet.", "Nenhuma extracao MP3 ainda."),
            Self::Short => lang.pick("No shorts yet.", "Nenhum short criado ainda."),
            Self::Join => lang.pick("No join jobs yet.", "Nenhuma uniao de clipes ainda."),
            Self::Split => lang.pick("No split jobs yet.", "Nenhum corte realizado ainda."),
            Self::Resize => lang.pick("No resize jobs yet.", "Nenhum redimensionamento ainda."),
            Self::Chroma => lang.pick("No chroma-key jobs yet.", "Nenhum chroma key ainda."),
            Self::AudioTrack => lang.pick("No audio-track jobs yet.", "Nenhuma mixagem de audio ainda."),
            Self::Meme => lang.pick("No meme jobs yet.", "Nenhum meme renderizado ainda."),
            Self::Transcribe => lang.pick("No transcription jobs yet.", "Nenhuma transcricao ainda."),
            Self::Tts => lang.pick("No text-to-speech jobs yet.", "Nenhuma narracao gerada ainda."),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Multi => Icon::Video,
            Self::Mp3 => Icon::Music,
            Self::Short => Icon::Short,
            Self::Join => Icon::Join,
            Self::Split => Icon::Split,
            Self::Resize => Icon::Resize,
            Self::Chroma => Icon::Palette,
            Self::AudioTrack => Icon::Microphone,
            Self::Meme => Icon::Meme,
            Self::Transcribe => Icon::Subtitles,
            Self::Tts => Icon::Voice,
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Self::Multi => Color32::from_rgb(0xFF, 0x57, 0x22),
            Self::Mp3 => Color32::from_rgb(0xEF, 0x53, 0x50),
            Self::Short => Color32::from_rgb(0xFF, 0x80, 0xAB),
            Self::Join => Color32::from_rgb(0x42, 0xA5, 0xF5),
            Self::Split => Color32::from_rgb(0xAB, 0x47, 0xBC),
            Self::Resize => Color32::from_rgb(0x26, 0xA6, 0x9A),
            Self::Chroma => Color32::from_rgb(0x66, 0xBB, 0x6A),
            Self::AudioTrack => Color32::from_rgb(0xFF, 0xA7, 0x26),
            Self::Meme => Color32::from_rgb(0xFF, 0x70, 0x43),
            Self::Transcribe => Color32::from_rgb(0x5C, 0x6B, 0xC0),
            Self::Tts => Color32::from_rgb(0x7E, 0x57, 0xC2),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Appearance,
    Downloads,
    Network,
    Cast,
    Telegram,
    Transcription,
    License,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 8] = [
        Self::General,
        Self::Appearance,
        Self::Downloads,
        Self::Network,
        Self::Cast,
        Self::Telegram,
        Self::Transcription,
        Self::License,
    ];

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::General => lang.pick("General", "Geral"),
            Self::Appearance => lang.pick("Appearance", "Aparencia"),
            Self::Downloads => lang.pick("Downloads", "Downloads"),
            Self::Network => lang.pick("Network", "Rede"),
            Self::Cast => lang.pick("Cast", "Transmissao"),
            Self::Telegram => lang.pick("Telegram bot", "Bot Telegram"),
            Self::Transcription => lang.pick("Transcription", "Transcricao"),
            Self::License => lang.pick("License", "Licenca"),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::General => Icon::Settings,
            Self::Appearance => Icon::Palette,
            Self::Downloads => Icon::Download,
            Self::Network => Icon::Link,
            Self::Cast => Icon::Cast,
            Self::Telegram => Icon::Voice,
            Self::Transcription => Icon::Subtitles,
            Self::License => Icon::Check,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub language: String,
    pub dark_theme: bool,
    pub color_theme: usize,
    pub my_library_path: String,
    pub default_save_path: String,
    pub simultaneous_downloads: u32,
    pub simultaneous_conversions: u32,
    pub download_quality: DownloadQuality,
    pub allow_playlist: bool,
    pub restore_session: bool,
    pub use_proxy: bool,
    pub proxy_address: String,
    pub proxy_port: u16,
    pub dont_show_welcome_tip: bool,
    pub confirm_on_close: bool,
    pub default_transcription_language: String,
    pub whisper_model_size: String,
    pub whisper_diarize_default: bool,
    pub disable_links_history: bool,
    pub hide_output_profiles: bool,
    pub dont_show_downloads_dialog: bool,
    pub max_retries: u32,
    pub auto_retry_on_blocked: bool,
    pub auto_retry_delay_seconds: u32,
    pub auto_retry_max_attempts: u32,
    pub timeout_seconds: u32,
    pub sleep_interval_requests: u32,
    pub sleep_interval: u32,
    pub max_sleep_interval: u32,
    pub notify_on_complete: bool,
    pub notify_on_error: bool,
    pub notify_sound: bool,
    pub notify_style: String,
    pub auto_update_check: bool,
    pub auto_select_countdown_seconds: u32,
    pub show_windows_menu_bar: bool,
    pub enable_clipboard_monitor: bool,
    pub enable_mcp_server: bool,
    pub mcp_server_port: u16,
    pub upnp_receiver_enabled: bool,
    pub upnp_receiver_device_name: String,
    pub telegram_bot_enabled: bool,
    pub telegram_bot_token: String,
    pub telegram_notify_on_complete: bool,
    pub telegram_notify_on_error: bool,
    pub license_email: String,
    pub license_key: String,
    pub license_tier: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        let default_dir = crate::backend::default_media_directory();
        Self {
            language: "en".into(),
            dark_theme: true,
            color_theme: 0, // Pink (#E91E63) via HS[0]
            my_library_path: default_dir.clone(),
            default_save_path: default_dir,
            simultaneous_downloads: 4,
            simultaneous_conversions: 2,
            download_quality: DownloadQuality::Best,
            allow_playlist: false,
            restore_session: true,
            use_proxy: false,
            proxy_address: String::new(),
            proxy_port: 8080,
            dont_show_welcome_tip: false,
            confirm_on_close: true,
            default_transcription_language: "auto".into(),
            whisper_model_size: "base".into(),
            whisper_diarize_default: false,
            disable_links_history: false,
            hide_output_profiles: false,
            dont_show_downloads_dialog: false,
            max_retries: 5,
            auto_retry_on_blocked: true,
            auto_retry_delay_seconds: 180,
            auto_retry_max_attempts: 5,
            timeout_seconds: 30,
            sleep_interval_requests: 0,
            sleep_interval: 0,
            max_sleep_interval: 0,
            notify_on_complete: true,
            notify_on_error: true,
            notify_sound: true,
            notify_style: "both".into(),
            auto_update_check: true,
            auto_select_countdown_seconds: 45,
            show_windows_menu_bar: false,
            enable_clipboard_monitor: false,
            enable_mcp_server: false,
            mcp_server_port: 3845,
            upnp_receiver_enabled: false,
            upnp_receiver_device_name: "Media Catcher Receiver".into(),
            telegram_bot_enabled: false,
            telegram_bot_token: String::new(),
            telegram_notify_on_complete: true,
            telegram_notify_on_error: true,
            license_email: String::new(),
            license_key: String::new(),
            license_tier: "free".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversionProfile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub container: String,
    pub built_in: bool,
    pub video_codec: Option<String>,
    pub video_resolution: Option<String>,
    pub video_crf: Option<u32>,
    pub video_bitrate_kbps: Option<u32>,
    pub video_fps: Option<u32>,
    pub video_preset: Option<String>,
    pub pixel_format: Option<String>,
    pub video_filter: Option<String>,
    pub audio_codec: Option<String>,
    pub audio_bitrate_kbps: Option<u32>,
    pub audio_sample_rate: Option<u32>,
    pub audio_channels: Option<u32>,
    pub ffmpeg_target: Option<String>,
    pub extra_args: Vec<String>,
}

impl ConversionProfile {
    pub fn build_ffmpeg_args(
        &self,
        input_path: &str,
        output_path: &str,
        start_sec: f64,
        dur_sec: f64,
    ) -> Vec<String> {
        let mut args = vec!["-y".to_string(), "-hide_banner".to_string()];
        if start_sec > 0.0 {
            args.push("-ss".into());
            args.push(seconds_to_timecode(start_sec));
        }
        args.push("-i".into());
        args.push(input_path.into());

        if let Some(ref target) = self.ffmpeg_target {
            args.push("-target".into());
            args.push(target.clone());
            args.extend(self.extra_args.clone());
            args.push(output_path.into());
            return args;
        }

        if let Some(ref vcodec) = self.video_codec {
            args.push("-c:v".into());
            args.push(vcodec.clone());
            if let Some(vb) = self.video_bitrate_kbps {
                args.push("-b:v".into());
                args.push(format!("{vb}k"));
            }
            if let Some(crf) = self.video_crf {
                args.push("-crf".into());
                args.push(crf.to_string());
            }
            if let Some(ref preset) = self.video_preset {
                args.push("-preset".into());
                args.push(preset.clone());
            }
            if let Some(ref res) = self.video_resolution {
                args.push("-s".into());
                args.push(res.clone());
            }
            if let Some(fps) = self.video_fps {
                args.push("-r".into());
                args.push(fps.to_string());
            }
            if let Some(ref pix) = self.pixel_format {
                args.push("-pix_fmt".into());
                args.push(pix.clone());
            }
            if let Some(ref vf) = self.video_filter {
                args.push("-vf".into());
                args.push(vf.clone());
            }
        } else {
            args.push("-vn".into());
        }

        if let Some(ref acodec) = self.audio_codec {
            args.push("-c:a".into());
            args.push(acodec.clone());
            if let Some(ab) = self.audio_bitrate_kbps {
                args.push("-b:a".into());
                args.push(format!("{ab}k"));
            }
            if let Some(sr) = self.audio_sample_rate {
                args.push("-ar".into());
                args.push(sr.to_string());
            }
            if let Some(ch) = self.audio_channels {
                args.push("-ac".into());
                args.push(ch.to_string());
            }
        } else {
            args.push("-an".into());
        }

        if dur_sec > 0.0 {
            args.push("-t".into());
            args.push(seconds_to_timecode(dur_sec));
        }

        args.extend(self.extra_args.clone());
        let fmt = match self.container.as_str() {
            "m4a" => "ipod",
            "m2ts" => "mpegts",
            "mkv" => "matroska",
            other => other,
        };
        args.push("-f".into());
        args.push(fmt.into());
        args.push(output_path.into());
        args
    }
}

pub fn build_extract_mp3_args(
    input_path: &str,
    output_path: &str,
    bitrate_kbps: u32,
    normalize_loudness: bool,
    infer_tags: bool,
    stem: &str,
) -> Vec<String> {
    let mut args = vec![
        "-y".into(),
        "-hide_banner".into(),
        "-i".into(),
        input_path.into(),
        "-vn".into(),
        "-c:a".into(),
        "libmp3lame".into(),
        "-b:a".into(),
        format!("{bitrate_kbps}k"),
    ];
    if normalize_loudness {
        args.push("-af".into());
        args.push("loudnorm=I=-14:TP=-1.5:LRA=11".into());
    }
    if infer_tags {
        if let Some((artist, title)) = stem.split_once(" - ") {
            args.extend([
                "-metadata".into(),
                format!("artist={}", artist.trim()),
                "-metadata".into(),
                format!("title={}", title.trim()),
            ]);
        } else {
            args.extend(["-metadata".into(), format!("title={stem}")]);
        }
    }
    args.extend(["-write_id3v1".into(), "1".into(), output_path.into()]);
    args
}

pub fn build_short_args(
    input_path: &str,
    output_path: &str,
    aspect: &str,
    start_sec: f64,
    dur_sec: f64,
) -> Vec<String> {
    let (w, h) = match aspect {
        "1:1" => (1080, 1080),
        "4:5" => (1080, 1350),
        _ => (1080, 1920),
    };
    vec![
        "-y".into(),
        "-hide_banner".into(),
        "-ss".into(),
        start_sec.to_string(),
        "-t".into(),
        dur_sec.to_string(),
        "-i".into(),
        input_path.into(),
        "-vf".into(),
        format!("scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}"),
        "-c:a".into(),
        "copy".into(),
        output_path.into(),
    ]
}

pub fn build_split_args(input_path: &str, output_path: &str, start: &str, end: &str) -> Vec<String> {
    vec![
        "-y".into(),
        "-hide_banner".into(),
        "-i".into(),
        input_path.into(),
        "-ss".into(),
        start.into(),
        "-to".into(),
        end.into(),
        "-c".into(),
        "copy".into(),
        output_path.into(),
    ]
}

pub fn build_chroma_args(
    fg_input: &str,
    bg_input: &str,
    output_path: &str,
    hex_color: &str,
    similarity: f32,
) -> Vec<String> {
    let hex = hex_color.trim_start_matches('#');
    vec![
        "-y".into(),
        "-hide_banner".into(),
        "-i".into(),
        bg_input.into(),
        "-i".into(),
        fg_input.into(),
        "-filter_complex".into(),
        format!("[1:v]colorkey=0x{hex}:{similarity:.2}:0.1[ckout];[0:v][ckout]overlay[out]"),
        "-map".into(),
        "[out]".into(),
        "-map".into(),
        "0:a?".into(),
        "-c:a".into(),
        "copy".into(),
        output_path.into(),
    ]
}

pub fn seconds_to_timecode(sec: f64) -> String {
    let h = (sec / 3600.0).floor() as u32;
    let m = ((sec % 3600.0) / 60.0).floor() as u32;
    let s = sec % 60.0;
    format!("{h:02}:{m:02}:{s:06.3}")
}

/// All 23 built-in profiles extracted directly from `dist-electron/ipc/profiles.js` (ASCII-safe glyph names).
pub fn builtin_profiles() -> Vec<ConversionProfile> {
    let v = |id: &str,
             name: &str,
             desc: &str,
             cat: &str,
             cont: &str,
             vc: Option<&str>,
             res: Option<&str>,
             crf: Option<u32>,
             vb: Option<u32>,
             fps: Option<u32>,
             preset: Option<&str>,
             pix: Option<&str>,
             vf: Option<&str>,
             ac: Option<&str>,
             ab: Option<u32>,
             sr: Option<u32>,
             ch: Option<u32>,
             target: Option<&str>,
             extra: &[&str]| ConversionProfile {
        id: id.into(),
        name: name.into(),
        description: desc.into(),
        category: cat.into(),
        container: cont.into(),
        built_in: true,
        video_codec: vc.map(Into::into),
        video_resolution: res.map(Into::into),
        video_crf: crf,
        video_bitrate_kbps: vb,
        video_fps: fps,
        video_preset: preset.map(Into::into),
        pixel_format: pix.map(Into::into),
        video_filter: vf.map(Into::into),
        audio_codec: ac.map(Into::into),
        audio_bitrate_kbps: ab,
        audio_sample_rate: sr,
        audio_channels: ch,
        ffmpeg_target: target.map(Into::into),
        extra_args: extra.iter().map(|s| (*s).to_string()).collect(),
    };

    vec![
        v("mp4-h264-1080p", "MP4 - H.264 1080p", "High-quality 1080p video with AAC audio. The safe default.", "video", "mp4", Some("libx264"), Some("1920x1080"), Some(20), None, None, Some("medium"), Some("yuv420p"), None, Some("aac"), Some(192), Some(48000), Some(2), None, &["-movflags", "+faststart"]),
        v("mp4-h264-720p", "MP4 - H.264 720p", "720p H.264 with AAC - small file, wide device compatibility.", "video", "mp4", Some("libx264"), Some("1280x720"), Some(22), None, None, Some("medium"), Some("yuv420p"), None, Some("aac"), Some(160), Some(48000), Some(2), None, &["-movflags", "+faststart"]),
        v("mp4-hevc-1080p", "MP4 - H.265/HEVC 1080p", "Smaller files than H.264 at similar quality.", "video", "mp4", Some("libx265"), Some("1920x1080"), Some(24), None, None, Some("medium"), Some("yuv420p"), None, Some("aac"), Some(192), Some(48000), Some(2), None, &["-tag:v", "hvc1", "-movflags", "+faststart"]),
        v("mp4-hevc-4k", "MP4 - H.265/HEVC 4K", "3840x2160 HDR-ready HEVC, slow but efficient.", "video", "mp4", Some("libx265"), Some("3840x2160"), Some(24), None, None, Some("slow"), Some("yuv420p10le"), None, Some("aac"), Some(320), Some(48000), Some(2), None, &["-tag:v", "hvc1", "-movflags", "+faststart"]),
        v("webm-vp9-1080p", "WebM - VP9 1080p", "Open-format 1080p VP9 + Opus audio. Ideal for web.", "video", "webm", Some("libvpx-vp9"), Some("1920x1080"), Some(32), None, None, None, None, None, Some("libopus"), Some(128), None, None, None, &["-b:v", "0"]),
        v("webm-av1-1080p", "WebM - AV1 1080p", "Next-gen AV1 codec. Very small files, slow encode.", "video", "webm", Some("libaom-av1"), Some("1920x1080"), Some(30), None, None, None, None, None, Some("libopus"), Some(128), None, None, None, &["-b:v", "0", "-cpu-used", "6"]),
        v("mkv-h264", "MKV - H.264", "Matroska container, multi-track feature-rich.", "video", "mkv", Some("libx264"), None, Some(22), None, None, Some("medium"), Some("yuv420p"), None, Some("aac"), Some(192), None, None, None, &[]),
        v("mov-h264", "MOV - H.264", "QuickTime container - best for macOS / iOS import.", "video", "mov", Some("libx264"), None, Some(20), None, None, Some("medium"), Some("yuv420p"), None, Some("aac"), Some(256), None, None, None, &[]),
        v("avi-xvid", "AVI - MPEG-4", "Legacy AVI + MPEG-4 Part 2 (Xvid-compatible).", "video", "avi", Some("mpeg4"), Some("1280x720"), None, Some(1600), Some(30), None, None, None, Some("libmp3lame"), Some(128), Some(44100), Some(2), None, &["-vtag", "xvid"]),
        v("mp3-320", "MP3 - 320 kbps", "Highest-quality MP3 - usual target for music.", "audio", "mp3", None, None, None, None, None, None, None, None, Some("libmp3lame"), Some(320), Some(44100), Some(2), None, &[]),
        v("mp3-192", "MP3 - 192 kbps", "Balanced quality / size for general use.", "audio", "mp3", None, None, None, None, None, None, None, None, Some("libmp3lame"), Some(192), Some(44100), Some(2), None, &[]),
        v("mp3-128", "MP3 - 128 kbps", "Smaller files, suitable for podcasts and voice.", "audio", "mp3", None, None, None, None, None, None, None, None, Some("libmp3lame"), Some(128), Some(44100), Some(2), None, &[]),
        v("aac-256", "AAC - 256 kbps", "Apple-friendly AAC, 256 kbps stereo.", "audio", "m4a", None, None, None, None, None, None, None, None, Some("aac"), Some(256), Some(48000), Some(2), None, &[]),
        v("opus-128", "Opus - 128 kbps", "Modern, efficient Opus codec in a WebM container.", "audio", "webm", None, None, None, None, None, None, None, None, Some("libopus"), Some(128), None, None, None, &[]),
        v("flac-lossless", "FLAC - lossless", "Compressed, bit-perfect audio for archiving.", "audio", "flac", None, None, None, None, None, None, None, None, Some("flac"), None, Some(48000), Some(2), None, &[]),
        v("wav-pcm16", "WAV - PCM 16-bit", "Uncompressed PCM audio - maximum compatibility.", "audio", "wav", None, None, None, None, None, None, None, None, Some("pcm_s16le"), None, Some(44100), Some(2), None, &[]),
        v("iphone-1080p", "iPhone - H.264 1080p", "Optimized for iOS - yuv420p, AAC, faststart.", "mobile", "mp4", Some("libx264"), Some("1920x1080"), Some(22), None, None, Some("medium"), Some("yuv420p"), None, Some("aac"), Some(192), Some(48000), Some(2), None, &["-profile:v", "high", "-level", "4.1", "-movflags", "+faststart"]),
        v("ipad-1080p", "iPad - H.264 1080p", "Works on all modern iPads and iOS devices.", "mobile", "mp4", Some("libx264"), Some("1920x1080"), Some(22), None, None, Some("medium"), Some("yuv420p"), None, Some("aac"), Some(192), Some(48000), Some(2), None, &["-profile:v", "high", "-level", "4.1", "-movflags", "+faststart"]),
        v("android-720p", "Android - H.264 720p", "Balanced profile for Android phones and tablets.", "mobile", "mp4", Some("libx264"), Some("1280x720"), Some(23), None, None, Some("medium"), Some("yuv420p"), None, Some("aac"), Some(160), Some(44100), Some(2), None, &["-profile:v", "high", "-level", "4.0"]),
        v("dvd-ntsc", "DVD - NTSC", "Burnable DVD (NTSC, 29.97 fps, 720x480).", "dvd-bd", "mpg", None, None, None, None, None, None, None, None, None, None, None, None, Some("ntsc-dvd"), &[]),
        v("dvd-pal", "DVD - PAL", "Burnable DVD (PAL, 25 fps, 720x576).", "dvd-bd", "mpg", None, None, None, None, None, None, None, None, None, None, None, None, Some("pal-dvd"), &[]),
        v("bd-1080p", "Blu-ray - 1080p H.264", "Blu-ray-compatible M2TS, H.264 High profile, AC-3 audio.", "dvd-bd", "m2ts", Some("libx264"), Some("1920x1080"), None, Some(25000), Some(24), None, Some("yuv420p"), None, Some("ac3"), Some(448), Some(48000), Some(6), None, &["-profile:v", "high", "-level", "4.1"]),
        v("gif-480p", "GIF - 480p animated", "High-quality palette-based GIF at 480p, 15 fps.", "animated", "gif", Some("gif"), Some("854x480"), None, None, Some(15), None, None, Some("split[s0][s1];[s0]palettegen=max_colors=128[p];[s1][p]paletteuse=dither=sierra2_4a"), None, None, None, None, None, &["-loop", "0"]),
        v("webp-animated", "WebP - animated", "Animated WebP - smaller than GIF.", "animated", "webp", Some("libwebp"), Some("854x480"), None, None, Some(15), None, None, None, None, None, None, None, None, &["-loop", "0"]),
    ]
    .into_iter()
    .take(23)
    .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadStatus {
    Queued,
    Downloading,
    Paused,
    RetryPending,
    Completed,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadFilter {
    All,
    Active,
    Completed,
    Failed,
}

impl DownloadFilter {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::All => lang.pick("All", "Todos"),
            Self::Active => lang.pick("Active", "Ativos"),
            Self::Completed => lang.pick("Completed", "Concluidos"),
            Self::Failed => lang.pick("Failed", "Falhas"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DownloadItem {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub status: DownloadStatus,
    pub progress: f32,
    pub status_text: String,
    pub profile_name: Option<String>,
    pub audio_only: bool,
    pub quality: DownloadQuality,
    pub allow_playlist: bool,
    pub is_torrent: bool,
    pub bytes_received: u64,
    pub bytes_total: Option<u64>,
    pub speed_bps: Option<u64>,
    pub local_file_path: Option<String>,
    pub retry_attempt: u32,
    pub next_retry_epoch_sec: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    Waiting,
    Starting,
    Running,
    Completed,
    Failed,
}

#[derive(Debug, Clone)]
pub struct ConverterTask {
    pub id: u64,
    pub tool: ConverterTool,
    pub input_label: String,
    pub output_path: String,
    pub status: TaskStatus,
    pub progress: f32,
    pub duration_sec: Option<u64>,
    pub elapsed_sec: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkHistoryEntry {
    pub url: String,
    pub title: String,
    pub timestamp_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledDownload {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub scheduled_in_seconds: u64,
    pub fire_at_epoch_sec: u64,
    pub recurrence: String, // "once" | "daily" | "weekly"
    pub audio_only: bool,
    pub profile_name: String,
    pub save_path: String,
    pub status: String, // "pending" | "firing" | "done" | "cancelled"
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaKind {
    Video,
    Audio,
    Image,
}

#[derive(Debug, Clone)]
pub struct LibraryItem {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub modified_epoch: u64,
    pub kind: MediaKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModalKind {
    About,
    BatchDownloads,
    ScheduleNew,
    ScheduledList,
    Diagnostics,
    NetworkTest,
    QrShare(String),
    CastTo(String),
    CloseConfirm,
}
