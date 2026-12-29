#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod ai;
mod app;
mod art;
mod blockbench;
mod check;
mod content;
mod editor;
mod files;
mod gameart;
mod geo;
mod import;
mod install;
mod mcp;
mod model_designs;
mod model_templates;
mod painter;
mod picker;
mod project;
mod safety;
mod sets;
mod templates;
mod update;
mod widgets;

fn main() -> eframe::Result {
    // `fire-maker --mcp` runs the MCP server for AI apps instead of the window.
    if std::env::args().any(|a| a == "--mcp") {
        let (root, minecraft, author) = app::mcp_settings();
        match project::Workspace::open(root) {
            Ok(ws) => mcp::serve(ws, minecraft, author),
            Err(e) => eprintln!("Couldn't open the workspace: {e}"),
        }
        return Ok(());
    }
    // If the app ever crashes, write down where, so the next start can say what happened.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let what =
            info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let text = format!("Fire Maker {} crashed (unix time {when}).\n{what}\nat {place}\n", env!("CARGO_PKG_VERSION"));
        let file = app::crash_file();
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(file, text);
        default_hook(info);
    }));
    let _webview_runtime = egui_webview::Runtime::new();
    update::clean_up();
    // Ayub's flame picture, scaled up with sharp pixels.
    let icon = art::Pixels::from_png(include_bytes!("../assets/icon.png")).map(|p| p.scaled(4)).unwrap_or_else(|| art::iso_block(64));
    // Windows changes the options below for the embedded browser.
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Fire Maker")
            // Opens filling the screen, so nothing is cut off on smaller screens.
            .with_inner_size([1200.0, 720.0])
            .with_min_inner_size([820.0, 560.0])
            .with_maximized(true)
            .with_drag_and_drop(true)
            .with_icon(egui::IconData { rgba: icon.flat(), width: icon.w as u32, height: icon.h as u32 }),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    #[cfg(target_os = "windows")]
    {
        options.viewport = options.viewport.with_transparent(true);
        egui_webview::platform::win32::apply_wgpu_configuration(&mut options.wgpu_options);
    }
    eframe::run_native("Fire Maker", options, Box::new(|cc| Ok(Box::new(app::AddonMakerApp::new(cc)))))
}
