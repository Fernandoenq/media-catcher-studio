use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Menu,
    ArrowLeft,
    ArrowRight,
    DotsVertical,
    Close,
    CloudDownload,
    Library,
    Video,
    Monitor,
    Microphone,
    Camera,
    Link,
    Paste,
    Tune,
    Clock,
    Download,
    ChevronDown,
    ChevronRight,
    Swap,
    FolderOutline,
    FolderOpen,
    Play,
    Pause,
    Stop,
    Trash,
    Search,
    Refresh,
    Magnet,
    Music,
    Short,
    Join,
    Split,
    Resize,
    Palette,
    Subtitles,
    Voice,
    Meme,
    Settings,
    QrCode,
    Cast,
    Check,
    Sun,
    Moon,
    Info,
}

/// Neutral geometric emblem for the 48x48 rail badge and 42x42 drawer header (no copyrighted logos).
pub fn paint_app_emblem(painter: &Painter, rect: Rect, accent: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.5;
    painter.circle_filled(
        c + Vec2::new(0.0, 2.0),
        r,
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 60),
    );
    painter.circle_filled(c, r - 1.0, accent);
    painter.circle_filled(
        c - Vec2::new(r * 0.14, r * 0.14),
        r * 0.68,
        Color32::from_rgba_unmultiplied(255, 255, 255, 32),
    );
    painter.circle_stroke(
        c,
        r - 1.5,
        Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 90)),
    );
    // Clean geometric media-download prism inside the badge
    let s = r * 0.44;
    let stroke = Stroke::new(2.2_f32, Color32::WHITE);
    painter.line_segment([Pos2::new(c.x, c.y - s * 0.85), Pos2::new(c.x, c.y + s * 0.35)], stroke);
    painter.line_segment(
        [Pos2::new(c.x - s * 0.55, c.y - s * 0.12), Pos2::new(c.x, c.y + s * 0.42)],
        stroke,
    );
    painter.line_segment(
        [Pos2::new(c.x + s * 0.55, c.y - s * 0.12), Pos2::new(c.x, c.y + s * 0.42)],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(c.x - s * 0.72, c.y + s * 0.82),
            Pos2::new(c.x + s * 0.72, c.y + s * 0.82),
        ],
        stroke,
    );
}

