mod app;
mod backend;
mod icons;
mod models;
mod theme;
mod views;

use std::path::PathBuf;

fn parse_screenshot_arg() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            if let Some(val) = args.next() {
                return Some(PathBuf::from(val));
            }
        } else if let Some(rest) = arg.strip_prefix("--screenshot=") {
            if !rest.is_empty() {
                return Some(PathBuf::from(rest));
            }
        }
    }
    None
}

fn main() -> eframe::Result<()> {
    let screenshot_path = parse_screenshot_arg();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Media Catcher Studio")
        .with_inner_size([1160.0, 700.0])
        .with_min_inner_size([800.0, 500.0]);

    if screenshot_path.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[allow(unused_mut)]
    let mut native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    #[cfg(target_os = "macos")]
    if screenshot_path.is_some() {
        use eframe::egui::winit::platform::macos::EventLoopBuilderExtMacOS;
        native_options.event_loop_builder = Some(Box::new(|builder| {
            builder.with_activate_ignoring_other_apps(false);
        }));
    }

    eframe::run_native(
        "Media Catcher Studio",
        native_options,
        Box::new(move |cc| Ok(Box::new(app::MediaCatcherApp::new(cc, screenshot_path)))),
    )
}
