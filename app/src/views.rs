use crate::app::MediaCatcherApp;
use crate::backend;
use crate::i18n::Lang;
use crate::icons::{self, Icon};
use crate::models::{
    self, AppModule, ConverterTool, DownloadFilter, DownloadQuality, DownloadStatus, MediaKind,
    ModalKind, SettingsTab, TaskStatus,
};
use crate::theme::{self, AccentTheme, Palette};
use egui::{Color32, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

pub fn draw_downloader(app: &mut MediaCatcherApp, ui: &mut Ui, pal: &Palette) {
    let lang = app.lang();
    let page_rect = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(page_rect, CornerRadius::same(12), pal.page_bg);

    let mut split_btn_rect = Rect::NOTHING;

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(page_rect), |ui| {
        egui::Frame::NONE
            .fill(pal.surface)
            .corner_radius(CornerRadius {
                nw: 12,
                ne: 12,
                sw: 0,
                se: 0,
            })
            .inner_margin(Margin {
                left: 20,
                right: 20,
                top: 18,
                bottom: 16,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                // Row 1: URL input card + Tune options + Schedule button + Split Download button
                ui.horizontal(|ui| {
                    let right_controls_w = 248.0;
                    let input_card_w = (ui.available_width() - right_controls_w - 10.0).max(220.0);

                    let (card_rect, _) =
                        ui.allocate_exact_size(Vec2::new(input_card_w, 48.0), Sense::hover());
                    theme::draw_outlined_rect(
                        ui.painter(),
                        card_rect,
                        12,
                        pal.card,
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 11)),
                    );

                    let link_ic_rect = Rect::from_center_size(
                        Pos2::new(card_rect.left() + 24.0, card_rect.center().y),
                        Vec2::splat(20.0),
                    );
                    icons::paint_icon(
                        ui.painter(),
                        link_ic_rect,
                        Icon::Link,
                        18.0,
                        theme::with_alpha(pal.accent, 210),
                    );

                    let edit_rect = Rect::from_min_max(
                        Pos2::new(card_rect.left() + 42.0, card_rect.top() + 10.0),
                        Pos2::new(card_rect.right() - 46.0, card_rect.bottom() - 10.0),
                    );
                    let mut edit_ui = ui.new_child(egui::UiBuilder::new().max_rect(edit_rect));
                    let edit_resp = edit_ui.add(
                        egui::TextEdit::singleline(&mut app.url_input)
                            .frame(false)
                            .font(egui::FontId::proportional(15.0))
                            .desired_width(edit_rect.width())
                            .hint_text(
                                egui::RichText::new(lang.pick(
                                    "Paste a video URL here...",
                                    "Cole uma URL de video aqui...",
                                ))
                                .size(15.0)
                                .color(pal.text_faint),
                            ),
                    );
                    if edit_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        let u = app.url_input.clone();
                        app.enqueue_download(&u, false, None);
                        app.url_input.clear();
                    }

                    let paste_rect = Rect::from_center_size(
                        Pos2::new(card_rect.right() - 23.0, card_rect.center().y),
                        Vec2::splat(36.0),
                    );
                    let mut paste_ui = ui.new_child(egui::UiBuilder::new().max_rect(paste_rect));
                    if theme::icon_button(
                        &mut paste_ui,
                        36.0,
                        Icon::Paste,
                        17.0,
                        pal.text_2,
                        lang.pick("Paste from clipboard", "Colar da area de transferencia"),
                        pal,
                    )
                    .clicked()
                    {
                        app.paste_into_url();
                    }

                    ui.add_space(4.0);

                    if theme::icon_button(
                        ui,
                        42.0,
                        Icon::Tune,
                        20.0,
                        pal.text_2,
                        lang.pick("Options", "Opcoes"),
                        pal,
                    )
                    .clicked()
                    {
                        app.is_dl_options_open = !app.is_dl_options_open;
                        app.is_dl_split_open = false;
                    }

                    if theme::icon_button(
                        ui,
                        42.0,
                        Icon::Clock,
                        20.0,
                        pal.text_2,
                        lang.pick("Schedule download", "Agendar download"),
                        pal,
                    )
                    .clicked()
                    {
                        app.sched_url_input = app.url_input.clone();
                        app.active_modal = Some(ModalKind::ScheduleNew);
                    }

                    ui.add_space(2.0);

                    let (btn_rect, _) =
                        ui.allocate_exact_size(Vec2::new(148.0, 46.0), Sense::hover());
                    split_btn_rect = btn_rect;
                    let main_part = Rect::from_min_max(
                        btn_rect.min,
                        Pos2::new(btn_rect.right() - 32.0, btn_rect.bottom()),
                    );
                    let drop_part = Rect::from_min_max(
                        Pos2::new(btn_rect.right() - 32.0, btn_rect.top()),
                        btn_rect.max,
                    );
                    let main_resp = ui.interact(
                        main_part,
                        egui::Id::new("dl_primary_main"),
                        Sense::click(),
                    );
                    let drop_resp = ui.interact(
                        drop_part,
                        egui::Id::new("dl_primary_drop"),
                        Sense::click(),
                    );

                    let main_bg = if main_resp.hovered() {
                        theme::brighten(pal.accent, 18)
                    } else {
                        pal.accent
                    };
                    let drop_bg = if drop_resp.hovered() {
                        theme::brighten(pal.accent, 18)
                    } else {
                        pal.accent
                    };

                    ui.painter().rect_filled(
                        main_part,
                        CornerRadius {
                            nw: 10,
                            sw: 10,
                            ne: 0,
                            se: 0,
                        },
                        main_bg,
                    );
                    ui.painter().rect_filled(
                        drop_part,
                        CornerRadius {
                            nw: 0,
                            sw: 0,
                            ne: 10,
                            se: 10,
                        },
                        drop_bg,
                    );
                    ui.painter().line_segment(
                        [
                            Pos2::new(drop_part.left(), drop_part.top() + 1.0),
                            Pos2::new(drop_part.left(), drop_part.bottom() - 1.0),
                        ],
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 56)),
                    );

                    let dl_ic_rect = Rect::from_center_size(
                        Pos2::new(main_part.left() + 22.0, main_part.center().y),
                        Vec2::splat(20.0),
                    );
                    icons::paint_icon(
                        ui.painter(),
                        dl_ic_rect,
                        Icon::Download,
                        19.0,
                        Color32::WHITE,
                    );
                    let dl_galley = ui.painter().layout_no_wrap(
                        lang.pick("Download", "Baixar").to_string(),
                        egui::FontId::proportional(15.0),
                        Color32::WHITE,
                    );
                    ui.painter().galley(
                        Pos2::new(
                            main_part.left() + 38.0,
                            main_part.center().y - dl_galley.size().y * 0.5,
                        ),
                        dl_galley,
                        Color32::WHITE,
                    );
                    icons::paint_icon(
                        ui.painter(),
                        drop_part,
                        Icon::ChevronDown,
                        15.0,
                        Color32::WHITE,
                    );

                    if main_resp
                        .on_hover_text(lang.pick("Download", "Baixar"))
                        .clicked()
                    {
                        let u = app.url_input.clone();
                        app.enqueue_download(&u, false, None);
                        app.url_input.clear();
                    }
                    if drop_resp
                        .on_hover_text(lang.pick("More download options", "Mais opcoes de download"))
                        .clicked()
                    {
                        app.is_dl_split_open = !app.is_dl_split_open;
                        app.is_dl_options_open = false;
                    }
                });

                // Row 2: Output profile + Quality selector + Allow Playlist toggle
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if !app.settings.hide_output_profiles {
                        let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        icons::paint_icon(ui.painter(), ic_r, Icon::Swap, 14.0, pal.text_faint);
                        ui.label(
                            egui::RichText::new(lang.pick("Output profile", "Perfil de saida"))
                                .size(12.0)
                                .color(pal.text_2),
                        );
                        let orig_label =
                            lang.pick("Original file (No Conversion)", "Arquivo original (Sem conversao)");
                        let current_label = if app.selected_profile_idx == 0 {
                            orig_label
                        } else {
                            app.profiles
                                .get(app.selected_profile_idx - 1)
                                .map(|p| p.name.as_str())
                                .unwrap_or(orig_label)
                        };
                        egui::ComboBox::from_id_salt("dl_output_profile_cb")
                            .width(240.0)
                            .selected_text(egui::RichText::new(current_label).size(12.5))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut app.selected_profile_idx, 0, orig_label);
                                for (idx, p) in app.profiles.iter().enumerate() {
                                    ui.selectable_value(
                                        &mut app.selected_profile_idx,
                                        idx + 1,
                                        &p.name,
                                    );
                                }
                            });
                        ui.add_space(12.0);
                    }

                    ui.label(
                        egui::RichText::new(lang.pick("Quality", "Qualidade"))
                            .size(12.0)
                            .color(pal.text_2),
                    );
                    let mut qual = app.settings.download_quality;
                    egui::ComboBox::from_id_salt("dl_quality_cb")
                        .width(155.0)
                        .selected_text(egui::RichText::new(qual.label(lang)).size(12.5))
                        .show_ui(ui, |ui| {
                            for q in DownloadQuality::ALL {
                                ui.selectable_value(&mut qual, q, q.label(lang));
                            }
                        });
                    if qual != app.settings.download_quality {
                        app.settings.download_quality = qual;
                        app.persist_settings();
                    }

                    ui.add_space(12.0);
                    if ui
                        .checkbox(
                            &mut app.settings.allow_playlist,
                            egui::RichText::new(lang.pick("Allow Playlist", "Baixar Playlist"))
                                .size(12.0)
                                .color(pal.text_2),
                        )
                        .changed()
                    {
                        app.persist_settings();
                    }
                });

                // Row 3: Save to folder picker + privacy-safe clickable path
                ui.add_space(8.0);
                let shown_save_path = app.display_save_path();
                ui.horizontal(|ui| {
                    let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    icons::paint_icon(
                        ui.painter(),
                        ic_r,
                        Icon::FolderOutline,
                        14.0,
                        pal.text_faint,
                    );
                    ui.label(
                        egui::RichText::new(lang.pick("Save to", "Salvar em"))
                            .size(12.0)
                            .color(pal.text_2),
                    );
                    if theme::icon_button(
                        ui,
                        26.0,
                        Icon::FolderOpen,
                        15.0,
                        Color32::from_rgb(0xFF, 0x98, 0x00),
                        lang.pick("Change download folder", "Alterar pasta de downloads"),
                        pal,
                    )
                    .clicked()
                    {
                        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                            app.settings.default_save_path = folder.to_string_lossy().to_string();
                            app.persist_settings();
                        }
                    }
                    let path_resp = ui.add(
                        egui::Label::new(
                            egui::RichText::new(&shown_save_path)
                                .size(12.0)
                                .underline()
                                .color(pal.text_2),
                        )
                        .sense(Sense::click()),
                    );
                    if path_resp
                        .on_hover_text(lang.pick("Open download folder", "Abrir pasta de downloads"))
                        .clicked()
                    {
                        let _ = std::fs::create_dir_all(&app.settings.default_save_path);
                        backend::open_in_os(&app.settings.default_save_path);
                    }
                });

                // Filter / batch toolbar when downloads exist
                if !app.downloads.is_empty() {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut app.dl_search_query)
                                .desired_width(170.0)
                                .hint_text(lang.pick("Filter downloads...", "Filtrar downloads...")),
                        );
                        for flt in [
                            DownloadFilter::All,
                            DownloadFilter::Active,
                            DownloadFilter::Completed,
                            DownloadFilter::Failed,
                        ] {
                            if theme::tool_button(
                                ui,
                                None,
                                flt.label(lang),
                                app.dl_filter == flt,
                                pal,
                            )
                            .clicked()
                            {
                                app.dl_filter = flt;
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::tool_button(
                                ui,
                                Some(Icon::Trash),
                                lang.pick("Clear completed", "Limpar concluidos"),
                                false,
                                pal,
                            )
                            .clicked()
                            {
                                app.downloads
                                    .retain(|d| d.status != DownloadStatus::Completed);
                            }
                            if theme::tool_button(
                                ui,
                                Some(Icon::Play),
                                lang.pick("Resume all", "Retomar todos"),
                                false,
                                pal,
                            )
                            .clicked()
                            {
                                for d in &mut app.downloads {
                                    if d.status == DownloadStatus::Paused {
                                        d.status = DownloadStatus::Downloading;
                                        if let Some(fl) = app.dl_flags.get(&d.id) {
                                            fl.pause.store(false, Ordering::Relaxed);
                                        }
                                    } else if d.status == DownloadStatus::RetryPending {
                                        d.next_retry_epoch_sec = Some(0);
                                    }
                                }
                            }
                            if theme::tool_button(
                                ui,
                                Some(Icon::Pause),
                                lang.pick("Pause all", "Pausar todos"),
                                false,
                                pal,
                            )
                            .clicked()
                            {
                                for d in &mut app.downloads {
                                    if d.status == DownloadStatus::Downloading {
                                        d.status = DownloadStatus::Paused;
                                        d.status_text = lang.pick("Paused", "Pausado").into();
                                        if let Some(fl) = app.dl_flags.get(&d.id) {
                                            fl.pause.store(true, Ordering::Relaxed);
                                        }
                                    }
                                }
                            }
                        });
                    });
                }
            });

        let q = app.dl_search_query.trim().to_lowercase();
        let filtered_ids: Vec<u64> = app
            .downloads
            .iter()
            .filter(|d| {
                let status_ok = match app.dl_filter {
                    DownloadFilter::All => true,
                    DownloadFilter::Active => matches!(
                        d.status,
                        DownloadStatus::Downloading
                            | DownloadStatus::Paused
                            | DownloadStatus::Queued
                            | DownloadStatus::RetryPending
                    ),
                    DownloadFilter::Completed => d.status == DownloadStatus::Completed,
                    DownloadFilter::Failed => {
                        matches!(d.status, DownloadStatus::Error | DownloadStatus::RetryPending)
                    }
                };
                let query_ok = q.is_empty()
                    || d.title.to_lowercase().contains(&q)
                    || d.url.to_lowercase().contains(&q);
                status_ok && query_ok
            })
            .map(|d| d.id)
            .collect();

        if filtered_ids.is_empty() {
            let rest = ui.available_rect_before_wrap();
            let faint = theme::with_alpha(pal.text, 90);
            let center = rest.center();
            let ic_rect =
                Rect::from_center_size(Pos2::new(center.x, center.y - 34.0), Vec2::splat(64.0));
            icons::paint_icon(ui.painter(), ic_rect, Icon::CloudDownload, 60.0, faint);

            let g1 = ui.painter().layout_no_wrap(
                lang.pick("No downloads yet", "Nenhum download ainda").to_string(),
                egui::FontId::proportional(18.0),
                faint,
            );
            ui.painter().galley(
                Pos2::new(center.x - g1.size().x * 0.5, center.y + 8.0),
                g1,
                faint,
            );
            let g2 = ui.painter().layout_no_wrap(
                lang.pick(
                    "Paste a URL above to start downloading",
                    "Cole uma URL acima para iniciar o download",
                )
                .to_string(),
                egui::FontId::proportional(13.0),
                faint,
            );
            ui.painter().galley(
                Pos2::new(center.x - g2.size().x * 0.5, center.y + 36.0),
                g2,
                faint,
            );
        } else {
            let mut cancel_id = None;
            let mut toggle_pause_id = None;
            let mut retry_now_id = None;
            let mut trigger_ytdlp_install = false;
            let missing_ytdlp = app.runtime_tools.ytdlp_path.is_none() && !app.ytdlp_installing;

            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(6.0);
                for id in filtered_ids {
                    let Some(item) = app.downloads.iter().find(|d| d.id == id) else {
                        continue;
                    };
                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        let card_w = (ui.available_width() - 20.0).max(200.0);
                        theme::card_frame(pal, 12).show(ui, |ui| {
                            ui.set_width(card_w - 24.0);
                            ui.horizontal(|ui| {
                                let (thumb_r, _) = ui
                                    .allocate_exact_size(Vec2::new(110.0, 62.0), Sense::hover());
                                ui.painter().rect_filled(
                                    thumb_r,
                                    CornerRadius::same(8),
                                    Color32::from_rgba_unmultiplied(24, 128, 128, 80),
                                );
                                let (th_ic, th_col) = if item.is_torrent {
                                    (Icon::Magnet, Color32::from_rgb(0xFF, 0x88, 0x00))
                                } else if item.audio_only {
                                    (Icon::Music, pal.warning)
                                } else {
                                    (Icon::Video, pal.text_2)
                                };
                                icons::paint_icon(ui.painter(), thumb_r, th_ic, 28.0, th_col);

                                ui.add_space(8.0);
                                ui.vertical(|ui| {
                                    ui.set_width((ui.available_width() - 134.0).max(120.0));
                                    ui.label(
                                        egui::RichText::new(&item.title)
                                            .size(14.0)
                                            .strong()
                                            .color(pal.text),
                                    );
                                    ui.add_space(5.0);
                                    let bar_col = match item.status {
                                        DownloadStatus::Completed => pal.success,
                                        DownloadStatus::Error => pal.danger,
                                        DownloadStatus::RetryPending => pal.warning,
                                        _ => pal.accent,
                                    };
                                    theme::progress_bar_4px(ui, item.progress, bar_col, pal);
                                    ui.add_space(4.0);
                                    let speed_part = item
                                        .speed_bps
                                        .map(|s| format!(" - {}/s", backend::format_bytes(s)))
                                        .unwrap_or_default();
                                    let size_part = match (item.bytes_received, item.bytes_total) {
                                        (r, Some(t)) if r > 0 && t > 0 => format!(
                                            " - {} / {}",
                                            backend::format_bytes(r),
                                            backend::format_bytes(t)
                                        ),
                                        (r, _) if r > 0 => {
                                            format!(" - {}", backend::format_bytes(r))
                                        }
                                        _ => String::new(),
                                    };
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{}{}{}",
                                            item.status_text, size_part, speed_part
                                        ))
                                        .size(11.0)
                                        .color(pal.text_2),
                                    );
                                });

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if theme::icon_button(
                                            ui,
                                            30.0,
                                            Icon::Trash,
                                            15.0,
                                            pal.text_2,
                                            lang.pick("Remove", "Remover"),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            cancel_id = Some(item.id);
                                        }
                                        if matches!(
                                            item.status,
                                            DownloadStatus::Error | DownloadStatus::RetryPending
                                        ) {
                                            if theme::icon_button(
                                                ui,
                                                30.0,
                                                Icon::Refresh,
                                                15.0,
                                                pal.warning,
                                                lang.pick("Retry now", "Tentar agora"),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                retry_now_id = Some(item.id);
                                            }
                                            if missing_ytdlp
                                                && backend::is_video_platform_url(&item.url)
                                                && theme::tool_button(
                                                    ui,
                                                    Some(Icon::Download),
                                                    lang.pick("Install yt-dlp", "Instalar yt-dlp"),
                                                    true,
                                                    pal,
                                                )
                                                .clicked()
                                            {
                                                trigger_ytdlp_install = true;
                                            }
                                        }
                                        if let Some(ref fpath) = item.local_file_path {
                                            let fp = fpath.clone();
                                            if theme::icon_button(
                                                ui,
                                                30.0,
                                                Icon::FolderOpen,
                                                15.0,
                                                pal.warning,
                                                lang.pick("Open folder", "Abrir pasta"),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                if let Some(parent) = Path::new(&fp).parent() {
                                                    backend::open_in_os(&parent.to_string_lossy());
                                                }
                                            }
                                            if item.status == DownloadStatus::Completed
                                                && theme::icon_button(
                                                    ui,
                                                    30.0,
                                                    Icon::Play,
                                                    15.0,
                                                    pal.accent,
                                                    lang.pick("Open file", "Abrir arquivo"),
                                                    pal,
                                                )
                                                .clicked()
                                            {
                                                backend::open_in_os(&fp);
                                            }
                                        }
                                        if matches!(
                                            item.status,
                                            DownloadStatus::Downloading | DownloadStatus::Paused
                                        ) {
                                            let ic = if item.status == DownloadStatus::Paused {
                                                Icon::Play
                                            } else {
                                                Icon::Pause
                                            };
                                            if theme::icon_button(
                                                ui,
                                                30.0,
                                                ic,
                                                15.0,
                                                pal.text,
                                                lang.pick("Pause / Resume", "Pausar / Retomar"),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                toggle_pause_id = Some(item.id);
                                            }
                                        }
                                    },
                                );
                            });
                        });
                    });
                    ui.add_space(6.0);
                }
            });

            if trigger_ytdlp_install {
                app.start_ytdlp_one_click_install();
            }
            if let Some(rid) = retry_now_id {
                if let Some(d) = app.downloads.iter_mut().find(|x| x.id == rid) {
                    d.next_retry_epoch_sec = None;
                    d.status = DownloadStatus::Queued;
                    d.status_text = lang.pick("Queued for retry...", "Na fila para nova tentativa...").into();
                }
                app.pump_download_queue();
            }
            if let Some(cid) = cancel_id {
                if let Some(fl) = app.dl_flags.remove(&cid) {
                    fl.cancel.store(true, Ordering::Relaxed);
                }
                app.downloads.retain(|d| d.id != cid);
                app.pump_download_queue();
            }
            if let Some(pid) = toggle_pause_id {
                if let Some(d) = app.downloads.iter_mut().find(|x| x.id == pid) {
                    if d.status == DownloadStatus::Downloading {
                        d.status = DownloadStatus::Paused;
                        d.status_text = lang.pick("Paused", "Pausado").into();
                        if let Some(fl) = app.dl_flags.get(&pid) {
                            fl.pause.store(true, Ordering::Relaxed);
                        }
                    } else if d.status == DownloadStatus::Paused {
                        d.status = DownloadStatus::Downloading;
                        d.status_text = lang.pick("Resuming...", "Retomando...").into();
                        if let Some(fl) = app.dl_flags.get(&pid) {
                            fl.pause.store(false, Ordering::Relaxed);
                        }
                    }
                }
            }
        }
    });

    // Split button dropdown ("Download as MP3")
    if app.is_dl_split_open && split_btn_rect != Rect::NOTHING {
        egui::Area::new(egui::Id::new("dl_split_dropdown"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(
                split_btn_rect.right() - 250.0,
                split_btn_rect.bottom() + 6.0,
            ))
            .show(ui.ctx(), |ui| {
                theme::card_frame(pal, 8).show(ui, |ui| {
                    ui.set_width(234.0);
                    let (r, resp) =
                        ui.allocate_exact_size(Vec2::new(234.0, 46.0), Sense::click());
                    if resp.hovered() {
                        ui.painter()
                            .rect_filled(r, CornerRadius::same(6), pal.hover_bg);
                    }
                    let ic_r = Rect::from_center_size(
                        Pos2::new(r.left() + 18.0, r.center().y),
                        Vec2::splat(18.0),
                    );
                    icons::paint_icon(ui.painter(), ic_r, Icon::Music, 17.0, pal.warning);
                    let g1 = ui.painter().layout_no_wrap(
                        lang.pick("Download as MP3", "Baixar como MP3").to_string(),
                        egui::FontId::proportional(13.0),
                        pal.text,
                    );
                    let g2 = ui.painter().layout_no_wrap(
                        lang.pick("Download as audio only (320 kbps)", "Extrair somente audio (320 kbps)")
                            .to_string(),
                        egui::FontId::proportional(11.0),
                        pal.text_2,
                    );
                    ui.painter()
                        .galley(Pos2::new(r.left() + 38.0, r.top() + 7.0), g1, pal.text);
                    ui.painter()
                        .galley(Pos2::new(r.left() + 38.0, r.top() + 25.0), g2, pal.text_2);
                    if resp.clicked() {
                        app.is_dl_split_open = false;
                        let u = app.url_input.clone();
                        app.enqueue_download(&u, true, None);
                        app.url_input.clear();
                    }
                });
            });
    }

    // Options popover (TuneVertical)
    if app.is_dl_options_open && split_btn_rect != Rect::NOTHING {
        egui::Area::new(egui::Id::new("dl_options_dropdown"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(
                split_btn_rect.left() - 180.0,
                split_btn_rect.bottom() + 6.0,
            ))
            .show(ui.ctx(), |ui| {
                theme::card_frame(pal, 10).show(ui, |ui| {
                    ui.set_width(250.0);
                    if ui
                        .checkbox(
                            &mut app.settings.enable_clipboard_monitor,
                            lang.pick(
                                "Enable clipboard monitor",
                                "Monitorar area de transferencia",
                            ),
                        )
                        .changed()
                    {
                        app.persist_settings();
                    }
                    if ui
                        .checkbox(
                            &mut app.settings.dont_show_downloads_dialog,
                            lang.pick(
                                "Don't show downloads dialog",
                                "Nao exibir dialogo de downloads",
                            ),
                        )
                        .changed()
                    {
                        app.persist_settings();
                    }
                    if ui
                        .checkbox(
                            &mut app.settings.hide_output_profiles,
                            lang.pick("Hide output profiles", "Ocultar perfis de saida"),
                        )
                        .changed()
                    {
                        app.persist_settings();
                    }
                    ui.separator();
                    if theme::tool_button(
                        ui,
                        Some(Icon::Clock),
                        lang.pick("Download history", "Historico de links"),
                        false,
                        pal,
                    )
                    .clicked()
                    {
                        app.is_dl_options_open = false;
                        app.navigate_to(AppModule::LinkHistory);
                    }
                });
            });
    }
}

pub fn draw_library(app: &mut MediaCatcherApp, ui: &mut Ui, pal: &Palette) {
    let lang = app.lang();
    let page_rect = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(page_rect, CornerRadius::same(12), pal.page_bg);

    let mut send_to_conv: Option<(ConverterTool, String)> = None;
    let mut delete_path: Option<String> = None;
    let disp_lib = app.display_library_path();

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(page_rect), |ui| {
        theme::module_header(
            ui,
            Icon::Library,
            AppModule::Library.header_title(lang),
            pal.module_library,
            pal,
            |ui| {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if theme::icon_button(
                        ui,
                        30.0,
                        Icon::FolderOpen,
                        17.0,
                        pal.warning,
                        lang.pick("Change library folder", "Alterar pasta da biblioteca"),
                        pal,
                    )
                    .clicked()
                    {
                        if let Some(f) = rfd::FileDialog::new().pick_folder() {
                            app.settings.my_library_path = f.to_string_lossy().to_string();
                            app.persist_settings();
                            app.refresh_library();
                        }
                    }
                    egui::Frame::NONE
                        .fill(pal.card)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(&disp_lib)
                                    .size(12.0)
                                    .color(pal.text_2),
                            );
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::Frame::NONE
                            .fill(pal.card)
                            .corner_radius(CornerRadius::same(16))
                            .inner_margin(Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (s_rect, _) =
                                        ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                    icons::paint_icon(
                                        ui.painter(),
                                        s_rect,
                                        Icon::Search,
                                        14.0,
                                        pal.text_faint,
                                    );
                                    ui.add(
                                        egui::TextEdit::singleline(&mut app.library_search)
                                            .frame(false)
                                            .desired_width(150.0)
                                            .hint_text(lang.pick("Search...", "Pesquisar...")),
                                    );
                                });
                            });
                    });
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    for (k, label) in [
                        ("all", lang.pick("All", "Todos")),
                        ("video", lang.pick("Video", "Videos")),
                        ("audio", lang.pick("Audio", "Audios")),
                        ("image", lang.pick("Image", "Imagens")),
                    ] {
                        if theme::tool_button(ui, None, label, app.library_kind_filter == k, pal)
                            .clicked()
                        {
                            app.library_kind_filter = k.into();
                        }
                    }
                    if theme::tool_button(
                        ui,
                        Some(Icon::Refresh),
                        lang.pick("Refresh", "Atualizar"),
                        false,
                        pal,
                    )
                    .clicked()
                    {
                        app.refresh_library();
                    }
                    if theme::tool_button(
                        ui,
                        Some(Icon::FolderOpen),
                        lang.pick("Open folder", "Abrir pasta"),
                        false,
                        pal,
                    )
                    .clicked()
                    {
                        let _ = std::fs::create_dir_all(&app.settings.my_library_path);
                        backend::open_in_os(&app.settings.my_library_path);
                    }
                });
            },
        );

        let q = app.library_search.trim().to_lowercase();
        let items: Vec<_> = app
            .library_items
            .iter()
            .filter(|it| {
                let kind_ok = match app.library_kind_filter.as_str() {
                    "video" => it.kind == MediaKind::Video,
                    "audio" => it.kind == MediaKind::Audio,
                    "image" => it.kind == MediaKind::Image,
                    _ => true,
                };
                let q_ok = q.is_empty() || it.name.to_lowercase().contains(&q);
                kind_ok && q_ok
            })
            .cloned()
            .collect();

        if items.is_empty() {
            let rest = ui.available_rect_before_wrap();
            let faint = theme::with_alpha(pal.text, 90);
            let c = rest.center();
            icons::paint_icon(
                ui.painter(),
                Rect::from_center_size(Pos2::new(c.x, c.y - 30.0), Vec2::splat(64.0)),
                Icon::Library,
                56.0,
                faint,
            );
            let g1 = ui.painter().layout_no_wrap(
                lang.pick("Your library is empty", "Sua biblioteca esta vazia")
                    .into(),
                egui::FontId::proportional(18.0),
                faint,
            );
            ui.painter()
                .galley(Pos2::new(c.x - g1.size().x * 0.5, c.y + 8.0), g1, faint);
            let g2 = ui.painter().layout_no_wrap(
                lang.pick(
                    "Downloaded and recorded files will appear here",
                    "Arquivos baixados e gravados aparecerao aqui",
                )
                .into(),
                egui::FontId::proportional(13.0),
                faint,
            );
            ui.painter()
                .galley(Pos2::new(c.x - g2.size().x * 0.5, c.y + 34.0), g2, faint);
        } else {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(10.0);
                let cols = ((ui.available_width() - 24.0) / 215.0).floor().max(1.0) as usize;
                egui::Grid::new("library_cards_grid")
                    .spacing(Vec2::splat(12.0))
                    .show(ui, |ui| {
                        for (idx, item) in items.iter().enumerate() {
                            theme::card_frame(pal, 10).show(ui, |ui| {
                                ui.set_width(195.0);
                                let (thumb, th_resp) =
                                    ui.allocate_exact_size(Vec2::new(195.0, 108.0), Sense::click());
                                ui.painter().rect_filled(
                                    thumb,
                                    CornerRadius::same(8),
                                    Color32::from_rgba_unmultiplied(24, 128, 128, 70),
                                );
                                let ic = match item.kind {
                                    MediaKind::Video => Icon::Video,
                                    MediaKind::Audio => Icon::Music,
                                    MediaKind::Image => Icon::Camera,
                                };
                                icons::paint_icon(ui.painter(), thumb, ic, 34.0, pal.text_2);
                                if th_resp.hovered() {
                                    ui.painter().circle_filled(thumb.center(), 24.0, pal.accent);
                                    icons::paint_icon(
                                        ui.painter(),
                                        thumb,
                                        Icon::Play,
                                        20.0,
                                        Color32::WHITE,
                                    );
                                }
                                if th_resp.clicked() {
                                    backend::open_in_os(&item.path);
                                }
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(&item.name)
                                        .size(12.5)
                                        .strong()
                                        .color(pal.text),
                                );
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(backend::format_bytes(item.size_bytes))
                                            .size(11.0)
                                            .color(pal.text_2),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if theme::icon_button(
                                                ui,
                                                24.0,
                                                Icon::Trash,
                                                13.0,
                                                pal.text_2,
                                                lang.pick("Delete file", "Excluir arquivo"),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                delete_path = Some(item.path.clone());
                                            }
                                            if theme::icon_button(
                                                ui,
                                                24.0,
                                                Icon::Music,
                                                13.0,
                                                pal.warning,
                                                lang.pick("Extract MP3", "Extrair MP3"),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                send_to_conv =
                                                    Some((ConverterTool::Mp3, item.path.clone()));
                                            }
                                            if theme::icon_button(
                                                ui,
                                                24.0,
                                                Icon::Swap,
                                                13.0,
                                                pal.module_converter,
                                                lang.pick("Convert format", "Converter formato"),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                send_to_conv =
                                                    Some((ConverterTool::Multi, item.path.clone()));
                                            }
                                        },
                                    );
                                });
                            });
                            if (idx + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });
            });
        }
    });

    if let Some(dp) = delete_path {
        let _ = std::fs::remove_file(&dp);
        app.refresh_library();
    }
    if let Some((tool, path)) = send_to_conv {
        app.conv_input_file = path;
        app.active_converter_tool = tool;
        app.navigate_to(AppModule::Converter);
    }
}

