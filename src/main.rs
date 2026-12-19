#![windows_subsystem = "windows"]
//! Tänzelplayer - MP3-Player im TUI-Stil für das Sigfrid68686-Archiv auf Google Drive.

mod app;
mod covers;
mod download;
mod drive;
mod fonts;
mod grid;
mod icon;
mod library;
mod player;
mod script;
mod settings;
mod theme;
mod viz;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        // Werkzeuge für Build und Test, ohne Fenster
        Some("--write-icon") => {
            icon::write_ico(args.get(1).map(String::as_str).unwrap_or("assets/icon.ico"));
            return Ok(());
        }
        Some("--probe") => {
            for f in &args[1..] {
                println!("{f}: {:?}", player::probe(std::path::Path::new(f)));
            }
            return Ok(());
        }
        _ => {}
    }
    let settings = settings::Settings::load();
    let (w, h) = settings.window.filter(|(w, h)| *w >= 640.0 && *h >= 400.0).unwrap_or((1240.0, 800.0));
    let n = 64;
    let vp = egui::ViewportBuilder::default()
        .with_title("Tänzelplayer")
        .with_inner_size([w, h])
        .with_min_inner_size([640.0, 420.0])
        .with_icon(std::sync::Arc::new(egui::IconData { rgba: icon::rgba(n), width: n as u32, height: n as u32 }));
    let options = eframe::NativeOptions { viewport: vp, vsync: true, centered: true, ..Default::default() };
    eframe::run_native("Tänzelplayer", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, settings)))))
}
