#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod art;
mod check;
mod content;
mod editor;
mod files;
mod import;
mod install;
mod painter;
mod project;
mod widgets;

fn main() -> eframe::Result {
    let icon = art::iso_block(64);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Addon Maker for Minecraft Bedrock")
            .with_inner_size([1366.0, 820.0])
            .with_min_inner_size([1024.0, 640.0])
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