pub fn draw_converter(app: &mut MediaCatcherApp, ui: &mut Ui, pal: &Palette) {
    let lang = app.lang();
    let page_rect = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(page_rect, CornerRadius::same(12), pal.page_bg);

    let tool = app.active_converter_tool;
    let tool_color = tool.color();

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(page_rect), |ui| {
        theme::module_header(
            ui,
            tool.icon(),
            &format!(
                "{} - {}",
                AppModule::Converter.header_title(lang),
                tool.name(lang)
            ),
            tool_color,
            pal,
            |_| {},
        );

        let body_rect = ui.available_rect_before_wrap().shrink(12.0);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body_rect), |ui| {
            let sidebar_w = 192.0;
            let left_rect =
                Rect::from_min_size(body_rect.min, Vec2::new(sidebar_w, body_rect.height()));
            let right_rect = Rect::from_min_max(
                Pos2::new(left_rect.right() + 12.0, body_rect.top()),
                body_rect.max,
            );

            ui.painter()
                .rect_filled(left_rect, CornerRadius::same(12), pal.surface);
            let mut left_ui = ui.new_child(egui::UiBuilder::new().max_rect(left_rect.shrink(8.0)));
            egui::ScrollArea::vertical()
                .id_salt("vc_tools_scroll")
                .show(&mut left_ui, |ui| {
                    ui.label(
                        egui::RichText::new(lang.pick("TOOLS", "FERRAMENTAS"))
                            .size(10.0)
                            .strong()
                            .color(pal.text_faint),
                    );
                    ui.add_space(4.0);
                    for t in ConverterTool::ALL {
                        let active = app.active_converter_tool == t;
                        let tc = t.color();
                        let (r, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 44.0),
                            Sense::click(),
                        );
                        if active {
                            ui.painter().rect_filled(
                                r,
                                CornerRadius::same(8),
                                theme::with_alpha(tc, 38),
                            );
                            let bar = Rect::from_min_max(
                                Pos2::new(r.left(), r.top() + 6.0),
                                Pos2::new(r.left() + 3.0, r.bottom() - 6.0),
                            );
                            ui.painter().rect_filled(bar, CornerRadius::same(2), tc);
                        } else if resp.hovered() {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(8), pal.hover_bg);
                        }
                        let badge = Rect::from_center_size(
                            Pos2::new(r.left() + 20.0, r.center().y),
                            Vec2::splat(28.0),
                        );
                        ui.painter().rect_filled(
                            badge,
                            CornerRadius::same(7),
                            theme::with_alpha(tc, if active { 55 } else { 28 }),
                        );
                        icons::paint_icon(ui.painter(), badge, t.icon(), 15.0, tc);

                        let g_name = ui.painter().layout_no_wrap(
                            t.name(lang).into(),
                            egui::FontId::proportional(12.5),
                            pal.text,
                        );
                        let g_desc = ui.painter().layout_no_wrap(
                            t.description(lang).into(),
                            egui::FontId::proportional(9.6),
                            pal.text_2,
                        );
                        ui.painter()
                            .galley(Pos2::new(r.left() + 42.0, r.top() + 6.0), g_name, pal.text);
                        ui.painter().galley(
                            Pos2::new(r.left() + 42.0, r.top() + 24.0),
                            g_desc,
                            pal.text_2,
                        );
                        if resp.clicked() {
                            app.active_converter_tool = t;
                        }
                    }
                });

            let queue_h = if app.queue_expanded && !app.converter_tasks.is_empty() {
                165.0
            } else {
                44.0
            };
            let tool_card_rect = Rect::from_min_max(
                right_rect.min,
                Pos2::new(
                    right_rect.right(),
                    (right_rect.bottom() - queue_h - 10.0).max(right_rect.top() + 120.0),
                ),
            );
            let queue_rect = Rect::from_min_max(
                Pos2::new(right_rect.left(), tool_card_rect.bottom() + 10.0),
                right_rect.max,
            );

            ui.painter()
                .rect_filled(tool_card_rect, CornerRadius::same(12), pal.card);
            let mut tool_ui =
                ui.new_child(egui::UiBuilder::new().max_rect(tool_card_rect.shrink(14.0)));
            draw_converter_tool_body(app, &mut tool_ui, pal);

            ui.painter()
                .rect_filled(queue_rect, CornerRadius::same(12), pal.card);
            let mut q_ui = ui.new_child(
                egui::UiBuilder::new().max_rect(queue_rect.shrink2(Vec2::new(14.0, 10.0))),
            );
            q_ui.horizontal(|ui| {
                let chev = if app.queue_expanded {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronRight
                };
                if theme::icon_button(
                    ui,
                    22.0,
                    chev,
                    14.0,
                    pal.text_2,
                    lang.pick("Toggle task queue", "Expandir fila de tarefas"),
                    pal,
                )
                .clicked()
                {
                    app.queue_expanded = !app.queue_expanded;
                }
                ui.label(
                    egui::RichText::new(lang.pick("Task queue", "Fila de tarefas"))
                        .size(13.0)
                        .strong(),
                );
                let tool_tasks: Vec<_> = app
                    .converter_tasks
                    .iter()
                    .filter(|t| t.tool == app.active_converter_tool)
                    .cloned()
                    .collect();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if tool_tasks.is_empty() {
                        ui.label(
                            egui::RichText::new(app.active_converter_tool.empty_queue_label(lang))
                                .size(11.0)
                                .color(pal.text_faint),
                        );
                    } else {
                        if theme::tool_button(
                            ui,
                            Some(Icon::Trash),
                            lang.pick("Clear done", "Limpar concluidas"),
                            false,
                            pal,
                        )
                        .clicked()
                        {
                            app.converter_tasks.retain(|t| {
                                !(t.tool == app.active_converter_tool
                                    && matches!(
                                        t.status,
                                        TaskStatus::Completed | TaskStatus::Failed
                                    ))
                            });
                        }
                        ui.label(
                            egui::RichText::new(format!(
                                "{} {}",
                                tool_tasks.len(),
                                lang.pick("task(s)", "tarefa(s)")
                            ))
                            .size(11.5)
                            .color(pal.text_2),
                        );
                    }
                });
            });

            if app.queue_expanded {
                let mut cancel_task = None;
                egui::ScrollArea::vertical()
                    .id_salt("vc_task_queue_list")
                    .show(&mut q_ui, |ui| {
                        for task in app
                            .converter_tasks
                            .iter()
                            .filter(|t| t.tool == app.active_converter_tool)
                        {
                            ui.add_space(4.0);
                            egui::Frame::NONE
                                .fill(pal.surface)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let st_col = match task.status {
                                            TaskStatus::Completed => pal.success,
                                            TaskStatus::Failed => pal.danger,
                                            _ => tool_color,
                                        };
                                        let in_name = Path::new(&task.input_label)
                                            .file_name()
                                            .and_then(|s| s.to_str())
                                            .unwrap_or(&task.input_label);
                                        let out_name = Path::new(&task.output_path)
                                            .file_name()
                                            .and_then(|s| s.to_str())
                                            .unwrap_or(&task.output_path);
                                        ui.vertical(|ui| {
                                            ui.set_width((ui.available_width() - 72.0).max(120.0));
                                            ui.label(
                                                egui::RichText::new(format!("{in_name} -> {out_name}"))
                                                    .size(12.0)
                                                    .strong(),
                                            );
                                            theme::progress_bar_4px(ui, task.progress, st_col, pal);
                                            let st_txt = match task.status {
                                                TaskStatus::Waiting => {
                                                    lang.pick("Waiting", "Aguardando").into()
                                                }
                                                TaskStatus::Starting => {
                                                    lang.pick("Starting...", "Iniciando...").into()
                                                }
                                                TaskStatus::Running => {
                                                    let dur_info = if let Some(d) = task.duration_sec
                                                    {
                                                        format!(
                                                            " ({}/{})",
                                                            backend::format_duration(task.elapsed_sec),
                                                            backend::format_duration(d)
                                                        )
                                                    } else {
                                                        String::new()
                                                    };
                                                    format!(
                                                        "{} - {:.0}%{}",
                                                        lang.pick("Running", "Executando"),
                                                        task.progress * 100.0,
                                                        dur_info
                                                    )
                                                }
                                                TaskStatus::Completed => {
                                                    lang.pick("Completed", "Concluido").into()
                                                }
                                                TaskStatus::Failed => task
                                                    .error
                                                    .clone()
                                                    .unwrap_or_else(|| {
                                                        lang.pick("Failed", "Falhou").into()
                                                    }),
                                            };
                                            ui.label(
                                                egui::RichText::new(st_txt)
                                                    .size(10.5)
                                                    .color(st_col),
                                            );
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if theme::icon_button(
                                                    ui,
                                                    26.0,
                                                    Icon::Close,
                                                    13.0,
                                                    pal.text_2,
                                                    lang.pick("Cancel / Remove", "Cancelar / Remover"),
                                                    pal,
                                                )
                                                .clicked()
                                                {
                                                    cancel_task = Some(task.id);
                                                }
                                                if task.status == TaskStatus::Completed {
                                                    let out_p = task.output_path.clone();
                                                    if theme::icon_button(
                                                        ui,
                                                        26.0,
                                                        Icon::Play,
                                                        14.0,
                                                        pal.success,
                                                        lang.pick("Open output", "Abrir arquivo"),
                                                        pal,
                                                    )
                                                    .clicked()
                                                    {
                                                        backend::open_in_os(&out_p);
                                                    }
                                                }
                                            },
                                        );
                                    });
                                });
                        }
                    });
                if let Some(tid) = cancel_task {
                    if let Some(fl) = app.converter_cancels.remove(&tid) {
                        fl.store(true, Ordering::Relaxed);
                    }
                    app.converter_tasks.retain(|t| t.id != tid);
                }
            }
        });
    });
}