fn point_segment_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let wx = px - ax;
    let wy = py - ay;
    let len_sq = vx * vx + vy * vy;
    let t = if len_sq > 1e-6 {
        ((wx * vx + wy * vy) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = px - (ax + t * vx);
    let dy = py - (ay + t * vy);
    (dx * dx + dy * dy).sqrt()
}

/// Generates a 64x64 anti-aliased SDF vector `egui::IconData` (neutral geometric media emblem).
pub fn generate_app_icon_64() -> egui::IconData {
    const W: u32 = 64;
    const H: u32 = 64;
    let mut rgba = vec![0u8; (W * H * 4) as usize];
    let cx = 32.0_f32;
    let cy = 32.0_f32;
    let outer_r = 29.0_f32;

    for y in 0..H {
        for x in 0..W {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dist_center = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            let disc_cov = (outer_r + 0.5 - dist_center).clamp(0.0, 1.0);
            if disc_cov <= 0.0 {
                continue;
            }

            // Diagonal vibrant pink-magenta gradient (#F06292 -> #E91E63 -> #AD1457)
            let grad = (((px - 10.0) + (py - 10.0)) / 88.0).clamp(0.0, 1.0);
            let mut r = 240.0 * (1.0 - grad) + 173.0 * grad;
            let mut g = 72.0 * (1.0 - grad) + 20.0 * grad;
            let mut b = 132.0 * (1.0 - grad) + 87.0 * grad;

            // Subtle upper-left specular highlight
            let spec_d = ((px - 25.0).powi(2) + (py - 23.0).powi(2)).sqrt();
            let spec = ((18.0 - spec_d) / 18.0).clamp(0.0, 1.0) * 0.16;
            r = r + (255.0 - r) * spec;
            g = g + (255.0 - g) * spec;
            b = b + (255.0 - b) * spec;

            // Crisp outer ring highlight
            let ring_d = (dist_center - (outer_r - 1.6)).abs();
            let ring_cov = (1.1 - ring_d).clamp(0.0, 1.0) * 0.38;

            // SDF of download arrow + base tray
            let d_shaft = point_segment_dist(px, py, 32.0, 17.5, 32.0, 37.5);
            let d_left = point_segment_dist(px, py, 23.0, 29.0, 32.0, 38.5);
            let d_right = point_segment_dist(px, py, 41.0, 29.0, 32.0, 38.5);
            let d_tray = point_segment_dist(px, py, 20.5, 44.5, 43.5, 44.5);
            let min_d = d_shaft.min(d_left).min(d_right).min(d_tray);
            let glyph_cov = (2.55 - min_d).clamp(0.0, 1.0);

            let white_mix = (ring_cov + glyph_cov).clamp(0.0, 1.0);
            let fr = (r * (1.0 - white_mix) + 255.0 * white_mix).round().clamp(0.0, 255.0) as u8;
            let fg = (g * (1.0 - white_mix) + 255.0 * white_mix).round().clamp(0.0, 255.0) as u8;
            let fb = (b * (1.0 - white_mix) + 255.0 * white_mix).round().clamp(0.0, 255.0) as u8;
            let fa = (disc_cov * 255.0).round().clamp(0.0, 255.0) as u8;

            let idx = ((y * W + x) * 4) as usize;
            rgba[idx] = fr;
            rgba[idx + 1] = fg;
            rgba[idx + 2] = fb;
            rgba[idx + 3] = fa;
        }
    }

    egui::IconData {
        rgba,
        width: W,
        height: H,
    }
}

pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, size: f32, color: Color32) {
    let c = rect.center();
    let half = size * 0.5;
    let sw = (size * 0.095).clamp(1.4, 2.6);
    let st = Stroke::new(sw, color);

    match icon {
        Icon::Menu => {
            let w = half * 0.78;
            for dy in [-0.48, 0.0, 0.48] {
                let y = c.y + half * dy;
                painter.line_segment([Pos2::new(c.x - w, y), Pos2::new(c.x + w, y)], st);
            }
        }
        Icon::ArrowLeft => {
            let w = half * 0.68;
            painter.line_segment([Pos2::new(c.x + w, c.y), Pos2::new(c.x - w, c.y)], st);
            painter.line_segment(
                [Pos2::new(c.x - w * 0.15, c.y - w * 0.72), Pos2::new(c.x - w, c.y)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x - w * 0.15, c.y + w * 0.72), Pos2::new(c.x - w, c.y)],
                st,
            );
        }
        Icon::ArrowRight => {
            let w = half * 0.68;
            painter.line_segment([Pos2::new(c.x - w, c.y), Pos2::new(c.x + w, c.y)], st);
            painter.line_segment(
                [Pos2::new(c.x + w * 0.15, c.y - w * 0.72), Pos2::new(c.x + w, c.y)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x + w * 0.15, c.y + w * 0.72), Pos2::new(c.x + w, c.y)],
                st,
            );
        }
        Icon::DotsVertical => {
            let r = (size * 0.085).max(1.5);
            for dy in [-0.52, 0.0, 0.52] {
                painter.circle_filled(Pos2::new(c.x, c.y + half * dy), r, color);
            }
        }
        Icon::Close => {
            let d = half * 0.58;
            painter.line_segment([Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)], st);
            painter.line_segment([Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)], st);
        }
        Icon::CloudDownload => {
            // Crisp open-bottom cloud contour (mdiCloudDownloadOutline style) + downward arrow
            let mut cloud_pts = Vec::with_capacity(28);
            cloud_pts.push(Pos2::new(c.x - half * 0.30, c.y + half * 0.24));
            cloud_pts.push(Pos2::new(c.x - half * 0.52, c.y + half * 0.24));
            // Left puff arc (from 90 deg -> 255 deg around (-0.50, -0.01), r=0.25)
            for i in 0..=7 {
                let a = std::f32::consts::FRAC_PI_2
                    + (i as f32 / 7.0) * (std::f32::consts::PI * 0.92);
                cloud_pts.push(Pos2::new(
                    c.x - half * 0.50 + (half * 0.25) * a.cos(),
                    c.y - half * 0.01 + (half * 0.25) * a.sin(),
                ));
            }
            // Top dome arc (from 200 deg -> 345 deg around (-0.04, -0.22), r=0.42)
            for i in 0..=10 {
                let a = (200.0_f32.to_radians())
                    + (i as f32 / 10.0) * (145.0_f32.to_radians());
                cloud_pts.push(Pos2::new(
                    c.x - half * 0.04 + (half * 0.42) * a.cos(),
                    c.y - half * 0.22 + (half * 0.42) * a.sin(),
                ));
            }
            // Right puff arc (from -75 deg -> 90 deg around (+0.44, -0.03), r=0.27)
            for i in 0..=7 {
                let a = (-75.0_f32.to_radians())
                    + (i as f32 / 7.0) * (165.0_f32.to_radians());
                cloud_pts.push(Pos2::new(
                    c.x + half * 0.44 + (half * 0.27) * a.cos(),
                    c.y - half * 0.03 + (half * 0.27) * a.sin(),
                ));
            }
            cloud_pts.push(Pos2::new(c.x + half * 0.30, c.y + half * 0.24));
            painter.add(egui::Shape::line(cloud_pts, st));

            // Downward arrow centered through the open bottom gap
            let ay0 = c.y - half * 0.12;
            let ay1 = c.y + half * 0.68;
            painter.line_segment([Pos2::new(c.x, ay0), Pos2::new(c.x, ay1)], st);
            painter.line_segment(
                [
                    Pos2::new(c.x - half * 0.28, ay1 - half * 0.26),
                    Pos2::new(c.x, ay1),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + half * 0.28, ay1 - half * 0.26),
                    Pos2::new(c.x, ay1),
                ],
                st,
            );
        }
        Icon::Download => {
            let w = half * 0.65;
            painter.line_segment(
                [Pos2::new(c.x, c.y - half * 0.68), Pos2::new(c.x, c.y + half * 0.28)],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - half * 0.42, c.y - half * 0.10),
                    Pos2::new(c.x, c.y + half * 0.32),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + half * 0.42, c.y - half * 0.10),
                    Pos2::new(c.x, c.y + half * 0.32),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - w, c.y + half * 0.65),
                    Pos2::new(c.x + w, c.y + half * 0.65),
                ],
                st,
            );
        }
        Icon::Library => {
            let box_rect = Rect::from_center_size(
                Pos2::new(c.x + half * 0.08, c.y - half * 0.06),
                Vec2::splat(half * 1.25),
            );
            painter.rect_stroke(box_rect, CornerRadius::same(2), st, StrokeKind::Inside);
            // Play triangle inside
            let tc = box_rect.center();
            let ts = half * 0.28;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(tc.x - ts * 0.6, tc.y - ts),
                    Pos2::new(tc.x + ts * 1.0, tc.y),
                    Pos2::new(tc.x - ts * 0.6, tc.y + ts),
                ],
                color,
                Stroke::NONE,
            ));
            // Stacked shelf line bottom-left
            painter.line_segment(
                [
                    Pos2::new(c.x - half * 0.72, c.y - half * 0.42),
                    Pos2::new(c.x - half * 0.72, c.y + half * 0.72),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - half * 0.72, c.y + half * 0.72),
                    Pos2::new(c.x + half * 0.45, c.y + half * 0.72),
                ],
                st,
            );
        }
        Icon::Video => {
            let body = Rect::from_min_max(
                Pos2::new(c.x - half * 0.78, c.y - half * 0.48),
                Pos2::new(c.x + half * 0.28, c.y + half * 0.48),
            );
            painter.rect_stroke(body, CornerRadius::same(3), st, StrokeKind::Inside);
            let lens = vec![
                Pos2::new(c.x + half * 0.28, c.y - half * 0.18),
                Pos2::new(c.x + half * 0.78, c.y - half * 0.44),
                Pos2::new(c.x + half * 0.78, c.y + half * 0.44),
                Pos2::new(c.x + half * 0.28, c.y + half * 0.18),
            ];
            painter.add(egui::Shape::closed_line(lens, st));
        }
        Icon::Monitor => {
            let scr = Rect::from_min_max(
                Pos2::new(c.x - half * 0.78, c.y - half * 0.62),
                Pos2::new(c.x + half * 0.78, c.y + half * 0.36),
            );
            painter.rect_stroke(scr, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.line_segment(
                [Pos2::new(c.x, c.y + half * 0.36), Pos2::new(c.x, c.y + half * 0.68)],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - half * 0.38, c.y + half * 0.68),
                    Pos2::new(c.x + half * 0.38, c.y + half * 0.68),
                ],
                st,
            );
            painter.circle_filled(scr.center(), half * 0.16, color);
        }
        Icon::Microphone => {
            let cap = Rect::from_min_max(
                Pos2::new(c.x - half * 0.26, c.y - half * 0.72),
                Pos2::new(c.x + half * 0.26, c.y + half * 0.14),
            );
            painter.rect_stroke(
                cap,
                CornerRadius::same((half * 0.26).max(2.0) as u8),
                st,
                StrokeKind::Inside,
            );
            // Smooth semicircular U-cradle below capsule
            let cradle_cy = c.y - half * 0.02;
            let cradle_r = half * 0.50;
            let mut cradle_pts = Vec::with_capacity(11);
            for i in 0..=10 {
                let a = (i as f32 / 10.0) * std::f32::consts::PI;
                cradle_pts.push(Pos2::new(
                    c.x + cradle_r * a.cos(),
                    cradle_cy + cradle_r * a.sin(),
                ));
            }
            painter.add(egui::Shape::line(cradle_pts, st));
            let stem_top = cradle_cy + cradle_r;
            let stem_bot = c.y + half * 0.76;
            painter.line_segment([Pos2::new(c.x, stem_top), Pos2::new(c.x, stem_bot)], st);
            painter.line_segment(
                [
                    Pos2::new(c.x - half * 0.30, stem_bot),
                    Pos2::new(c.x + half * 0.30, stem_bot),
                ],
                st,
            );
        }
        Icon::Camera => {
            let body = Rect::from_min_max(
                Pos2::new(c.x - half * 0.78, c.y - half * 0.38),
                Pos2::new(c.x + half * 0.78, c.y + half * 0.64),
            );
            painter.rect_stroke(body, CornerRadius::same(3), st, StrokeKind::Inside);
            painter.line_segment(
                [
                    Pos2::new(c.x - half * 0.30, c.y - half * 0.60),
                    Pos2::new(c.x + half * 0.30, c.y - half * 0.60),
                ],
                st,
            );
            painter.circle_stroke(Pos2::new(c.x, c.y + half * 0.13), half * 0.30, st);
        }
        Icon::Link => {
            let r = half * 0.34;
            painter.circle_stroke(Pos2::new(c.x - half * 0.28, c.y + half * 0.22), r, st);
            painter.circle_stroke(Pos2::new(c.x + half * 0.28, c.y - half * 0.22), r, st);
            painter.line_segment(
                [
                    Pos2::new(c.x - half * 0.16, c.y + half * 0.12),
                    Pos2::new(c.x + half * 0.16, c.y - half * 0.12),
                ],
                st,
            );
        }
        Icon::Paste => {
            let board = Rect::from_min_max(
                Pos2::new(c.x - half * 0.56, c.y - half * 0.52),
                Pos2::new(c.x + half * 0.56, c.y + half * 0.72),
            );
            painter.rect_stroke(board, CornerRadius::same(2), st, StrokeKind::Inside);
            let clip = Rect::from_min_max(
                Pos2::new(c.x - half * 0.26, c.y - half * 0.72),
                Pos2::new(c.x + half * 0.26, c.y - half * 0.38),
            );
            painter.rect_filled(clip, CornerRadius::same(1), color);
        }
        Icon::Tune => {
            for (dx, ky) in [(-0.46, -0.25), (0.0, 0.28), (0.46, -0.10)] {
                let x = c.x + half * dx;
                painter.line_segment(
                    [Pos2::new(x, c.y - half * 0.68), Pos2::new(x, c.y + half * 0.68)],
                    st,
                );
                painter.circle_filled(Pos2::new(x, c.y + half * ky), sw * 1.45, color);
            }
        }
        Icon::Clock => {
            painter.circle_stroke(c, half * 0.72, st);
            painter.line_segment([c, Pos2::new(c.x, c.y - half * 0.42)], st);
            painter.line_segment([c, Pos2::new(c.x + half * 0.34, c.y + half * 0.16)], st);
        }
        Icon::ChevronDown => {
            let d = half * 0.44;
            painter.line_segment(
                [Pos2::new(c.x - d, c.y - d * 0.45), Pos2::new(c.x, c.y + d * 0.55)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x + d, c.y - d * 0.45), Pos2::new(c.x, c.y + d * 0.55)],
                st,
            );
        }
        Icon::ChevronRight => {
            let d = half * 0.44;
            painter.line_segment(
                [Pos2::new(c.x - d * 0.45, c.y - d), Pos2::new(c.x + d * 0.55, c.y)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x - d * 0.45, c.y + d), Pos2::new(c.x + d * 0.55, c.y)],
                st,
            );
        }
        Icon::Swap => {
            let w = half * 0.65;
            let y1 = c.y - half * 0.28;
            let y2 = c.y + half * 0.28;
            painter.line_segment([Pos2::new(c.x - w, y1), Pos2::new(c.x + w, y1)], st);
            painter.line_segment(
                [Pos2::new(c.x + w * 0.45, y1 - half * 0.24), Pos2::new(c.x + w, y1)],
                st,
            );
            painter.line_segment([Pos2::new(c.x + w, y2), Pos2::new(c.x - w, y2)], st);
            painter.line_segment(
                [Pos2::new(c.x - w * 0.45, y2 + half * 0.24), Pos2::new(c.x - w, y2)],
                st,
            );
        }
        Icon::FolderOutline | Icon::FolderOpen => {
            let body = Rect::from_min_max(
                Pos2::new(c.x - half * 0.76, c.y - half * 0.36),
                Pos2::new(c.x + half * 0.76, c.y + half * 0.62),
            );
            let tab = Rect::from_min_max(
                Pos2::new(c.x - half * 0.76, c.y - half * 0.60),
                Pos2::new(c.x - half * 0.08, c.y - half * 0.34),
            );
            if icon == Icon::FolderOpen {
                painter.rect_filled(tab, CornerRadius::same(2), color);
                painter.rect_filled(body, CornerRadius::same(2), color);
            } else {
                painter.rect_stroke(tab, CornerRadius::same(1), st, StrokeKind::Inside);
                painter.rect_stroke(body, CornerRadius::same(2), st, StrokeKind::Inside);
            }
        }
        Icon::Play => {
            let s = half * 0.58;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - s * 0.65, c.y - s),
                    Pos2::new(c.x + s * 0.95, c.y),
                    Pos2::new(c.x - s * 0.65, c.y + s),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Pause => {
            let h = half * 0.60;
            let dx = half * 0.30;
            painter.line_segment([Pos2::new(c.x - dx, c.y - h), Pos2::new(c.x - dx, c.y + h)], st);
            painter.line_segment([Pos2::new(c.x + dx, c.y - h), Pos2::new(c.x + dx, c.y + h)], st);
        }
        Icon::Stop => {
            let r = Rect::from_center_size(c, Vec2::splat(half * 1.05));
            painter.rect_filled(r, CornerRadius::same(2), color);
        }
        Icon::Trash => {
            let body = Rect::from_min_max(
                Pos2::new(c.x - half * 0.48, c.y - half * 0.32),
                Pos2::new(c.x + half * 0.48, c.y + half * 0.68),
            );
            painter.rect_stroke(body, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.line_segment(
                [
                    Pos2::new(c.x - half * 0.64, c.y - half * 0.42),
                    Pos2::new(c.x + half * 0.64, c.y - half * 0.42),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - half * 0.22, c.y - half * 0.60),
                    Pos2::new(c.x + half * 0.22, c.y - half * 0.60),
                ],
                st,
            );
        }
        Icon::Search => {
            let cc = Pos2::new(c.x - half * 0.14, c.y - half * 0.14);
            painter.circle_stroke(cc, half * 0.48, st);
            painter.line_segment(
                [
                    Pos2::new(cc.x + half * 0.34, cc.y + half * 0.34),
                    Pos2::new(c.x + half * 0.68, c.y + half * 0.68),
                ],
                st,
            );
        }
        Icon::Refresh => {
            painter.circle_stroke(c, half * 0.60, st);
            painter.line_segment(
                [
                    Pos2::new(c.x + half * 0.30, c.y - half * 0.65),
                    Pos2::new(c.x + half * 0.66, c.y - half * 0.32),
                ],
                st,
            );
        }
        Icon::Magnet => {
            let w = half * 0.52;
            painter.line_segment(
                [Pos2::new(c.x - w, c.y - half * 0.65), Pos2::new(c.x - w, c.y + half * 0.28)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x + w, c.y - half * 0.65), Pos2::new(c.x + w, c.y + half * 0.28)],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - w, c.y + half * 0.48),
                    Pos2::new(c.x + w, c.y + half * 0.48),
                ],
                st,
            );
        }
        Icon::Music => {
            painter.circle_filled(
                Pos2::new(c.x - half * 0.22, c.y + half * 0.45),
                half * 0.26,
                color,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + half * 0.02, c.y + half * 0.42),
                    Pos2::new(c.x + half * 0.02, c.y - half * 0.62),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + half * 0.02, c.y - half * 0.62),
                    Pos2::new(c.x + half * 0.52, c.y - half * 0.38),
                ],
                st,
            );
        }
        Icon::Short => {
            let r = Rect::from_center_size(c, Vec2::new(half * 0.92, half * 1.42));
            painter.rect_stroke(r, CornerRadius::same(2), st, StrokeKind::Inside);
        }
        Icon::Join => {
            painter.circle_stroke(Pos2::new(c.x - half * 0.24, c.y), half * 0.42, st);
            painter.circle_stroke(Pos2::new(c.x + half * 0.24, c.y), half * 0.42, st);
        }
        Icon::Split => {
            painter.line_segment(
                [Pos2::new(c.x - half * 0.65, c.y), Pos2::new(c.x, c.y)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y), Pos2::new(c.x + half * 0.62, c.y - half * 0.48)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y), Pos2::new(c.x + half * 0.62, c.y + half * 0.48)],
                st,
            );
        }
        Icon::Resize => {
            let d = half * 0.60;
            painter.line_segment([Pos2::new(c.x - d, c.y + d), Pos2::new(c.x + d, c.y - d)], st);
            painter.line_segment([Pos2::new(c.x + d * 0.2, c.y - d), Pos2::new(c.x + d, c.y - d)], st);
            painter.line_segment([Pos2::new(c.x + d, c.y - d * 0.2), Pos2::new(c.x + d, c.y - d)], st);
        }
        Icon::Palette => {
            painter.circle_stroke(c, half * 0.68, st);
            for (dx, dy) in [(-0.28, -0.22), (0.18, -0.28), (0.28, 0.16), (-0.22, 0.26)] {
                painter.circle_filled(
                    Pos2::new(c.x + half * dx, c.y + half * dy),
                    sw * 0.85,
                    color,
                );
            }
        }
        Icon::Subtitles => {
            let r = Rect::from_center_size(c, Vec2::new(half * 1.48, half * 1.10));
            painter.rect_stroke(r, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.line_segment(
                [
                    Pos2::new(c.x - half * 0.46, c.y + half * 0.18),
                    Pos2::new(c.x + half * 0.46, c.y + half * 0.18),
                ],
                st,
            );
        }
        Icon::Voice => {
            painter.circle_stroke(Pos2::new(c.x - half * 0.22, c.y - half * 0.18), half * 0.28, st);
            painter.line_segment(
                [
                    Pos2::new(c.x - half * 0.60, c.y + half * 0.56),
                    Pos2::new(c.x + half * 0.18, c.y + half * 0.56),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + half * 0.42, c.y - half * 0.34),
                    Pos2::new(c.x + half * 0.42, c.y + half * 0.34),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + half * 0.66, c.y - half * 0.52),
                    Pos2::new(c.x + half * 0.66, c.y + half * 0.52),
                ],
                st,
            );
        }
        Icon::Meme => {
            let r = Rect::from_center_size(c, Vec2::splat(half * 1.36));
            painter.rect_stroke(r, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.line_segment(
                [
                    Pos2::new(c.x - half * 0.42, c.y - half * 0.36),
                    Pos2::new(c.x + half * 0.42, c.y - half * 0.36),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - half * 0.42, c.y + half * 0.36),
                    Pos2::new(c.x + half * 0.42, c.y + half * 0.36),
                ],
                st,
            );
        }
        Icon::Settings => {
            painter.circle_stroke(c, half * 0.36, st);
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::TAU / 8.0;
                let p0 = Pos2::new(c.x + ang.cos() * half * 0.44, c.y + ang.sin() * half * 0.44);
                let p1 = Pos2::new(c.x + ang.cos() * half * 0.70, c.y + ang.sin() * half * 0.70);
                painter.line_segment([p0, p1], st);
            }
        }
        Icon::QrCode => {
            for (dx, dy) in [(-0.36, -0.36), (0.36, -0.36), (-0.36, 0.36)] {
                let r = Rect::from_center_size(
                    Pos2::new(c.x + half * dx, c.y + half * dy),
                    Vec2::splat(half * 0.48),
                );
                painter.rect_stroke(r, CornerRadius::same(1), st, StrokeKind::Inside);
            }
            painter.circle_filled(Pos2::new(c.x + half * 0.36, c.y + half * 0.36), sw * 1.2, color);
        }
        Icon::Cast => {
            let r = Rect::from_center_size(c, Vec2::new(half * 1.48, half * 1.12));
            painter.rect_stroke(r, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.circle_filled(
                Pos2::new(r.left() + half * 0.26, r.bottom() - half * 0.26),
                sw * 1.1,
                color,
            );
        }
        Icon::Check => {
            painter.line_segment(
                [
                    Pos2::new(c.x - half * 0.55, c.y + half * 0.05),
                    Pos2::new(c.x - half * 0.12, c.y + half * 0.48),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - half * 0.12, c.y + half * 0.48),
                    Pos2::new(c.x + half * 0.60, c.y - half * 0.42),
                ],
                st,
            );
        }
        Icon::Sun => {
            painter.circle_stroke(c, half * 0.34, st);
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::TAU / 8.0;
                let p0 = Pos2::new(c.x + ang.cos() * half * 0.50, c.y + ang.sin() * half * 0.50);
                let p1 = Pos2::new(c.x + ang.cos() * half * 0.72, c.y + ang.sin() * half * 0.72);
                painter.line_segment([p0, p1], st);
            }
        }
        Icon::Moon => {
            painter.circle_stroke(c, half * 0.56, st);
            painter.circle_filled(
                Pos2::new(c.x + half * 0.24, c.y - half * 0.20),
                half * 0.38,
                Color32::from_rgba_unmultiplied(0, 0, 0, 110),
            );
        }
        Icon::Info => {
            painter.circle_stroke(c, half * 0.70, st);
            painter.line_segment(
                [Pos2::new(c.x, c.y - half * 0.08), Pos2::new(c.x, c.y + half * 0.42)],
                st,
            );
            painter.circle_filled(Pos2::new(c.x, c.y - half * 0.34), sw * 0.85, color);
        }
    }
}
