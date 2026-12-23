#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod ai;
mod app;
mod art;
mod check;
mod content;
mod editor;
mod files;
mod import;
mod install;
mod mcp;
mod painter;
mod picker;
mod project;
mod templates;
mod widgets;

fn main() -> eframe::Result {
    // `addon-maker --mcp` runs the MCP server for AI apps instead of the window.
    if std::env::args().any(|a| a == "--mcp") {
        let (root, minecraft, author) = app::mcp_settings();
        match project::Workspace::open(root) {
            Ok(ws) => mcp::serve(ws, minecraft, author),
            Err(e) => eprintln!("Couldn't open the workspace: {e}"),
        }
        return Ok(());
    }
    let icon = art::iso_block(64);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Addon Maker for Minecraft Bedrock")
            // Opens filling the screen, so nothing is cut off on smaller screens.
            .with_inner_size([1200.0, 720.0])
            .with_min_inner_size([820.0, 560.0])
            .with_maximized(true)
            .with_drag_and_drop(true)
            .with_icon(egui::IconData { rgba: icon.flat(), width: icon.w as u32, height: icon.h as u32 }),
        ..Default::default()
    };
    eframe::run_native(
        "Addon Maker for Minecraft Bedrock",
        options,
        Box::new(|cc| Ok(Box::new(app::AddonMakerApp::new(cc)))),
    )
}