fn file_picker_row(ui: &mut Ui, label: &str, value: &mut String, lang: Lang, pal: &Palette) {
    ui.label(egui::RichText::new(label).size(11.5).color(pal.text_2));
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(value)
                .desired_width((ui.available_width() - 104.0).max(160.0))
                .hint_text(lang.pick("Choose a media file...", "Escolha um arquivo de midia...")),
        );
        if theme::tool_button(
            ui,
            Some(Icon::FolderOpen),
            lang.pick("Browse...", "Procurar..."),
            false,
            pal,
        )
        .clicked()
        {
            if let Some(f) = rfd::FileDialog::new().pick_file() {
                *value = f.to_string_lossy().to_string();
            }
        }
    });
}

fn draw_converter_tool_body(app: &mut MediaCatcherApp, ui: &mut Ui, pal: &Palette) {
    let lang = app.lang();
    let tool = app.active_converter_tool;
    let accent = tool.color();

    egui::Frame::NONE
        .fill(theme::with_alpha(accent, 26))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tool.name(lang)).size(15.0).strong());
                ui.label(
                    egui::RichText::new(format!("- {}", tool.description(lang)))
                        .size(12.0)
                        .color(pal.text_2),
                );
            });
        });
    ui.add_space(10.0);

    egui::ScrollArea::vertical()
        .id_salt("vc_active_tool_form")
        .show(ui, |ui| match tool {
            ConverterTool::Multi => {
                file_picker_row(
                    ui,
                    lang.pick("Input media file", "Arquivo de midia de entrada"),
                    &mut app.conv_input_file,
                    lang,
                    pal,
                );
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(lang.pick("Target profile", "Perfil de destino"))
                        .size(11.5)
                        .color(pal.text_2),
                );
                let cur_name = app
                    .profiles
                    .get(app.conv_profile_idx)
                    .map(|p| p.name.clone())
                    .unwrap_or_default();
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("vc_multi_prof")
                        .width(340.0)
                        .selected_text(&cur_name)
                        .show_ui(ui, |ui| {
                            for (idx, p) in app.profiles.iter().enumerate() {
                                ui.selectable_value(&mut app.conv_profile_idx, idx, &p.name);
                            }
                        });
                    if theme::tool_button(
                        ui,
                        None,
                        lang.pick("Duplicate profile", "Duplicar perfil"),
                        false,
                        pal,
                    )
                    .clicked()
                    {
                        if let Some(mut copy) = app.profiles.get(app.conv_profile_idx).cloned() {
                            copy.id = format!("{}-copy-{}", copy.id, app.profiles.len());
                            copy.name = format!("{} (copy)", copy.name);
                            copy.built_in = false;
                            app.profiles.push(copy);
                            app.conv_profile_idx = app.profiles.len() - 1;
                        }
                    }
                });
                if let Some(p) = app.profiles.get(app.conv_profile_idx) {
                    ui.label(egui::RichText::new(&p.description).size(11.5).color(pal.text_2));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(lang.pick("Optional start (s):", "Inicio opcional (s):"));
                    ui.add(
                        egui::DragValue::new(&mut app.conv_clip_start_sec)
                            .range(0.0..=36000.0)
                            .speed(1.0),
                    );
                    ui.add_space(12.0);
                    ui.label(lang.pick(
                        "Max duration (s, 0 = full):",
                        "Duracao max (s, 0 = completo):",
                    ));
                    ui.add(
                        egui::DragValue::new(&mut app.conv_clip_dur_sec)
                            .range(0.0..=36000.0)
                            .speed(1.0),
                    );
                });
                ui.add_space(14.0);
                if action_button(
                    ui,
                    lang.pick("Start Conversion", "Iniciar Conversao"),
                    !app.conv_input_file.is_empty(),
                    accent,
                ) {
                    if let Some(prof) = app.profiles.get(app.conv_profile_idx).cloned() {
                        let stem = file_stem_or(&app.conv_input_file, "converted");
                        let out = Path::new(&app.settings.my_library_path)
                            .join(format!("{stem}.{}", prof.container));
                        let out_s = out.to_string_lossy().to_string();
                        let args = prof.build_ffmpeg_args(
                            &app.conv_input_file,
                            &out_s,
                            app.conv_clip_start_sec,
                            app.conv_clip_dur_sec,
                        );
                        let inp = app.conv_input_file.clone();
                        app.enqueue_ffmpeg_conversion(ConverterTool::Multi, inp, out, args);
                    }
                }
            }
            ConverterTool::Mp3 => {
                file_picker_row(
                    ui,
                    lang.pick("Source video or audio", "Video ou audio de origem"),
                    &mut app.conv_input_file,
                    lang,
                    pal,
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(lang.pick("MP3 Bitrate:", "Taxa de bits MP3:"));
                    for b in [128u32, 192, 256, 320] {
                        ui.selectable_value(&mut app.conv_mp3_bitrate, b, format!("{b} kbps"));
                    }
                });
                ui.checkbox(
                    &mut app.conv_mp3_normalize,
                    lang.pick(
                        "Normalize loudness (-14 LUFS EBU R128)",
                        "Normalizar volume (-14 LUFS EBU R128)",
                    ),
                );
                ui.checkbox(
                    &mut app.conv_mp3_tags,
                    lang.pick(
                        "Infer Artist - Title ID3 metadata from filename",
                        "Extrair tags ID3 Artista - Titulo do nome do arquivo",
                    ),
                );
                ui.add_space(14.0);
                if action_button(
                    ui,
                    lang.pick("Extract MP3", "Extrair MP3"),
                    !app.conv_input_file.is_empty(),
                    accent,
                ) {
                    let stem = file_stem_or(&app.conv_input_file, "audio");
                    let out =
                        Path::new(&app.settings.my_library_path).join(format!("{stem}.mp3"));
                    let args = models::build_extract_mp3_args(
                        &app.conv_input_file,
                        &out.to_string_lossy(),
                        app.conv_mp3_bitrate,
                        app.conv_mp3_normalize,
                        app.conv_mp3_tags,
                        &stem,
                    );
                    let inp = app.conv_input_file.clone();
                    app.enqueue_ffmpeg_conversion(ConverterTool::Mp3, inp, out, args);
                }
            }
            ConverterTool::Short => {
                file_picker_row(
                    ui,
                    lang.pick("Source video", "Video de origem"),
                    &mut app.conv_input_file,
                    lang,
                    pal,
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(lang.pick("Aspect ratio:", "Proporcao:"));
                    for (ar, desc) in [
                        ("9:16", "9:16 Vertical (1080x1920)"),
                        ("1:1", "1:1 Square (1080x1080)"),
                        ("4:5", "4:5 Portrait (1080x1350)"),
                    ] {
                        ui.selectable_value(&mut app.conv_short_aspect, ar.into(), desc);
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(lang.pick("Start offset (s):", "Inicio (s):"));
                    ui.add(
                        egui::DragValue::new(&mut app.conv_clip_start_sec).range(0.0..=7200.0),
                    );
                    ui.label(lang.pick("Clip duration (s):", "Duracao do clipe (s):"));
                    if app.conv_clip_dur_sec <= 0.0 {
                        app.conv_clip_dur_sec = 30.0;
                    }
                    ui.add(egui::DragValue::new(&mut app.conv_clip_dur_sec).range(1.0..=180.0));
                });
                ui.add_space(14.0);
                if action_button(
                    ui,
                    lang.pick("Create Short / Reel", "Criar Short / Reel"),
                    !app.conv_input_file.is_empty(),
                    accent,
                ) {
                    let stem = file_stem_or(&app.conv_input_file, "short");
                    let out = Path::new(&app.settings.my_library_path)
                        .join(format!("{stem}-short.mp4"));
                    let args = models::build_short_args(
                        &app.conv_input_file,
                        &out.to_string_lossy(),
                        &app.conv_short_aspect,
                        app.conv_clip_start_sec,
                        app.conv_clip_dur_sec,
                    );
                    let inp = app.conv_input_file.clone();
                    app.enqueue_ffmpeg_conversion(ConverterTool::Short, inp, out, args);
                }
            }
            ConverterTool::Join => {
                ui.horizontal(|ui| {
                    if theme::tool_button(
                        ui,
                        Some(Icon::FolderOpen),
                        lang.pick("Add clips...", "Adicionar clipes..."),
                        false,
                        pal,
                    )
                    .clicked()
                    {
                        if let Some(files) = rfd::FileDialog::new().pick_files() {
                            for f in files {
                                app.conv_join_files.push(f.to_string_lossy().to_string());
                            }
                        }
                    }
                    if theme::tool_button(
                        ui,
                        Some(Icon::Trash),
                        lang.pick("Clear list", "Limpar lista"),
                        false,
                        pal,
                    )
                    .clicked()
                    {
                        app.conv_join_files.clear();
                    }
                });
                ui.add_space(6.0);
                if app.conv_join_files.is_empty() {
                    ui.label(
                        egui::RichText::new(lang.pick(
                            "Add two or more compatible clips to concatenate.",
                            "Adicione dois ou mais clipes compativeis para unir.",
                        ))
                        .color(pal.text_2),
                    );
                } else {
                    for (idx, f) in app.conv_join_files.iter().enumerate() {
                        ui.label(format!("{}. {}", idx + 1, f));
                    }
                }
                ui.add_space(14.0);
                if action_button(
                    ui,
                    lang.pick("Join Clips", "Juntar Clipes"),
                    app.conv_join_files.len() >= 2,
                    accent,
                ) {
                    let dir = PathBuf::from(&app.settings.my_library_path);
                    let _ = std::fs::create_dir_all(&dir);
                    let list_file = dir.join(format!(".concat-{}.txt", app.next_id));
                    let body: String = app
                        .conv_join_files
                        .iter()
                        .map(|p| format!("file '{}'", p.replace('\'', "'\\''")))
                        .collect::<Vec<_>>()
                        .join("\n");
                    let _ = std::fs::write(&list_file, body);
                    let out = dir.join("joined-output.mp4");
                    let args = vec![
                        "-y".into(),
                        "-hide_banner".into(),
                        "-f".into(),
                        "concat".into(),
                        "-safe".into(),
                        "0".into(),
                        "-i".into(),
                        list_file.to_string_lossy().into(),
                        "-c".into(),
                        "copy".into(),
                        out.to_string_lossy().into(),
                    ];
                    app.enqueue_ffmpeg_conversion(
                        ConverterTool::Join,
                        "Joined clips".into(),
                        out,
                        args,
                    );
                }
            }
            ConverterTool::Split => {
                file_picker_row(
                    ui,
                    lang.pick("Source clip", "Clipe de origem"),
                    &mut app.conv_input_file,
                    lang,
                    pal,
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(lang.pick("Start (HH:MM:SS):", "Inicio (HH:MM:SS):"));
                    ui.add(
                        egui::TextEdit::singleline(&mut app.conv_split_start).desired_width(100.0),
                    );
                    ui.add_space(12.0);
                    ui.label(lang.pick("End (HH:MM:SS):", "Fim (HH:MM:SS):"));
                    ui.add(
                        egui::TextEdit::singleline(&mut app.conv_split_end).desired_width(100.0),
                    );
                });
                ui.add_space(14.0);
                if action_button(
                    ui,
                    lang.pick("Trim Range", "Cortar Trecho"),
                    !app.conv_input_file.is_empty(),
                    accent,
                ) {
                    let stem = file_stem_or(&app.conv_input_file, "clip");
                    let out = Path::new(&app.settings.my_library_path)
                        .join(format!("{stem}-trimmed.mp4"));
                    let args = models::build_split_args(
                        &app.conv_input_file,
                        &out.to_string_lossy(),
                        &app.conv_split_start,
                        &app.conv_split_end,
                    );
                    let inp = app.conv_input_file.clone();
                    app.enqueue_ffmpeg_conversion(ConverterTool::Split, inp, out, args);
                }
            }
            ConverterTool::Resize => {
                file_picker_row(
                    ui,
                    lang.pick("Source video", "Video de origem"),
                    &mut app.conv_input_file,
                    lang,
                    pal,
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(lang.pick("Resolution:", "Resolucao:"));
                    for r in ["3840x2160", "1920x1080", "1280x720", "854x480", "640x360"] {
                        ui.selectable_value(&mut app.conv_resize_preset, r.into(), r);
                    }
                });
                ui.add_space(14.0);
                if action_button(
                    ui,
                    lang.pick("Resize Video", "Redimensionar Video"),
                    !app.conv_input_file.is_empty(),
                    accent,
                ) {
                    let stem = file_stem_or(&app.conv_input_file, "resized");
                    let out = Path::new(&app.settings.my_library_path)
                        .join(format!("{stem}-{}.mp4", app.conv_resize_preset));
                    let args = vec![
                        "-y".into(),
                        "-hide_banner".into(),
                        "-i".into(),
                        app.conv_input_file.clone(),
                        "-vf".into(),
                        format!("scale={}", app.conv_resize_preset.replace('x', ":")),
                        "-c:a".into(),
                        "copy".into(),
                        out.to_string_lossy().into(),
                    ];
                    let inp = app.conv_input_file.clone();
                    app.enqueue_ffmpeg_conversion(ConverterTool::Resize, inp, out, args);
                }
            }
            ConverterTool::Chroma => {
                file_picker_row(
                    ui,
                    lang.pick("Foreground greenscreen video", "Video em fundo verde"),
                    &mut app.conv_input_file,
                    lang,
                    pal,
                );
                ui.add_space(6.0);
                file_picker_row(
                    ui,
                    lang.pick("Background video or image", "Video ou imagem de fundo"),
                    &mut app.conv_second_file,
                    lang,
                    pal,
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(lang.pick("Key color (hex):", "Cor chave (hex):"));
                    ui.add(
                        egui::TextEdit::singleline(&mut app.conv_chroma_hex).desired_width(90.0),
                    );
                    ui.add_space(12.0);
                    ui.label(lang.pick("Similarity:", "Similaridade:"));
                    ui.add(egui::Slider::new(&mut app.conv_chroma_similarity, 0.05..=0.80));
                });
                ui.add_space(14.0);
                if action_button(
                    ui,
                    lang.pick("Composite Chroma Key", "Aplicar Chroma Key"),
                    !app.conv_input_file.is_empty() && !app.conv_second_file.is_empty(),
                    accent,
                ) {
                    let stem = file_stem_or(&app.conv_input_file, "chroma");
                    let out = Path::new(&app.settings.my_library_path)
                        .join(format!("{stem}-chroma.mp4"));
                    let args = models::build_chroma_args(
                        &app.conv_input_file,
                        &app.conv_second_file,
                        &out.to_string_lossy(),
                        &app.conv_chroma_hex,
                        app.conv_chroma_similarity,
                    );
                    let inp = app.conv_input_file.clone();
                    app.enqueue_ffmpeg_conversion(ConverterTool::Chroma, inp, out, args);
                }
            }
            ConverterTool::AudioTrack => {
                file_picker_row(
                    ui,
                    lang.pick("Source video", "Video de origem"),
                    &mut app.conv_input_file,
                    lang,
                    pal,
                );
                ui.add_space(6.0);
                file_picker_row(
                    ui,
                    lang.pick("External audio track", "Trilha de audio externa"),
                    &mut app.conv_second_file,
                    lang,
                    pal,
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(lang.pick("Mode:", "Modo:"));
                    ui.selectable_value(
                        &mut app.conv_audio_mode,
                        "replace".into(),
                        lang.pick("Replace video audio", "Substituir audio original"),
                    );
                    ui.selectable_value(
                        &mut app.conv_audio_mode,
                        "mix".into(),
                        lang.pick("Mix with original audio", "Mixar com audio original"),
                    );
                });
                ui.add_space(14.0);
                if action_button(
                    ui,
                    lang.pick("Apply Audio Track", "Aplicar Trilha de Audio"),
                    !app.conv_input_file.is_empty() && !app.conv_second_file.is_empty(),
                    accent,
                ) {
                    let stem = file_stem_or(&app.conv_input_file, "muxed");
                    let out = Path::new(&app.settings.my_library_path)
                        .join(format!("{stem}-audio.mp4"));
                    let args = if app.conv_audio_mode == "replace" {
                        vec![
                            "-y".into(),
                            "-hide_banner".into(),
                            "-i".into(),
                            app.conv_input_file.clone(),
                            "-i".into(),
                            app.conv_second_file.clone(),
                            "-c:v".into(),
                            "copy".into(),
                            "-map".into(),
                            "0:v".into(),
                            "-map".into(),
                            "1:a".into(),
                            "-shortest".into(),
                            out.to_string_lossy().into(),
                        ]
                    } else {
                        vec![
                            "-y".into(),
                            "-hide_banner".into(),
                            "-i".into(),
                            app.conv_input_file.clone(),
                            "-i".into(),
                            app.conv_second_file.clone(),
                            "-filter_complex".into(),
                            "[0:a][1:a]amix=inputs=2:duration=first[a]".into(),
                            "-map".into(),
                            "0:v".into(),
                            "-map".into(),
                            "[a]".into(),
                            "-c:v".into(),
                            "copy".into(),
                            out.to_string_lossy().into(),
                        ]
                    };
                    let inp = app.conv_input_file.clone();
                    app.enqueue_ffmpeg_conversion(ConverterTool::AudioTrack, inp, out, args);
                }
            }
            ConverterTool::Meme => {
                file_picker_row(
                    ui,
                    lang.pick("Source video", "Video de origem"),
                    &mut app.conv_input_file,
                    lang,
                    pal,
                );
                ui.add_space(8.0);
                ui.label(lang.pick("Top text (Impact 72pt):", "Texto superior (Impact 72pt):"));
                ui.add(
                    egui::TextEdit::singleline(&mut app.conv_meme_top)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);
                ui.label(lang.pick(
                    "Bottom text (Impact 72pt):",
                    "Texto inferior (Impact 72pt):",
                ));
                ui.add(
                    egui::TextEdit::singleline(&mut app.conv_meme_bottom)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(14.0);
                if action_button(
                    ui,
                    lang.pick("Render Meme Video", "Renderizar Video Meme"),
                    !app.conv_input_file.is_empty(),
                    accent,
                ) {
                    let dir = PathBuf::from(&app.settings.my_library_path);
                    if let Ok(ass) = backend::write_meme_ass_file(
                        &dir,
                        app.next_id,
                        &app.conv_meme_top,
                        &app.conv_meme_bottom,
                    ) {
                        let escaped_ass = ass
                            .to_string_lossy()
                            .replace('\\', "/")
                            .replace(':', "\\:");
                        let stem = file_stem_or(&app.conv_input_file, "meme");
                        let out = dir.join(format!("{stem}-meme.mp4"));
                        let args = vec![
                            "-y".into(),
                            "-hide_banner".into(),
                            "-i".into(),
                            app.conv_input_file.clone(),
                            "-vf".into(),
                            format!("subtitles='{escaped_ass}'"),
                            "-c:a".into(),
                            "copy".into(),
                            out.to_string_lossy().into(),
                        ];
                        let inp = app.conv_input_file.clone();
                        app.enqueue_ffmpeg_conversion(ConverterTool::Meme, inp, out, args);
                    }
                }
            }
            ConverterTool::Transcribe => {
                file_picker_row(
                    ui,
                    lang.pick("Audio or video file", "Arquivo de audio ou video"),
                    &mut app.conv_input_file,
                    lang,
                    pal,
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(lang.pick("Output format:", "Formato de saida:"));
                    for fmt in ["srt", "vtt", "txt"] {
                        ui.selectable_value(
                            &mut app.conv_trans_format,
                            fmt.into(),
                            fmt.to_uppercase(),
                        );
                    }
                    ui.add_space(12.0);
                    ui.label(lang.pick("Model:", "Modelo:"));
                    egui::ComboBox::from_id_salt("vc_whisper_model")
                        .selected_text(&app.settings.whisper_model_size)
                        .show_ui(ui, |ui| {
                            for m in ["tiny", "base", "small", "medium", "large-v3"] {
                                ui.selectable_value(
                                    &mut app.settings.whisper_model_size,
                                    m.into(),
                                    m,
                                );
                            }
                        });
                    ui.add_space(10.0);
                    ui.label(lang.pick("Language:", "Idioma:"));
                    egui::ComboBox::from_id_salt("vc_whisper_lang")
                        .width(85.0)
                        .selected_text(&app.conv_trans_lang)
                        .show_ui(ui, |ui| {
                            for l in ["auto", "en", "pt", "es", "fr", "de"] {
                                ui.selectable_value(&mut app.conv_trans_lang, l.into(), l);
                            }
                        });
                });

                ui.add_space(8.0);
                let cli_ok = app.runtime_tools.whisper_path.is_some();
                let model_name = app.settings.whisper_model_size.clone();
                let model_ok = backend::resolve_whisper_model_path(&model_name).is_some();
                egui::Frame::NONE
                    .fill(pal.surface)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "whisper-cli: {} | ggml-{model_name}.bin: {}",
                                    if cli_ok {
                                        lang.pick("Ready", "Pronto")
                                    } else {
                                        lang.pick("Not in bin/", "Ausente em bin/")
                                    },
                                    if model_ok {
                                        lang.pick("Downloaded", "Baixado")
                                    } else {
                                        lang.pick("Missing", "Nao baixado")
                                    }
                                ))
                                .size(11.5)
                                .color(if cli_ok && model_ok {
                                    pal.success
                                } else {
                                    pal.warning
                                }),
                            );
                            if let Some(ref dl_m) = app.whisper_downloading_model {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} ({:.0}%)",
                                        app.whisper_download_status,
                                        app.whisper_download_progress * 100.0
                                    ))
                                    .size(11.5)
                                    .color(pal.accent_light),
                                );
                                let _ = dl_m;
                            } else if !model_ok {
                                if theme::tool_button(
                                    ui,
                                    Some(Icon::Download),
                                    &format!(
                                        "{} (ggml-{model_name}.bin)",
                                        lang.pick("1-Click Download Model", "Baixar Modelo em 1-Clique")
                                    ),
                                    true,
                                    pal,
                                )
                                .clicked()
                                {
                                    app.start_whisper_model_download(&model_name);
                                }
                            }
                        });
                    });

                ui.add_space(12.0);
                if action_button(
                    ui,
                    lang.pick("Generate Subtitles", "Gerar Legendas"),
                    !app.conv_input_file.is_empty(),
                    accent,
                ) {
                    let stem = file_stem_or(&app.conv_input_file, "transcript");
                    let desired = Path::new(&app.settings.my_library_path)
                        .join(format!("{stem}.{}", app.conv_trans_format));
                    let out = backend::unique_output_path(&desired, &[]);
                    let out_str = out.to_string_lossy().to_string();
                    let id = app.next_id;
                    app.next_id += 1;
                    app.converter_tasks.insert(
                        0,
                        models::ConverterTask {
                            id,
                            tool: ConverterTool::Transcribe,
                            input_label: app.conv_input_file.clone(),
                            output_path: out_str.clone(),
                            status: TaskStatus::Running,
                            progress: 0.1,
                            duration_sec: None,
                            elapsed_sec: 0,
                            error: None,
                        },
                    );
                    app.queue_expanded = true;
                    backend::spawn_transcribe_task(
                        id,
                        app.conv_input_file.clone(),
                        out_str,
                        app.conv_trans_format.clone(),
                        app.conv_trans_lang.clone(),
                        app.settings.whisper_model_size.clone(),
                        app.settings.whisper_diarize_default,
                        lang,
                        app.worker_tx.clone(),
                    );
                }
            }
            ConverterTool::Tts => {
                ui.label(lang.pick("Narration script:", "Texto para narracao:"));
                ui.add(
                    egui::TextEdit::multiline(&mut app.conv_tts_text)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(lang.pick("Voice:", "Voz:"));
                    egui::ComboBox::from_id_salt("vc_tts_voice")
                        .width(235.0)
                        .selected_text(&app.conv_tts_voice)
                        .show_ui(ui, |ui| {
                            for v in [
                                "en_US - Default Voice (Female)",
                                "en_US - Male Voice",
                                "en_GB - British Voice",
                                "pt_BR - Voz Brasil (Female)",
                                "pt_BR - Voz Brasil (Male)",
                                "es_ES - Voz Espanol",
                            ] {
                                ui.selectable_value(&mut app.conv_tts_voice, v.into(), v);
                            }
                        });
                    ui.add_space(8.0);
                    ui.label(lang.pick("Format:", "Formato:"));
                    ui.selectable_value(&mut app.conv_tts_format, "wav".into(), "WAV");
                    ui.selectable_value(&mut app.conv_tts_format, "mp3".into(), "MP3");
                    ui.add_space(8.0);
                    ui.label("ID:");
                    ui.add(egui::DragValue::new(&mut app.conv_tts_speaker).range(0..=8));
                });
                ui.add_space(14.0);
                if action_button(
                    ui,
                    lang.pick("Synthesize Speech", "Sintetizar Voz"),
                    !app.conv_tts_text.trim().is_empty(),
                    accent,
                ) {
                    let ext = if app.conv_tts_format == "mp3" {
                        "mp3"
                    } else {
                        "wav"
                    };
                    let desired = Path::new(&app.settings.my_library_path)
                        .join(format!("tts-narration.{ext}"));
                    let out = backend::unique_output_path(&desired, &[]);
                    let out_str = out.to_string_lossy().to_string();
                    let id = app.next_id;
                    app.next_id += 1;
                    app.converter_tasks.insert(
                        0,
                        models::ConverterTask {
                            id,
                            tool: ConverterTool::Tts,
                            input_label: app.conv_tts_voice.clone(),
                            output_path: out_str.clone(),
                            status: TaskStatus::Running,
                            progress: 0.2,
                            duration_sec: None,
                            elapsed_sec: 0,
                            error: None,
                        },
                    );
                    app.queue_expanded = true;
                    backend::spawn_tts_task(
                        id,
                        app.conv_tts_text.clone(),
                        app.conv_tts_voice.clone(),
                        out_str,
                        lang,
                        app.worker_tx.clone(),
                    );
                }
            }
        });
}

