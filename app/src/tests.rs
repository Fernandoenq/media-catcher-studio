use crate::backend::{
    is_retryable_download_error, is_valid_clipboard_media_url, is_video_platform_url,
    parse_magnet_title, parse_magnet_trackers, parse_ytdlp_progress_line, push_link_history_entry,
    resolve_tool_binary_with_paths, sanitize_display_path, unique_output_path, write_meme_ass_file,
    ws_is_valid_utf8, ws_mask_frame, ws_unmask_in_place, UtpSessionState, WhisperDecoderParams,
    UTP_DEFAULT_PACKET_SIZE, UTP_INITIAL_RTO_MS, UTP_KEEPALIVE_INTERVAL_MS, UTP_MTU_FLOOR_BYTES,
    UTP_MTU_REDISCOVERY_MS, UTP_SYN_TYPE_VER,
};
use crate::i18n::Lang;
use crate::icons::generate_app_icon_64;
use crate::models::{
    build_chroma_args, build_extract_mp3_args, build_short_args, build_split_args,
    builtin_profiles, AppModule, AppSettings, ConverterTool, DownloadQuality, SettingsTab,
};
use std::path::PathBuf;

#[test]
fn builtin_23_profiles_are_ascii_safe_and_build_valid_ffmpeg_args() {
    let profiles = builtin_profiles();
    assert_eq!(profiles.len(), 23, "must expose all 23 built-in profiles");

    for p in &profiles {
        assert!(
            p.name.is_ascii() && p.description.is_ascii(),
            "profile '{}' contains non-ASCII glyphs that risk tofu boxes",
            p.id
        );
        assert!(!p.name.contains('\u{2014}') && !p.name.contains('\u{2026}'));

        let args = p.build_ffmpeg_args("in.mp4", "out.bin", 0.0, 0.0);
        assert_eq!(args[0], "-y");
        assert_eq!(args[1], "-hide_banner");
        assert!(args.contains(&"-i".to_string()));
        assert_eq!(args.last().map(String::as_str), Some("out.bin"));
    }

    // 1. Video H.264 1080p CRF 20 + faststart
    let h264 = profiles.iter().find(|p| p.id == "mp4-h264-1080p").unwrap();
    let h264_args = h264.build_ffmpeg_args("clip.mkv", "clip.mp4", 12.5, 30.0);
    assert!(h264_args.windows(2).any(|w| w == ["-c:v", "libx264"]));
    assert!(h264_args.windows(2).any(|w| w == ["-crf", "20"]));
    assert!(h264_args.windows(2).any(|w| w == ["-movflags", "+faststart"]));
    assert!(h264_args.windows(2).any(|w| w == ["-ss", "00:00:12.500"]));
    assert!(h264_args.windows(2).any(|w| w == ["-t", "00:00:30.000"]));

    // 2. Audio-only MP3 320 kbps (-vn)
    let mp3 = profiles.iter().find(|p| p.id == "mp3-320").unwrap();
    let mp3_args = mp3.build_ffmpeg_args("song.webm", "song.mp3", 0.0, 0.0);
    assert!(mp3_args.contains(&"-vn".to_string()));
    assert!(mp3_args.windows(2).any(|w| w == ["-c:a", "libmp3lame"]));
    assert!(mp3_args.windows(2).any(|w| w == ["-b:a", "320k"]));

    // 3. Burnable DVD target (-target ntsc-dvd)
    let dvd = profiles.iter().find(|p| p.id == "dvd-ntsc").unwrap();
    let dvd_args = dvd.build_ffmpeg_args("movie.mp4", "disc.mpg", 0.0, 0.0);
    assert!(dvd_args.windows(2).any(|w| w == ["-target", "ntsc-dvd"]));

    // 4. Palette-based animated GIF
    let gif = profiles.iter().find(|p| p.id == "gif-480p").unwrap();
    let gif_args = gif.build_ffmpeg_args("src.mp4", "anim.gif", 0.0, 0.0);
    assert!(gif_args
        .iter()
        .any(|a| a.contains("palettegen=max_colors=128")));
}