fn action_button(ui: &mut Ui, label: &str, enabled: bool, color: Color32) -> bool {
    let font = egui::FontId::proportional(14.0);
    let text_col = if enabled {
        Color32::WHITE
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 115)
    };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, text_col);
    let desired = Vec2::new((galley.size().x + 54.0).max(190.0), 40.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);
    let fill = if !enabled {
        theme::with_alpha(color, 95)
    } else if resp.hovered() {
        theme::brighten(color, 18)
    } else {
        color
    };
    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
    let ic_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 20.0, rect.center().y),
        Vec2::splat(16.0),
    );
    icons::paint_icon(ui.painter(), ic_rect, Icon::Play, 14.0, text_col);
    ui.painter().galley(
        Pos2::new(rect.left() + 34.0, rect.center().y - galley.size().y * 0.5),
        galley,
        text_col,
    );
    enabled && resp.clicked()
}

fn file_stem_or(path: &str, fallback: &str) -> String {
    Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

pub fn draw_screen_recorder(app: &mut MediaCatcherApp, ui: &mut Ui, pal: &Palette) {
    let lang = app.lang();
    let page_rect = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(page_rect, CornerRadius::same(12), pal.page_bg);

    let is_rec = app
        .active_recording
        .as_ref()
        .is_some_and(|r| r.kind == "screen");

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(page_rect), |ui| {
        theme::module_header(
            ui,
            Icon::Monitor,
            AppModule::Recorder.header_title(lang),
            pal.module_recorder,
            pal,
            |_| {},
        );

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let inner = ui.available_width() - 40.0;
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.vertical(|ui| {
                    ui.set_width(inner.max(300.0));

                    theme::card_frame(pal, 16).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (prev, _) =
                                ui.allocate_exact_size(Vec2::new(96.0, 54.0), Sense::hover());
                            ui.painter().rect_filled(
                                prev,
                                CornerRadius::same(8),
                                Color32::from_rgb(11, 11, 11),
                            );
                            icons::paint_icon(ui.painter(), prev, Icon::Monitor, 24.0, pal.text_2);
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(match app.sr_mode.as_str() {
                                        "window" => {
                                            lang.pick("WINDOW CAPTURE", "CAPTURA DE JANELA")
                                        }
                                        "area" => {
                                            lang.pick("CUSTOM AREA", "AREA PERSONALIZADA")
                                        }
                                        _ => lang.pick("FULL SCREEN", "TELA INTEIRA"),
                                    })
                                    .size(11.0)
                                    .strong()
                                    .color(pal.module_recorder),
                                );
                                let desc = if app.sr_mode == "area" {
                                    format!(
                                        "{}x{} @ ({}, {})",
                                        app.sr_area_w, app.sr_area_h, app.sr_area_x, app.sr_area_y
                                    )
                                } else {
                                    lang.pick(
                                        "Primary Display - Hardware Desktop Capture",
                                        "Monitor Principal - Captura Real de Tela",
                                    )
                                    .to_string()
                                };
                                ui.label(egui::RichText::new(desc).size(14.0).strong());
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    for (m, lbl) in [
                                        ("area", lang.pick("Custom area", "Area")),
                                        ("window", lang.pick("Window", "Janela")),
                                        ("full", lang.pick("Full Screen", "Tela Inteira")),
                                    ] {
                                        if ui
                                            .add_enabled(
                                                !is_rec,
                                                egui::Button::new(
                                                    egui::RichText::new(lbl).color(
                                                        if app.sr_mode == m {
                                                            Color32::WHITE
                                                        } else {
                                                            pal.text
                                                        },
                                                    ),
                                                )
                                                .fill(if app.sr_mode == m {
                                                    pal.module_recorder
                                                } else {
                                                    pal.hover_bg
                                                })
                                                .corner_radius(CornerRadius::same(8)),
                                            )
                                            .clicked()
                                        {
                                            app.sr_mode = m.into();
                                        }
                                    }
                                },
                            );
                        });

                        if app.sr_mode == "area" {
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                ui.label("X:");
                                ui.add(egui::DragValue::new(&mut app.sr_area_x).range(0..=3840));
                                ui.label("Y:");
                                ui.add(egui::DragValue::new(&mut app.sr_area_y).range(0..=2160));
                                ui.label(lang.pick("Width:", "Largura:"));
                                ui.add(egui::DragValue::new(&mut app.sr_area_w).range(64..=3840));
                                ui.label(lang.pick("Height:", "Altura:"));
                                ui.add(egui::DragValue::new(&mut app.sr_area_h).range(64..=2160));
                            });
                        }
                    });

                    ui.add_space(12.0);

                    theme::card_frame(pal, 16).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(lang.pick("QUALITY", "QUALIDADE"))
                                        .size(11.0)
                                        .color(pal.text_2),
                                );
                                egui::ComboBox::from_id_salt("sr_qual_cb")
                                    .width(150.0)
                                    .selected_text(match app.sr_quality.as_str() {
                                        "low" => lang.pick("Low (CRF 28)", "Baixa (CRF 28)"),
                                        "medium" => lang.pick("Medium (CRF 23)", "Media (CRF 23)"),
                                        _ => lang.pick("High (CRF 20)", "Alta (CRF 20)"),
                                    })
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(
                                            &mut app.sr_quality,
                                            "high".into(),
                                            lang.pick("High (CRF 20)", "Alta (CRF 20)"),
                                        );
                                        ui.selectable_value(
                                            &mut app.sr_quality,
                                            "medium".into(),
                                            lang.pick("Medium (CRF 23)", "Media (CRF 23)"),
                                        );
                                        ui.selectable_value(
                                            &mut app.sr_quality,
                                            "low".into(),
                                            lang.pick("Low (CRF 28)", "Baixa (CRF 28)"),
                                        );
                                    });
                            });
                            ui.add_space(14.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(lang.pick("FRAME RATE", "TAXA DE QUADROS"))
                                        .size(11.0)
                                        .color(pal.text_2),
                                );
                                egui::ComboBox::from_id_salt("sr_fps_cb")
                                    .width(130.0)
                                    .selected_text(format!("{} fps", app.sr_fps))
                                    .show_ui(ui, |ui| {
                                        for f in [15u32, 24, 30, 60] {
                                            ui.selectable_value(
                                                &mut app.sr_fps,
                                                f,
                                                format!("{f} fps"),
                                            );
                                        }
                                    });
                            });
                            ui.add_space(14.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(lang.pick("AUDIO", "AUDIO"))
                                        .size(11.0)
                                        .color(pal.text_2),
                                );
                                let aud_lbl = match app.sr_audio_source.as_str() {
                                    "system" => lang.pick("System audio", "Audio do sistema"),
                                    "mic" => lang.pick("Microphone", "Microfone"),
                                    "both" => lang.pick(
                                        "System audio + microphone",
                                        "Sistema + microfone",
                                    ),
                                    _ => lang.pick("None", "Nenhum"),
                                };
                                egui::ComboBox::from_id_salt("sr_aud_cb")
                                    .width(210.0)
                                    .selected_text(aud_lbl)
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(
                                            &mut app.sr_audio_source,
                                            "none".into(),
                                            lang.pick("None", "Nenhum"),
                                        );
                                        ui.selectable_value(
                                            &mut app.sr_audio_source,
                                            "system".into(),
                                            lang.pick("System audio", "Audio do sistema"),
                                        );
                                        ui.selectable_value(
                                            &mut app.sr_audio_source,
                                            "mic".into(),
                                            lang.pick("Microphone", "Microfone"),
                                        );
                                        ui.selectable_value(
                                            &mut app.sr_audio_source,
                                            "both".into(),
                                            lang.pick(
                                                "System audio + microphone",
                                                "Sistema + microfone",
                                            ),
                                        );
                                    });
                            });
                        });

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.checkbox(
                                &mut app.sr_auto_stop,
                                lang.pick("Auto-stop after", "Parar apos"),
                            );
                            ui.add_enabled(
                                app.sr_auto_stop && !is_rec,
                                egui::DragValue::new(&mut app.sr_auto_stop_minutes).range(1..=480),
                            );
                            ui.label(
                                egui::RichText::new(lang.pick("minutes", "minutos"))
                                    .color(pal.text_2),
                            );
                            ui.add_space(20.0);
                            ui.label(
                                egui::RichText::new(
                                    "Pause: Ctrl+Shift+F8  |  Stop: Ctrl+Shift+F9",
                                )
                                .size(12.0)
                                .monospace()
                                .color(pal.text_2),
                            );
                        });
                    });

                    ui.add_space(12.0);

                    theme::card_frame(pal, 18).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (rec_rect, rec_resp) =
                                ui.allocate_exact_size(Vec2::splat(96.0), Sense::click());
                            let btn_col = if is_rec {
                                pal.danger
                            } else {
                                pal.module_recorder
                            };
                            ui.painter().circle_filled(rec_rect.center(), 46.0, btn_col);
                            if is_rec {
                                icons::paint_icon(
                                    ui.painter(),
                                    rec_rect,
                                    Icon::Stop,
                                    34.0,
                                    Color32::WHITE,
                                );
                            } else {
                                let g = ui.painter().layout_no_wrap(
                                    "REC".into(),
                                    egui::FontId::proportional(16.0),
                                    Color32::WHITE,
                                );
                                ui.painter().galley(
                                    rec_rect.center() - g.size() * 0.5,
                                    g,
                                    Color32::WHITE,
                                );
                            }
                            if rec_resp.clicked() {
                                if is_rec {
                                    app.stop_active_recording();
                                } else {
                                    let area = if app.sr_mode == "area" {
                                        Some((
                                            app.sr_area_x,
                                            app.sr_area_y,
                                            app.sr_area_w,
                                            app.sr_area_h,
                                        ))
                                    } else {
                                        None
                                    };
                                    let auto_s = if app.sr_auto_stop {
                                        Some(app.sr_auto_stop_minutes as u64 * 60)
                                    } else {
                                        None
                                    };
                                    match backend::start_screen_recording(
                                        &app.settings.my_library_path,
                                        app.sr_fps,
                                        &app.sr_quality,
                                        &app.sr_audio_source,
                                        &app.audio_devices,
                                        area,
                                        auto_s,
                                        lang,
                                    ) {
                                        Ok(rec) => app.active_recording = Some(rec),
                                        Err(e) => app.show_toast(e),
                                    }
                                }
                            }

                            if is_rec {
                                ui.add_space(10.0);
                                let paused = app
                                    .active_recording
                                    .as_ref()
                                    .is_some_and(|r| r.is_paused());
                                let (p_rect, p_resp) =
                                    ui.allocate_exact_size(Vec2::splat(64.0), Sense::click());
                                ui.painter().circle_stroke(
                                    p_rect.center(),
                                    30.0,
                                    Stroke::new(3.0_f32, pal.module_recorder),
                                );
                                icons::paint_icon(
                                    ui.painter(),
                                    p_rect,
                                    if paused { Icon::Play } else { Icon::Pause },
                                    24.0,
                                    pal.module_recorder,
                                );
                                if p_resp.clicked() {
                                    if let Some(ref mut r) = app.active_recording {
                                        r.toggle_pause();
                                    }
                                }
                            }

                            ui.add_space(16.0);
                            let elapsed = app
                                .active_recording
                                .as_ref()
                                .filter(|r| r.kind == "screen")
                                .map(|r| r.elapsed_seconds())
                                .unwrap_or(0);
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(backend::format_duration(elapsed))
                                        .size(38.0)
                                        .monospace()
                                        .strong()
                                        .color(if is_rec { pal.text } else { pal.text_faint }),
                                );
                                ui.label(
                                    egui::RichText::new(if is_rec {
                                        lang.pick(
                                            "Recording in progress...",
                                            "Gravacao em andamento...",
                                        )
                                    } else {
                                        lang.pick(
                                            "Click REC to start recording",
                                            "Clique em REC para iniciar a gravacao",
                                        )
                                    })
                                    .size(12.0)
                                    .color(pal.text_2),
                                );
                            });
                        });
                    });

                    ui.add_space(14.0);
                    draw_recent_recordings_section(ui, &app.sr_recent, Icon::Monitor, lang, pal);
                });
            });
            ui.add_space(16.0);
        });
    });
}

pub fn draw_audio_capture(app: &mut MediaCatcherApp, ui: &mut Ui, pal: &Palette) {
    let lang = app.lang();
    let page_rect = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(page_rect, CornerRadius::same(12), pal.page_bg);

    let is_rec = app
        .active_recording
        .as_ref()
        .is_some_and(|r| r.kind == "audio");

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(page_rect), |ui| {
        theme::module_header(
            ui,
            Icon::Microphone,
            AppModule::Audio.header_title(lang),
            pal.module_audio,
            pal,
            |_| {},
        );

        egui::ScrollArea::vertical().show(ui, |ui| {
            let inner = (ui.available_width() - 40.0).max(300.0);
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.vertical(|ui| {
                    ui.set_width(inner);

                    theme::card_frame(pal, 16).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(lang.pick(
                                        "AUDIO DEVICE",
                                        "DISPOSITIVO DE AUDIO",
                                    ))
                                    .size(11.0)
                                    .color(pal.text_2),
                                );
                                let sel_txt = if app.ac_selected_device.is_empty() {
                                    lang.pick("(no audio input detected)", "(nenhuma entrada detectada)")
                                } else {
                                    app.ac_selected_device.as_str()
                                };
                                egui::ComboBox::from_id_salt("ac_dev_cb")
                                    .width(240.0)
                                    .selected_text(sel_txt)
                                    .show_ui(ui, |ui| {
                                        for d in &app.audio_devices {
                                            ui.selectable_value(
                                                &mut app.ac_selected_device,
                                                d.clone(),
                                                d,
                                            );
                                        }
                                    });
                            });
                            if theme::icon_button(
                                ui,
                                30.0,
                                Icon::Refresh,
                                15.0,
                                pal.text_2,
                                lang.pick("Refresh audio devices", "Atualizar dispositivos"),
                                pal,
                            )
                            .clicked()
                            {
                                app.refresh_devices();
                            }
                            ui.add_space(10.0);
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new("CODEC").size(11.0).color(pal.text_2));
                                egui::ComboBox::from_id_salt("ac_codec_cb")
                                    .width(150.0)
                                    .selected_text(app.ac_codec.to_uppercase())
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut app.ac_codec, "mp3".into(), "MP3");
                                        ui.selectable_value(&mut app.ac_codec, "aac".into(), "AAC");
                                        ui.selectable_value(
                                            &mut app.ac_codec,
                                            "wav".into(),
                                            "WAV (PCM)",
                                        );
                                        ui.selectable_value(
                                            &mut app.ac_codec,
                                            "flac".into(),
                                            "FLAC",
                                        );
                                    });
                            });
                            ui.add_space(14.0);
                            let lossless = app.ac_codec == "wav" || app.ac_codec == "flac";
                            ui.add_enabled_ui(!lossless && !is_rec, |ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new("BITRATE (KBPS)")
                                            .size(11.0)
                                            .color(pal.text_2),
                                    );
                                    egui::ComboBox::from_id_salt("ac_br_cb")
                                        .width(120.0)
                                        .selected_text(format!("{} kbps", app.ac_bitrate))
                                        .show_ui(ui, |ui| {
                                            for b in [96u32, 128, 160, 192, 256, 320] {
                                                ui.selectable_value(
                                                    &mut app.ac_bitrate,
                                                    b,
                                                    format!("{b} kbps"),
                                                );
                                            }
                                        });
                                });
                            });
                        });
                    });

                    ui.add_space(12.0);
                    theme::card_frame(pal, 18).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (btn_r, btn_resp) =
                                ui.allocate_exact_size(Vec2::splat(96.0), Sense::click());
                            let col = if is_rec {
                                pal.danger
                            } else {
                                pal.module_audio
                            };
                            ui.painter().circle_filled(btn_r.center(), 46.0, col);
                            if is_rec {
                                icons::paint_icon(
                                    ui.painter(),
                                    btn_r,
                                    Icon::Stop,
                                    34.0,
                                    Color32::WHITE,
                                );
                            } else {
                                icons::paint_icon(
                                    ui.painter(),
                                    btn_r,
                                    Icon::Microphone,
                                    36.0,
                                    Color32::WHITE,
                                );
                            }
                            if btn_resp.clicked() {
                                if is_rec {
                                    app.stop_active_recording();
                                } else {
                                    match backend::start_audio_recording(
                                        &app.settings.my_library_path,
                                        &app.ac_selected_device,
                                        &app.ac_codec,
                                        app.ac_bitrate,
                                        lang,
                                    ) {
                                        Ok(r) => app.active_recording = Some(r),
                                        Err(e) => app.show_toast(e),
                                    }
                                }
                            }

                            ui.add_space(16.0);
                            let elapsed = app
                                .active_recording
                                .as_ref()
                                .filter(|r| r.kind == "audio")
                                .map(|r| r.elapsed_seconds())
                                .unwrap_or(0);
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(backend::format_duration(elapsed))
                                        .size(38.0)
                                        .monospace()
                                        .strong()
                                        .color(if is_rec { pal.text } else { pal.text_faint }),
                                );
                                ui.label(
                                    egui::RichText::new(if is_rec {
                                        lang.pick(
                                            "Recording in progress...",
                                            "Gravacao em andamento...",
                                        )
                                    } else if app.audio_devices.is_empty() {
                                        lang.pick(
                                            "No microphone or loopback source detected",
                                            "Nenhum microfone ou fonte de loopback detectado",
                                        )
                                    } else {
                                        lang.pick(
                                            "Press the button to start recording",
                                            "Pressione o botao para iniciar a gravacao",
                                        )
                                    })
                                    .size(12.0)
                                    .color(pal.text_2),
                                );
                            });
                        });
                    });

                    ui.add_space(14.0);
                    draw_recent_recordings_section(ui, &app.ac_recent, Icon::Music, lang, pal);
                });
            });
            ui.add_space(16.0);
        });
    });
}