#[test]
fn converter_tools_build_exact_ffmpeg_and_ass_outputs() {
    // Extract MP3 with EBU R128 loudnorm + "Artist - Title" ID3 split
    let mp3_args = build_extract_mp3_args(
        "concert.mp4",
        "track.mp3",
        320,
        true,
        true,
        "Daft Punk - Harder Better",
    );
    assert!(mp3_args
        .windows(2)
        .any(|w| w == ["-af", "loudnorm=I=-14:TP=-1.5:LRA=11"]));
    assert!(mp3_args.contains(&"artist=Daft Punk".to_string()));
    assert!(mp3_args.contains(&"title=Harder Better".to_string()));
    assert!(mp3_args.windows(2).any(|w| w == ["-write_id3v1", "1"]));

    // Short / Reel 9:16 vertical crop 1080x1920
    let short_args = build_short_args("wide.mp4", "reel.mp4", "9:16", 5.0, 45.0);
    assert!(short_args
        .iter()
        .any(|a| a == "scale=1080:1920:force_original_aspect_ratio=increase,crop=1080:1920"));

    // Split stream-copy trim
    let split_args = build_split_args("full.mp4", "part.mp4", "00:01:00", "00:02:30");
    assert!(split_args.windows(2).any(|w| w == ["-ss", "00:01:00"]));
    assert!(split_args.windows(2).any(|w| w == ["-to", "00:02:30"]));
    assert!(split_args.windows(2).any(|w| w == ["-c", "copy"]));

    // Chroma Key colorkey + overlay graph
    let chroma_args = build_chroma_args("green.mp4", "bg.mp4", "comp.mp4", "#00ff00", 0.30);
    assert!(chroma_args
        .iter()
        .any(|a| a == "[1:v]colorkey=0x00ff00:0.30:0.1[ckout];[0:v][ckout]overlay[out]"));

    // Meme ASS subtitle generator (PlayRes 1920x1080, Impact 72pt, \an8 & \an2)
    let tmp_dir = std::env::temp_dir().join(format!("mcs-test-ass-{}", std::process::id()));
    let ass_path =
        write_meme_ass_file(&tmp_dir, 77, "WHEN RUST COMPILES", "ZERO WARNINGS").unwrap();
    let content = std::fs::read_to_string(&ass_path).unwrap();
    assert!(content.contains("PlayResX: 1920"));
    assert!(content.contains("Style: Meme,Impact,72"));
    assert!(content.contains("{\\an8}WHEN RUST COMPILES"));
    assert!(content.contains("{\\an2}ZERO WARNINGS"));
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn utp_syn_packet_and_path_mtu_binary_search_match_decompiled_rules() {
    let mut utp = UtpSessionState::new_connect(0x4A2B, 1500);
    assert_eq!(utp.rto_timeout_ms, UTP_INITIAL_RTO_MS);
    assert_eq!(utp.mtu_floor, UTP_MTU_FLOOR_BYTES);
    assert_eq!(utp.mtu_ceiling, 1500);

    let syn = utp.build_syn_packet();
    assert_eq!(syn.len(), 20);
    assert_eq!(syn[0], UTP_SYN_TYPE_VER); // 0x41 (ST_SYN << 4 | v1)
    assert_eq!(u16::from_be_bytes([syn[2], syn[3]]), 0x4A2B);
    assert_eq!(
        u32::from_be_bytes([syn[12], syn[13], syn[14], syn[15]]),
        UTP_DEFAULT_PACKET_SIZE
    );
    assert_eq!(u16::from_be_bytes([syn[16], syn[17]]), 1);
    assert_eq!(utp.seq_nr, 2);

    // Path MTU binary search midpoint: (576 + 1500) >> 1 == 1038
    let first_probe = utp.step_mtu_binary_search();
    assert_eq!(first_probe, 1038);

    // Narrow span <= 16 bytes converges to floor and resets 30-min rediscovery timer
    utp.mtu_floor = 1420;
    utp.mtu_ceiling = 1432;
    let converged = utp.step_mtu_binary_search();
    assert_eq!(converged, 1420);
    assert_eq!(utp.mtu_ceiling, 1420);
    assert_eq!(utp.mtu_next_discover_ms, UTP_MTU_REDISCOVERY_MS);
}

#[test]
fn utp_ledbat_congestion_control_and_rto_backoff_match_decompiled_math() {
    let mut utp = UtpSessionState::new_connect(0x1001, 1500);
    utp.slow_start = false;
    utp.max_window = 10_000;

    // 1. Delay well below 100_000 us target -> positive LEDBAT gain
    let grown = utp.step_ledbat_cwnd(10_000, 20_000, 0, 100, 40);
    assert!(grown > 10_000, "window should grow when delay < 100ms");

    // 2. Stale maxed window (> 1000 ms) suppresses positive gain
    let before_stale = utp.max_window;
    let stale_cwnd = utp.step_ledbat_cwnd(10_000, 10_000, 0, 1500, 40);
    assert_eq!(stale_cwnd, before_stale, "positive gain must be zeroed when since_maxed > 1000ms");

    // 3. Severe negative clock drift (< -200_000 us) applies (-200_000 - drift)/7 delay penalty
    utp.max_window = 10_000;
    let penalized = utp.step_ledbat_cwnd(10_000, 50_000, -900_000, 100, 40);
    assert!(
        penalized < 10_000,
        "clock drift penalty (+100_000 us) must push delay over 100ms target and shrink window"
    );

    // 4. Minimum congestion window floor is 10 bytes
    utp.max_window = 50;
    let floored = utp.step_ledbat_cwnd(50, 5_000_000, 0, 100, 50);
    assert_eq!(floored, 10);

    // 5. RTO exponential backoff (3000 -> 6000 -> 12000) and SYN_SENT destroy after > 1 retries
    let mut syn_utp = UtpSessionState::new_connect(0x2002, 1500);
    assert_eq!(syn_utp.state, 2); // CS_SYN_SENT
    syn_utp.on_retransmit_timeout(false);
    assert_eq!(syn_utp.rto_timeout_ms, 6000);
    assert_eq!(syn_utp.state, 2);
    syn_utp.on_retransmit_timeout(false);
    assert_eq!(syn_utp.rto_timeout_ms, 12000);
    assert_eq!(syn_utp.state, 7, "CS_SYN_SENT must transition to CS_DESTROY (7) when retries > 1");
}

#[test]
fn websocket_rfc6455_mask_and_unmask_handle_unaligned_large_buffers() {
    let mask_key = [0x37, 0xFA, 0x21, 0x3D];
    let mut raw = vec![0u8; 211];
    for (i, b) in raw.iter_mut().enumerate() {
        *b = ((i * 31 + 17) & 0xFF) as u8;
    }

    // Test every starting alignment offset 0..8 on payloads > 64 bytes (exercising 64-byte unrolled loop + tail)
    for offset in 0..8 {
        let slice = &raw[offset..];
        let masked = ws_mask_frame(slice, mask_key);
        assert_eq!(masked.len(), slice.len());

        // Verify byte-for-byte against naive RFC 6455 XOR specification
        for i in 0..slice.len() {
            assert_eq!(
                masked[i],
                slice[i] ^ mask_key[i & 3],
                "mask mismatch at offset={offset}, index={i}"
            );
        }

        // Unmask in-place from an intentionally unaligned sub-slice
        let mut padded = vec![0xAAu8; offset + masked.len()];
        padded[offset..].copy_from_slice(&masked);
        ws_unmask_in_place(&mut padded[offset..], mask_key);
        assert_eq!(&padded[offset..], slice, "unmask roundtrip failed at offset={offset}");
    }
}

#[test]
fn swar_utf8_validator_accepts_valid_text_and_rejects_overlong_and_surrogates() {
    assert!(ws_is_valid_utf8(b""));
    assert!(ws_is_valid_utf8(
        b"Pure 8-byte SWAR ASCII fast-path validation across multiple 64-bit words!"
    ));
    assert!(ws_is_valid_utf8("Português (Brasil) - Conversão de Vídeo 4K 🎬".as_bytes()));

    // Overlong 2-byte '/' (0xC0 0xAF)
    assert!(!ws_is_valid_utf8(&[0xC0, 0xAF]));
    // Overlong 3-byte NUL (0xE0 0x80 0x80)
    assert!(!ws_is_valid_utf8(&[0xE0, 0x80, 0x80]));
    // Overlong 4-byte sequence (0xF0 0x80 0x80 0x80)
    assert!(!ws_is_valid_utf8(&[0xF0, 0x80, 0x80, 0x80]));
    // UTF-16 surrogate half U+D800 (0xED 0xA0 0x80)
    assert!(!ws_is_valid_utf8(&[0xED, 0xA0, 0x80]));
    // Above U+10FFFF (0xF4 0x90 0x80 0x80)
    assert!(!ws_is_valid_utf8(&[0xF4, 0x90, 0x80, 0x80]));
    // Truncated multibyte sequence after valid ASCII prefix
    assert!(!ws_is_valid_utf8(b"valid prefix then truncated \xE2\x82"));
}

#[test]
fn sidecar_binary_resolver_honors_portable_over_managed_over_path_order() {
    let root = std::env::temp_dir().join(format!("mcs-test-bins-{}", std::process::id()));
    let portable_bin = root.join("portable_bin");
    let managed_bin = root.join("managed_bin");
    let sys_path_bin = root.join("sys_path");
    std::fs::create_dir_all(&portable_bin).unwrap();
    std::fs::create_dir_all(&managed_bin).unwrap();
    std::fs::create_dir_all(&sys_path_bin).unwrap();

    let tool_file = if cfg!(target_os = "windows") {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    };

    let p_sys = sys_path_bin.join(tool_file);
    let p_man = managed_bin.join(tool_file);
    let p_port = portable_bin.join(tool_file);

    std::fs::write(&p_sys, b"sys").unwrap();
    let path_os = std::env::join_paths([&sys_path_bin]).unwrap();
    let priority = vec![portable_bin.clone(), managed_bin.clone()];

    // 1. Only in system PATH -> resolves to PATH
    assert_eq!(
        resolve_tool_binary_with_paths("yt-dlp", &priority, Some(&path_os)),
        Some(p_sys)
    );

    // 2. Installed in <app_data_dir>/bin -> beats system PATH
    std::fs::write(&p_man, b"managed").unwrap();
    assert_eq!(
        resolve_tool_binary_with_paths("yt-dlp", &priority, Some(&path_os)),
        Some(p_man)
    );

    // 3. Placed in portable <exe_dir>/bin -> beats both managed and system PATH
    std::fs::write(&p_port, b"portable").unwrap();
    assert_eq!(
        resolve_tool_binary_with_paths("yt-dlp", &priority, Some(&path_os)),
        Some(p_port)
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn video_platform_detection_ytdlp_progress_and_retry_classification() {
    // Major video platforms requiring yt-dlp (anti-HTML guard)
    assert!(is_video_platform_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
    assert!(is_video_platform_url("https://youtu.be/dQw4w9WgXcQ"));
    assert!(is_video_platform_url("https://vm.tiktok.com/ZM12345/"));
    assert!(is_video_platform_url("https://www.instagram.com/reel/ABC/"));
    assert!(is_video_platform_url("https://clips.twitch.tv/Example"));
    assert!(is_video_platform_url("https://vimeo.com/123456"));
    assert!(is_video_platform_url("https://x.com/user/status/1"));
    assert!(is_video_platform_url("https://facebook.com/watch/?v=99"));

    // Direct CDN files and unrelated domains must NOT be misclassified
    assert!(!is_video_platform_url("https://cdn.example.org/files/sample.mp4"));
    assert!(!is_video_platform_url("https://notyoutube.com/video.mp4"));
    assert!(!is_video_platform_url("magnet:?xt=urn:btih:12345"));

    // yt-dlp progress line parser
    let sample = parse_ytdlp_progress_line(
        "[download]  42.5% of  100.00MiB at    5.00MiB/s ETA 00:11",
    )
    .expect("must parse yt-dlp progress");
    assert!((sample.percent - 42.5).abs() < 0.01);
    assert_eq!(sample.total_bytes, Some(100 * 1_048_576));
    assert_eq!(sample.speed_bps, Some(5 * 1_048_576));
    assert_eq!(sample.eta.as_deref(), Some("00:11"));

    // Retryable error classifier
    assert!(is_retryable_download_error("HTTP Error 403: Forbidden"));
    assert!(is_retryable_download_error("HTTP Error 429: Too Many Requests"));
    assert!(is_retryable_download_error("Read timed out after 30s"));
    assert!(!is_retryable_download_error("Unsupported URL scheme"));

    // DownloadQuality yt-dlp selector arguments
    let mut args = Vec::new();
    DownloadQuality::P1080.apply_ytdlp_args(&mut args, false, false);
    assert_eq!(
        args,
        vec!["-f", "bestvideo[height<=1080]+bestaudio/best[height<=1080]/best"]
    );
    let mut audio_args = Vec::new();
    DownloadQuality::AudioMp3_320.apply_ytdlp_args(&mut audio_args, false, false);
    assert!(audio_args.contains(&"-x".to_string()));
    assert!(audio_args.contains(&"320K".to_string()));
}

#[test]
fn link_history_deduplicates_and_caps_at_1000_and_unique_output_path_increments() {
    let mut history = Vec::new();
    for i in 0..1005 {
        push_link_history_entry(
            &mut history,
            &format!("https://example.com/v/{i}"),
            &format!("Clip {i}"),
            "now".into(),
        );
    }
    assert_eq!(history.len(), 1000, "history must cap at 1000 entries");
    assert_eq!(history[0].url, "https://example.com/v/1004");

    // Re-adding an existing URL deduplicates and moves it to index 0
    push_link_history_entry(
        &mut history,
        "https://example.com/v/500",
        "Clip 500 Updated",
        "later".into(),
    );
    assert_eq!(history.len(), 1000);
    assert_eq!(history[0].url, "https://example.com/v/500");
    assert_eq!(history[0].title, "Clip 500 Updated");

    // unique_output_path appends " (1)", " (2)" when taken
    let dir = std::env::temp_dir().join(format!("mcs-test-uniq-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let desired = dir.join("render.mp4");
    std::fs::write(&desired, b"existing").unwrap();
    let active = vec![dir.join("render (1).mp4").to_string_lossy().to_string()];

    let resolved = unique_output_path(&desired, &active);
    assert_eq!(resolved, dir.join("render (2).mp4"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn app_settings_backwards_compatible_deserialization_i18n_and_icon_64() {
    // Legacy JSON missing newly introduced `download_quality` and `allow_playlist` fields
    let legacy_json = r#"{
        "language": "pt",
        "dark_theme": true,
        "color_theme": 2,
        "simultaneous_downloads": 6
    }"#;
    let loaded: AppSettings =
        serde_json::from_str(legacy_json).expect("legacy settings JSON must deserialize cleanly");
    assert_eq!(loaded.language, "pt");
    assert_eq!(loaded.color_theme, 2);
    assert_eq!(loaded.simultaneous_downloads, 6);
    assert_eq!(loaded.download_quality, DownloadQuality::Best);
    assert!(!loaded.allow_playlist);
    assert_eq!(loaded.mcp_server_port, 3845);

    // Language enum & localized labels are pure ASCII (no missing glyph risk)
    assert_eq!(Lang::from_code("pt-BR"), Lang::Pt);
    assert_eq!(Lang::from_code("en"), Lang::En);
    for m in AppModule::PRIMARY {
        assert!(m.title(Lang::En).is_ascii());
        assert!(m.title(Lang::Pt).is_ascii());
    }
    for t in ConverterTool::ALL {
        assert!(t.name(Lang::En).is_ascii());
        assert!(t.name(Lang::Pt).is_ascii());
    }
    for s in SettingsTab::ALL {
        assert!(s.label(Lang::En).is_ascii());
        assert!(s.label(Lang::Pt).is_ascii());
    }

    // Privacy display path sanitization never leaks arbitrary absolute paths in screenshot mode
    let masked = sanitize_display_path(r"C:\Users\SomePerson\Videos\MediaCatcher", true);
    assert!(masked.starts_with('~'));
    assert!(!masked.contains("SomePerson"));

    // 64x64 anti-aliased vector IconData
    let icon = generate_app_icon_64();
    assert_eq!(icon.width, 64);
    assert_eq!(icon.height, 64);
    assert_eq!(icon.rgba.len(), 64 * 64 * 4);
    // Corner pixel (0,0) is outside rounded squircle -> transparent
    assert_eq!(icon.rgba[3], 0);
    // Center pixel (32,32) is inside emblem -> opaque
    let center_alpha = icon.rgba[(32 * 64 + 32) * 4 + 3];
    assert_eq!(center_alpha, 255);
    let _ = PathBuf::new();
}

#[test]
fn whisper_decoder_native_defaults_and_utp_keepalive_match_mechanics() {
    let w = WhisperDecoderParams::from_native_defaults();
    assert!((1..=4).contains(&w.threads));
    assert_eq!(w.beam_size, 5);
    assert_eq!(w.best_of, 5);
    assert_eq!(w.max_text_ctx, 16_384);
    assert!((w.word_thold - 0.01).abs() < 1e-5);
    assert!((w.entropy_thold - 2.40).abs() < 1e-5);
    assert!((w.logprob_thold - (-1.00)).abs() < 1e-5);
    assert!((w.no_speech_thold - 0.60).abs() < 1e-5);
    assert!((w.temperature_inc - 0.20).abs() < 1e-5);
    assert!((w.grammar_penalty - 100.0).abs() < 1e-5);

    let cli = w.build_cli_args(
        std::path::Path::new("models/ggml-base.bin"),
        std::path::Path::new("out/talk"),
        "temp.wav",
        "PT",
        "srt",
        true,
    );
    assert!(cli.windows(2).any(|p| p == ["-nth", "0.60"]));
    assert!(cli.windows(2).any(|p| p == ["-tpi", "0.20"]));
    assert!(cli.windows(2).any(|p| p == ["--grammar-penalty", "100.00"]));
    assert!(cli.windows(2).any(|p| p == ["-l", "pt"]));
    assert!(cli.contains(&"-di".to_string()));
    assert!(cli.contains(&"-osrt".to_string()));

    let utp = UtpSessionState::new_connect(0x3333, 1500);
    assert!(!utp.should_send_keepalive(UTP_KEEPALIVE_INTERVAL_MS - 1));
    assert!(utp.should_send_keepalive(UTP_KEEPALIVE_INTERVAL_MS));
}

#[test]
fn magnet_parser_and_clipboard_media_url_filter_enforce_rules() {
    let magnet = "magnet:?xt=urn:btih:ABCDEF&dn=Ubuntu+24.04%20ISO&tr=udp%3A%2F%2Ftracker.opentrackr.org%3A1337";
    assert_eq!(parse_magnet_title(magnet), "Ubuntu 24.04 ISO");
    let trackers = parse_magnet_trackers(magnet);
    assert_eq!(trackers, vec!["udp://tracker.opentrackr.org:1337"]);

    assert!(is_valid_clipboard_media_url(magnet));
    assert!(is_valid_clipboard_media_url("https://www.youtube.com/watch?v=abc"));
    assert!(!is_valid_clipboard_media_url("https://example.com/archive.zip"));
    assert!(!is_valid_clipboard_media_url("https://example.com/photo.png"));
    assert!(!is_valid_clipboard_media_url("not a url"));
}