pub fn draw_device_capture(app: &mut MediaCatcherApp, ui: &mut Ui, pal: &Palette) {
    let lang = app.lang();
    let page_rect = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(page_rect, CornerRadius::same(12), pal.page_bg);

    let is_rec = app
        .active_recording
        .as_ref()
        .is_some_and(|r| r.kind == "device");
    let disp_lib = app.display_library_path();

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(page_rect), |ui| {
        theme::module_header(
            ui,
            Icon::Camera,
            AppModule::Device.header_title(lang),
            pal.module_device,
            pal,
            |_| {},
        );

        let body = ui.available_rect_before_wrap().shrink(20.0);
        let right_w = 340.0;
        let left_w = (body.width() - right_w - 20.0).max(260.0);
        let left_r = Rect::from_min_size(body.min, Vec2::new(left_w, body.height()));
        let right_r = Rect::from_min_size(
            Pos2::new(left_r.right() + 20.0, body.top()),
            Vec2::new(right_w, body.height()),
        );

        let mut l_ui = ui.new_child(egui::UiBuilder::new().max_rect(left_r));
        let (prev_r, _) = l_ui.allocate_exact_size(Vec2::new(left_w, 290.0), Sense::hover());
        l_ui.painter()
            .rect_filled(prev_r, CornerRadius::same(12), Color32::BLACK);
        icons::paint_icon(
            l_ui.painter(),
            prev_r,
            Icon::Camera,
            42.0,
            Color32::from_gray(95),
        );
        let preview_caption = if app.dc_video_device.is_empty() {
            lang.pick(
                "No camera connected - connect a webcam and click Refresh",
                "Nenhuma camera conectada - conecte uma webcam e clique em Atualizar",
            )
            .to_string()
        } else {
            format!("{} - {}", app.dc_video_device, app.dc_resolution)
        };
        let label_galley = l_ui.painter().layout_no_wrap(
            preview_caption,
            egui::FontId::proportional(12.5),
            Color32::from_gray(145),
        );
        l_ui.painter().galley(
            Pos2::new(
                prev_r.center().x - label_galley.size().x * 0.5,
                prev_r.center().y + 30.0,
            ),
            label_galley,
            Color32::from_gray(145),
        );
        if is_rec {
            let elapsed = app
                .active_recording
                .as_ref()
                .map(|r| r.elapsed_seconds())
                .unwrap_or(0);
            let badge = Rect::from_min_size(prev_r.min + Vec2::splat(12.0), Vec2::new(96.0, 22.0));
            l_ui.painter()
                .rect_filled(badge, CornerRadius::same(4), pal.danger);
            let bg = l_ui.painter().layout_no_wrap(
                format!("REC - {}", backend::format_duration(elapsed)),
                egui::FontId::proportional(11.0),
                Color32::WHITE,
            );
            l_ui.painter()
                .galley(badge.center() - bg.size() * 0.5, bg, Color32::WHITE);
        }
        l_ui.add_space(12.0);
        egui::ScrollArea::vertical()
            .id_salt("dc_recent_scroll")
            .show(&mut l_ui, |ui| {
                draw_recent_recordings_section(ui, &app.dc_recent, Icon::Camera, lang, pal);
            });

        let mut r_ui = ui.new_child(egui::UiBuilder::new().max_rect(right_r));
        theme::card_frame(pal, 14).show(&mut r_ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(lang.pick("Video device", "Dispositivo de video"))
                        .size(11.5)
                        .color(pal.text_2),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::tool_button(
                        ui,
                        Some(Icon::Refresh),
                        lang.pick("Refresh", "Atualizar"),
                        false,
                        pal,
                    )
                    .clicked()
                    {
                        app.refresh_devices();
                    }
                });
            });
            let v_txt = if app.dc_video_device.is_empty() {
                lang.pick("(no camera detected)", "(nenhuma camera detectada)")
            } else {
                app.dc_video_device.as_str()
            };
            egui::ComboBox::from_id_salt("dc_vid_cb")
                .width(ui.available_width())
                .selected_text(v_txt)
                .show_ui(ui, |ui| {
                    for v in &app.video_devices {
                        ui.selectable_value(&mut app.dc_video_device, v.clone(), v);
                    }
                });
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(lang.pick("Audio device", "Dispositivo de audio"))
                    .size(11.5)
                    .color(pal.text_2),
            );
            let a_txt = if app.dc_audio_device.is_empty() {
                lang.pick("(no audio)", "(sem audio)")
            } else {
                app.dc_audio_device.as_str()
            };
            egui::ComboBox::from_id_salt("dc_aud_cb")
                .width(ui.available_width())
                .selected_text(a_txt)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut app.dc_audio_device,
                        String::new(),
                        lang.pick("(no audio)", "(sem audio)"),
                    );
                    for a in &app.audio_devices {
                        ui.selectable_value(&mut app.dc_audio_device, a.clone(), a);
                    }
                });
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(lang.pick("Resolution", "Resolucao"))
                    .size(11.5)
                    .color(pal.text_2),
            );
            egui::ComboBox::from_id_salt("dc_res_cb")
                .width(ui.available_width())
                .selected_text(&app.dc_resolution)
                .show_ui(ui, |ui| {
                    for res in [
                        "3840x2160",
                        "1920x1080",
                        "1280x720",
                        "854x480",
                        "640x480",
                    ] {
                        ui.selectable_value(&mut app.dc_resolution, res.into(), res);
                    }
                });
        });

        r_ui.add_space(12.0);
        theme::card_frame(pal, 12).show(&mut r_ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width(240.0);
                    ui.label(
                        egui::RichText::new(lang.pick("Output folder", "Pasta de saida"))
                            .size(11.0)
                            .color(pal.text_2),
                    );
                    ui.label(egui::RichText::new(&disp_lib).size(11.5).monospace());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::icon_button(
                        ui,
                        28.0,
                        Icon::FolderOpen,
                        15.0,
                        pal.warning,
                        lang.pick("Change output folder", "Alterar pasta de saida"),
                        pal,
                    )
                    .clicked()
                    {
                        if let Some(f) = rfd::FileDialog::new().pick_folder() {
                            app.settings.my_library_path = f.to_string_lossy().to_string();
                            app.persist_settings();
                            app.refresh_library();
                        }
                    }
                });
            });
        });

        r_ui.add_space(12.0);
        let btn_label = if is_rec {
            let e = app
                .active_recording
                .as_ref()
                .map(|r| r.elapsed_seconds())
                .unwrap_or(0);
            format!("{} ({})", lang.pick("STOP", "PARAR"), backend::format_duration(e))
        } else {
            lang.pick("Start Recording", "Iniciar Gravacao").to_string()
        };
        if r_ui
            .add(
                egui::Button::new(
                    egui::RichText::new(btn_label)
                        .size(15.0)
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(if is_rec {
                    pal.danger
                } else {
                    pal.module_device
                })
                .corner_radius(CornerRadius::same(12))
                .min_size(Vec2::new(right_w, 50.0)),
            )
            .clicked()
        {
            if is_rec {
                app.stop_active_recording();
            } else {
                match backend::start_device_recording(
                    &app.settings.my_library_path,
                    &app.dc_video_device,
                    &app.dc_audio_device,
                    &app.dc_resolution,
                    lang,
                ) {
                    Ok(rec) => app.active_recording = Some(rec),
                    Err(e) => app.show_toast(e),
                }
            }
        }
    });
}

fn draw_recent_recordings_section(
    ui: &mut Ui,
    items: &[models::LibraryItem],
    icon: Icon,
    lang: Lang,
    pal: &Palette,
) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
        icons::paint_icon(ui.painter(), r, Icon::Clock, 16.0, pal.text_2);
        ui.label(
            egui::RichText::new(lang.pick("Recent recordings", "Gravacoes recentes"))
                .size(14.0)
                .strong(),
        );
    });
    ui.add_space(6.0);
    if items.is_empty() {
        let (box_r, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 88.0), Sense::hover());
        ui.painter().rect_stroke(
            box_r,
            CornerRadius::same(10),
            Stroke::new(1.0_f32, pal.divider),
            StrokeKind::Inside,
        );
        icons::paint_icon(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(box_r.center().x, box_r.top() + 26.0),
                Vec2::splat(28.0),
            ),
            icon,
            24.0,
            pal.text_faint,
        );
        let g = ui.painter().layout_no_wrap(
            lang.pick(
                "No recordings yet - recordings will appear here",
                "Nenhuma gravacao ainda - suas gravacoes aparecerao aqui",
            )
            .into(),
            egui::FontId::proportional(12.5),
            pal.text_faint,
        );
        ui.painter().galley(
            Pos2::new(box_r.center().x - g.size().x * 0.5, box_r.top() + 52.0),
            g,
            pal.text_faint,
        );
    } else {
        for it in items.iter().take(8) {
            theme::card_frame(pal, 10).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&it.name).strong());
                    ui.label(
                        egui::RichText::new(backend::format_bytes(it.size_bytes))
                            .size(11.5)
                            .color(pal.text_2),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::icon_button(
                            ui,
                            26.0,
                            Icon::Play,
                            15.0,
                            pal.accent,
                            lang.pick("Play", "Reproduzir"),
                            pal,
                        )
                        .clicked()
                        {
                            backend::open_in_os(&it.path);
                        }
                    });
                });
            });
            ui.add_space(4.0);
        }
    }
}

pub fn draw_link_history(app: &mut MediaCatcherApp, ui: &mut Ui, pal: &Palette) {
    let lang = app.lang();
    let page_rect = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(page_rect, CornerRadius::same(12), pal.page_bg);

    let mut load_url: Option<String> = None;
    let mut remove_url: Option<String> = None;

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(page_rect), |ui| {
        theme::module_header(
            ui,
            Icon::Clock,
            AppModule::LinkHistory.header_title(lang),
            pal.accent,
            pal,
            |ui| {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let (s_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    icons::paint_icon(ui.painter(), s_r, Icon::Search, 14.0, pal.text_faint);
                    ui.add(
                        egui::TextEdit::singleline(&mut app.history_search)
                            .desired_width((ui.available_width() - 150.0).max(160.0))
                            .hint_text(lang.pick("Search history...", "Pesquisar historico...")),
                    );
                    if theme::tool_button(
                        ui,
                        Some(Icon::Trash),
                        lang.pick("Clear history", "Limpar historico"),
                        false,
                        pal,
                    )
                    .clicked()
                    {
                        app.link_history.clear();
                        backend::save_link_history(&app.link_history);
                    }
                });
            },
        );

        let q = app.history_search.trim().to_lowercase();
        let filtered: Vec<_> = app
            .link_history
            .iter()
            .filter(|e| {
                q.is_empty()
                    || e.title.to_lowercase().contains(&q)
                    || e.url.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        if filtered.is_empty() {
            let rest = ui.available_rect_before_wrap();
            let faint = theme::with_alpha(pal.text, 90);
            let c = rest.center();
            icons::paint_icon(
                ui.painter(),
                Rect::from_center_size(Pos2::new(c.x, c.y - 24.0), Vec2::splat(56.0)),
                Icon::Clock,
                52.0,
                faint,
            );
            let g = ui.painter().layout_no_wrap(
                lang.pick("No links in history yet", "Nenhum link no historico ainda")
                    .into(),
                egui::FontId::proportional(16.0),
                faint,
            );
            ui.painter()
                .galley(Pos2::new(c.x - g.size().x * 0.5, c.y + 16.0), g, faint);
        } else {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(8.0);
                for entry in filtered {
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        let w = (ui.available_width() - 24.0).max(180.0);
                        theme::card_frame(pal, 10).show(ui, |ui| {
                            ui.set_width(w - 20.0);
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(&entry.title).strong());
                                    ui.label(
                                        egui::RichText::new(&entry.url)
                                            .size(11.5)
                                            .color(pal.text_2),
                                    );
                                    ui.label(
                                        egui::RichText::new(&entry.timestamp_label)
                                            .size(10.0)
                                            .color(pal.text_faint),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if theme::icon_button(
                                            ui,
                                            28.0,
                                            Icon::Trash,
                                            14.0,
                                            pal.text_2,
                                            lang.pick("Remove", "Remover"),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            remove_url = Some(entry.url.clone());
                                        }
                                        if theme::tool_button(
                                            ui,
                                            Some(Icon::Download),
                                            lang.pick("Load URL", "Carregar URL"),
                                            false,
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            load_url = Some(entry.url.clone());
                                        }
                                    },
                                );
                            });
                        });
                    });
                    ui.add_space(4.0);
                }
            });
        }
    });

    if let Some(ru) = remove_url {
        app.link_history.retain(|e| e.url != ru);
        backend::save_link_history(&app.link_history);
    }
    if let Some(lu) = load_url {
        app.url_input = lu;
        app.navigate_to(AppModule::Downloader);
    }
}

pub fn draw_settings(app: &mut MediaCatcherApp, ctx: &egui::Context, ui: &mut Ui, pal: &Palette) {
    let lang = app.lang();
    let page_rect = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(page_rect, CornerRadius::same(12), pal.page_bg);

    let mut changed = false;
    let mut request_whisper_dl: Option<String> = None;

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(page_rect), |ui| {
        theme::module_header(
            ui,
            Icon::Settings,
            AppModule::Settings.header_title(lang),
            pal.accent,
            pal,
            |ui| {
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    for tab in SettingsTab::ALL {
                        let active = app.settings_tab == tab;
                        if theme::tool_button(ui, Some(tab.icon()), tab.label(lang), active, pal)
                            .clicked()
                        {
                            app.settings_tab = tab;
                        }
                    }
                });
            },
        );

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 24.0).max(280.0));
                    theme::card_frame(pal, 16).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        match app.settings_tab {
                            SettingsTab::General => {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(lang.pick(
                                            "Interface language:",
                                            "Idioma da interface:",
                                        ))
                                        .size(13.5),
                                    );
                                    if ui
                                        .selectable_label(lang == Lang::En, "English (EN)")
                                        .clicked()
                                    {
                                        app.settings.language = "en".into();
                                        changed = true;
                                    }
                                    if ui
                                        .selectable_label(
                                            lang == Lang::Pt,
                                            "Portugues - Brasil (PT)",
                                        )
                                        .clicked()
                                    {
                                        app.settings.language = "pt".into();
                                        changed = true;
                                    }
                                });
                                ui.add_space(6.0);
                                setting_switch_row(
                                    ui,
                                    lang.pick("Confirm on close", "Confirmar ao fechar"),
                                    &mut app.settings.confirm_on_close,
                                    pal,
                                    &mut changed,
                                );
                                setting_switch_row(
                                    ui,
                                    lang.pick(
                                        "Restore session at startup",
                                        "Restaurar sessao ao iniciar",
                                    ),
                                    &mut app.settings.restore_session,
                                    pal,
                                    &mut changed,
                                );
                                setting_switch_row(
                                    ui,
                                    lang.pick(
                                        "Disable links history",
                                        "Desativar historico de links",
                                    ),
                                    &mut app.settings.disable_links_history,
                                    pal,
                                    &mut changed,
                                );
                                setting_switch_row(
                                    ui,
                                    lang.pick(
                                        "Check for updates once a day in the background",
                                        "Verificar atualizacoes diariamente em segundo plano",
                                    ),
                                    &mut app.settings.auto_update_check,
                                    pal,
                                    &mut changed,
                                );
                                setting_switch_row(
                                    ui,
                                    lang.pick(
                                        "Notify when a download completes",
                                        "Notificar quando um download concluir",
                                    ),
                                    &mut app.settings.notify_on_complete,
                                    pal,
                                    &mut changed,
                                );
                                setting_switch_row(
                                    ui,
                                    lang.pick(
                                        "Notify when a download fails",
                                        "Notificar quando um download falhar",
                                    ),
                                    &mut app.settings.notify_on_error,
                                    pal,
                                    &mut changed,
                                );
                                ui.separator();
                                ui.label(
                                    egui::RichText::new(lang.pick(
                                        "Extractor rate limiting",
                                        "Controle de taxa de requisicoes",
                                    ))
                                    .strong(),
                                );
                                ui.horizontal(|ui| {
                                    ui.label(lang.pick(
                                        "Sleep between requests (s):",
                                        "Pausa entre requisicoes (s):",
                                    ));
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(
                                                &mut app.settings.sleep_interval_requests,
                                            )
                                            .range(0..=300),
                                        )
                                        .changed();
                                    ui.add_space(12.0);
                                    ui.label(lang.pick(
                                        "Sleep before each download (s):",
                                        "Pausa antes de cada download (s):",
                                    ));
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(&mut app.settings.sleep_interval)
                                                .range(0..=300),
                                        )
                                        .changed();
                                });
                            }
                            SettingsTab::Appearance => {
                                let mut dark = app.settings.dark_theme;
                                let mut dark_changed = false;
                                setting_switch_row(
                                    ui,
                                    lang.pick("Dark theme", "Tema escuro"),
                                    &mut dark,
                                    pal,
                                    &mut dark_changed,
                                );
                                if dark_changed {
                                    app.settings.dark_theme = dark;
                                    app.palette().apply(ctx);
                                    changed = true;
                                }
                                ui.add_space(8.0);
                                ui.horizontal(|ui| {
                                    ui.label(lang.pick("Color theme", "Cor de destaque"));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            for theme in AccentTheme::ALL.into_iter().rev() {
                                                let (r, resp) = ui.allocate_exact_size(
                                                    Vec2::splat(36.0),
                                                    Sense::click(),
                                                );
                                                ui.painter()
                                                    .circle_filled(r.center(), 17.0, theme.accent());
                                                if app.settings.color_theme == theme.index() {
                                                    ui.painter().circle_stroke(
                                                        r.center(),
                                                        17.0,
                                                        Stroke::new(3.0_f32, Color32::WHITE),
                                                    );
                                                    icons::paint_icon(
                                                        ui.painter(),
                                                        r,
                                                        Icon::Check,
                                                        15.0,
                                                        Color32::WHITE,
                                                    );
                                                }
                                                if resp.on_hover_text(theme.label()).clicked() {
                                                    app.settings.color_theme = theme.index();
                                                    app.palette().apply(ctx);
                                                    changed = true;
                                                }
                                            }
                                        },
                                    );
                                });
                            }
                            SettingsTab::Downloads => {
                                ui.horizontal(|ui| {
                                    ui.label(lang.pick(
                                        "Simultaneous downloads (1-16):",
                                        "Downloads simultaneos (1-16):",
                                    ));
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(
                                                &mut app.settings.simultaneous_downloads,
                                            )
                                            .range(1..=16),
                                        )
                                        .changed();
                                });
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label(lang.pick(
                                        "Simultaneous conversions (1-8):",
                                        "Conversoes simultaneas (1-8):",
                                    ));
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(
                                                &mut app.settings.simultaneous_conversions,
                                            )
                                            .range(1..=8),
                                        )
                                        .changed();
                                });
                                ui.add_space(6.0);
                                setting_switch_row(
                                    ui,
                                    lang.pick(
                                        "Auto-retry blocked downloads (HTTP 403 / 429 / network)",
                                        "Retentar automaticamente downloads bloqueados (HTTP 403 / 429 / rede)",
                                    ),
                                    &mut app.settings.auto_retry_on_blocked,
                                    pal,
                                    &mut changed,
                                );
                                ui.horizontal(|ui| {
                                    ui.label(lang.pick(
                                        "Auto-retry delay (s, min 10):",
                                        "Intervalo de retentativa (s, min 10):",
                                    ));
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(
                                                &mut app.settings.auto_retry_delay_seconds,
                                            )
                                            .range(10..=900),
                                        )
                                        .changed();
                                    ui.add_space(12.0);
                                    ui.label(lang.pick(
                                        "Max retry attempts:",
                                        "Tentativas maximas:",
                                    ));
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(
                                                &mut app.settings.auto_retry_max_attempts,
                                            )
                                            .range(1..=20),
                                        )
                                        .changed();
                                });
                            }
                            SettingsTab::Network => {
                                setting_switch_row(
                                    ui,
                                    lang.pick("Use HTTP/SOCKS proxy", "Usar proxy HTTP/SOCKS"),
                                    &mut app.settings.use_proxy,
                                    pal,
                                    &mut changed,
                                );
                                ui.horizontal(|ui| {
                                    ui.label(lang.pick("Proxy host:", "Servidor proxy:"));
                                    changed |= ui
                                        .add(
                                            egui::TextEdit::singleline(
                                                &mut app.settings.proxy_address,
                                            )
                                            .desired_width(220.0)
                                            .hint_text("127.0.0.1"),
                                        )
                                        .changed();
                                    ui.label(lang.pick("Port:", "Porta:"));
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(&mut app.settings.proxy_port)
                                                .range(1..=65535),
                                        )
                                        .changed();
                                });
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label(lang.pick(
                                        "Connection timeout (seconds):",
                                        "Tempo limite de conexao (segundos):",
                                    ));
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(&mut app.settings.timeout_seconds)
                                                .range(5..=600),
                                        )
                                        .changed();
                                });
                            }
                            SettingsTab::Cast => {
                                ui.horizontal(|ui| {
                                    let (b_r, _) =
                                        ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                                    ui.painter()
                                        .circle_filled(b_r.center(), 12.0, pal.module_cast);
                                    icons::paint_icon(
                                        ui.painter(),
                                        b_r,
                                        Icon::Cast,
                                        13.0,
                                        Color32::WHITE,
                                    );
                                    ui.label(
                                        egui::RichText::new(lang.pick(
                                            "DLNA / UPnP LAN Streaming",
                                            "Transmissao DLNA / UPnP na Rede Local",
                                        ))
                                        .strong(),
                                    );
                                });
                                ui.add_space(6.0);
                                setting_switch_row(
                                    ui,
                                    lang.pick(
                                        "Act as UPnP / DLNA media receiver on LAN",
                                        "Atuar como receptor UPnP / DLNA na rede local",
                                    ),
                                    &mut app.settings.upnp_receiver_enabled,
                                    pal,
                                    &mut changed,
                                );
                                ui.horizontal(|ui| {
                                    ui.label(lang.pick(
                                        "Receiver display name:",
                                        "Nome do receptor:",
                                    ));
                                    changed |= ui
                                        .add(
                                            egui::TextEdit::singleline(
                                                &mut app.settings.upnp_receiver_device_name,
                                            )
                                            .desired_width(240.0),
                                        )
                                        .changed();
                                });
                            }
                            SettingsTab::Telegram => {
                                setting_switch_row(
                                    ui,
                                    lang.pick(
                                        "Enable Telegram remote download bot",
                                        "Ativar bot remoto de downloads no Telegram",
                                    ),
                                    &mut app.settings.telegram_bot_enabled,
                                    pal,
                                    &mut changed,
                                );
                                ui.horizontal(|ui| {
                                    ui.label(lang.pick("Bot token:", "Token do bot:"));
                                    changed |= ui
                                        .add(
                                            egui::TextEdit::singleline(
                                                &mut app.settings.telegram_bot_token,
                                            )
                                            .password(true)
                                            .desired_width(280.0),
                                        )
                                        .changed();
                                });
                            }
                            SettingsTab::Transcription => {
                                ui.horizontal(|ui| {
                                    ui.label(lang.pick(
                                        "Default Whisper model:",
                                        "Modelo Whisper padrao:",
                                    ));
                                    for m in ["tiny", "base", "small", "medium", "large-v3"] {
                                        if ui
                                            .selectable_value(
                                                &mut app.settings.whisper_model_size,
                                                m.into(),
                                                m,
                                            )
                                            .changed()
                                        {
                                            changed = true;
                                        }
                                    }
                                });
                                ui.add_space(8.0);
                                let sel_model = app.settings.whisper_model_size.clone();
                                let present =
                                    backend::resolve_whisper_model_path(&sel_model).is_some();
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "ggml-{sel_model}.bin: {}",
                                            if present {
                                                lang.pick("Installed in models/", "Instalado em models/")
                                            } else {
                                                lang.pick("Not downloaded yet", "Ainda nao baixado")
                                            }
                                        ))
                                        .color(if present { pal.success } else { pal.warning }),
                                    );
                                    if app.whisper_downloading_model.is_some() {
                                        ui.label(format!(
                                            "{} ({:.0}%)",
                                            app.whisper_download_status,
                                            app.whisper_download_progress * 100.0
                                        ));
                                    } else {
                                        for m in ["base", "small"] {
                                            let m_ok =
                                                backend::resolve_whisper_model_path(m).is_some();
                                            if !m_ok
                                                && theme::tool_button(
                                                    ui,
                                                    Some(Icon::Download),
                                                    &format!(
                                                        "{} ggml-{m}.bin",
                                                        lang.pick("1-Click Download", "Baixar 1-Clique")
                                                    ),
                                                    true,
                                                    pal,
                                                )
                                                .clicked()
                                            {
                                                request_whisper_dl = Some(m.to_string());
                                            }
                                        }
                                    }
                                });
                                ui.add_space(8.0);
                                setting_switch_row(
                                    ui,
                                    lang.pick(
                                        "Speaker diarization by default",
                                        "Separacao de interlocutores por padrao",
                                    ),
                                    &mut app.settings.whisper_diarize_default,
                                    pal,
                                    &mut changed,
                                );
                            }
                            SettingsTab::License => {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{}: {}",
                                        lang.pick("Active edition", "Edicao ativa"),
                                        app.settings.license_tier.to_uppercase()
                                    ))
                                    .strong(),
                                );
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label("Email:");
                                    changed |= ui
                                        .add(
                                            egui::TextEdit::singleline(
                                                &mut app.settings.license_email,
                                            )
                                            .desired_width(220.0),
                                        )
                                        .changed();
                                });
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(lang.pick("Key:", "Chave:"));
                                    changed |= ui
                                        .add(
                                            egui::TextEdit::singleline(
                                                &mut app.settings.license_key,
                                            )
                                            .desired_width(240.0)
                                            .hint_text("XXXX-XXXX-XXXX-XXXX"),
                                        )
                                        .changed();
                                    if theme::tool_button(
                                        ui,
                                        None,
                                        lang.pick("Activate", "Ativar"),
                                        true,
                                        pal,
                                    )
                                    .clicked()
                                        && !app.settings.license_key.trim().is_empty()
                                    {
                                        app.settings.license_tier = "pro".into();
                                        changed = true;
                                    }
                                });
                            }
                        }
                    });
                });
            });
            ui.add_space(16.0);
        });
    });

    if let Some(m) = request_whisper_dl {
        app.start_whisper_model_download(&m);
    }
    if changed {
        app.persist_settings();
    }
}

fn setting_switch_row(
    ui: &mut Ui,
    label: &str,
    val: &mut bool,
    pal: &Palette,
    changed: &mut bool,
) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).size(13.5));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if theme::toggle_switch(ui, val, pal).changed() {
                *changed = true;
            }
        });
    });
    ui.add_space(6.0);
}
