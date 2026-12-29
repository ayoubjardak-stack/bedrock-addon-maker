//! The Files view: every file in both packs, with a code editor for JSON,
//! functions, scripts and lang files, and the painter for png textures.

use crate::painter::PixelPainter;
use crate::project::{list_files, parse_json_lenient, part_bp_file, Addon, Part};
use crate::widgets::*;
use egui::{vec2, Color32, FontId, Id, Layout, Margin, RichText, ScrollArea, Sense, TextEdit, Ui};
use std::path::{Path, PathBuf};

pub enum FilesAction {
    None,
    /// Files changed on disk; reload the workspace.
    Changed(String),
    Error(String),
}

pub struct FilesView {
    pub slug: String,
    filter: String,
    /// "BP" or "RP", and the path inside that pack.
    selected: Option<(String, PathBuf)>,
    text: String,
    original: String,
    painter: Option<PixelPainter>,
    new_file: Option<String>,
    confirm_delete: bool,
    error: Option<String>,
}

fn template(path: &str) -> String {
    let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "mcfunction" => "# A function. Run it in game with /function <name>\nsay Hello!\n".into(),
        "js" => "import { world, system } from \"@minecraft/server\";\n\n".into(),
        "json" => "{\n  \n}\n".into(),
        _ => String::new(),
    }
}

/// Files the app makes again from the forms, so hand edits would be replaced.
fn managed(addon: &Addon, pack: &str, rel: &Path) -> Option<&'static str> {
    let r = rel.to_string_lossy().replace('\\', "/");
    let ns = &addon.meta.namespace;
    if r == "manifest.json" || r == "texts/en_US.lang" || r == "textures/item_texture.json" || r == "textures/terrain_texture.json" || r == "blocks.json" {
        return Some("The app updates its own entries in this file. Your other changes are kept.");
    }
    for part in Part::ALL {
        for id in addon.meta.part_ids(part) {
            let mut files = vec![("BP", part_bp_file(part, &id))];
            match part {
                Part::Block => files.push(("BP", format!("loot_tables/blocks/{id}.json"))),
                Part::Entity => {
                    files.push(("RP", format!("entity/{id}.entity.json")));
                    files.push(("RP", format!("models/entity/{ns}_{id}.geo.json")));
                    files.push(("BP", format!("loot_tables/entities/{id}.json")));
                    files.push(("BP", format!("spawn_rules/{id}.json")));
                }
                _ => {}
            }
            if files.iter().any(|(p, f)| *p == pack && *f == r) {
                return Some(
                    "Made from a form. Changes here are replaced when you save that form. Use its Extra components box, or press Edit as files there.",
                );
            }
        }
    }
    None
}

impl FilesView {
    pub fn new(slug: &str) -> Self {
        Self {
            slug: slug.to_string(),
            filter: String::new(),
            selected: None,
            text: String::new(),
            original: String::new(),
            painter: None,
            new_file: None,
            confirm_delete: false,
            error: None,
        }
    }

    pub fn dirty(&self) -> bool {
        self.text != self.original || self.painter.as_ref().is_some_and(|p| p.dirty)
    }

    fn path_of(&self, addon: &Addon) -> Option<PathBuf> {
        let (pack, rel) = self.selected.as_ref()?;
        Some(addon.dir.join(pack).join(rel))
    }

    pub fn open(&mut self, addon: &Addon, pack: &str, rel: PathBuf) {
        let full = addon.dir.join(pack).join(&rel);
        self.selected = Some((pack.to_string(), rel.clone()));
        self.painter = None;
        self.text.clear();
        self.original.clear();
        self.error = None;
        self.confirm_delete = false;
        let ext = rel.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
        if ext == "png" {
            match std::fs::read(&full).ok().and_then(|b| PixelPainter::from_png(&b)) {
                Some(p) => self.painter = Some(p),
                None => self.error = Some("This picture is too big for the painter or can't be read.".into()),
            }
        } else if let Ok(t) = std::fs::read_to_string(&full) {
            self.text = t.clone();
            self.original = t;
        } else {
            self.error = Some("This file isn't text, so it can't be edited here.".into());
        }
    }

    fn save(&mut self, addon: &Addon) -> FilesAction {
        let Some(path) = self.path_of(addon) else { return FilesAction::None };
        if let Some(p) = &mut self.painter {
            if let Err(e) = crate::safety::write_atomic(&path, p.px.png()) {
                return FilesAction::Error(format!("Couldn't save: {e}"));
            }
            p.mark_saved();
        } else {
            if let Err(e) = crate::safety::write_atomic(&path, &self.text) {
                return FilesAction::Error(format!("Couldn't save: {e}"));
            }
            self.original = self.text.clone();
        }
        FilesAction::Changed("Saved".into())
    }

    pub fn ui(&mut self, ui: &mut Ui, addon: &Addon) -> FilesAction {
        let mut action = FilesAction::None;
        let height = ui.available_height();
        ui.horizontal_top(|ui| {
            // ---------------- file list
            ui.allocate_ui_with_layout(vec2(300.0, height), Layout::top_down(egui::Align::Min), |ui| {
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut self.filter).hint_text("Find a file").desired_width(170.0));
                    if button(ui, Look::Outline, Some(Icon::Plus), "New", 0.0, 30.0).clicked() {
                        self.new_file = Some("BP/functions/my_function.mcfunction".into());
                    }
                    if icon_button(ui, Icon::Open, 30.0, true, false, "Open the add-on's folder").clicked() {
                        open_folder(&addon.dir);
                    }
                });
                ui.add_space(6.0);
                let q = self.filter.trim().to_lowercase();
                ScrollArea::vertical().id_salt("filelist").auto_shrink([false, false]).max_height(height - 40.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (pack, title) in [("BP", "Behavior pack"), ("RP", "Resource pack")] {
                        ui.label(RichText::new(title.to_uppercase()).size(11.5).color(accent()).strong());
                        let mut last_dir = String::new();
                        for rel in list_files(&addon.dir.join(pack)) {
                            let r = rel.to_string_lossy().replace('\\', "/");
                            if !q.is_empty() && !r.to_lowercase().contains(&q) {
                                continue;
                            }
                            let (dir, name) = match r.rsplit_once('/') {
                                Some((d, n)) => (d.to_string(), n.to_string()),
                                None => (String::new(), r.clone()),
                            };
                            if dir != last_dir && !dir.is_empty() {
                                ui.label(RichText::new(format!("{dir}/")).font(FontId::monospace(12.0)).color(MUTED));
                            }
                            last_dir = dir.clone();
                            let sel = self.selected.as_ref().is_some_and(|(p, s)| p == pack && *s == rel);
                            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
                            if sel {
                                ui.painter().rect_filled(rect, 6.0, accent_a(40));
                            } else if resp.hovered() {
                                ui.painter().rect_filled(rect, 6.0, Color32::from_white_alpha(10));
                            }
                            let indent = if dir.is_empty() { 6.0 } else { 18.0 };
                            fit_text(
                                ui.painter(),
                                rect.left_center() + vec2(indent, 0.0),
                                egui::Align2::LEFT_CENTER,
                                &name,
                                FontId::proportional(13.5),
                                if sel { TEXT } else { Color32::from_gray(200) },
                                rect.width() - indent - 6.0,
                            );
                            if resp.on_hover_text(&r).clicked() && !sel {
                                if self.dirty() {
                                    self.error = Some("Save or undo your changes before opening another file.".into());
                                } else {
                                    self.open(addon, pack, rel.clone());
                                }
                            }
                        }
                        ui.add_space(8.0);
                    }
                });
            });
            ui.add_space(14.0);
            // ---------------- editor
            ui.allocate_ui_with_layout(vec2(ui.available_width(), height), Layout::top_down(egui::Align::Min), |ui| {
                let Some((pack, rel)) = self.selected.clone() else {
                    ui.add_space(60.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Pick a file on the left...").font(FontId::monospace(16.0)).color(Color32::from_gray(200)));
                        ui.label(RichText::new("Edit functions, scripts, animations or any JSON. Press New to add a file.").color(MUTED));
                    });
                    return;
                };
                let path = addon.dir.join(&pack).join(&rel);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{pack}/{}", rel.to_string_lossy().replace('\\', "/"))).font(FontId::monospace(14.0)).color(TEXT));
                    if self.dirty() {
                        ui.label(RichText::new("not saved").color(accent()));
                    }
                });
                if let Some(note) = managed(addon, &pack, &rel) {
                    ui.label(RichText::new(note).size(12.5).color(Color32::from_rgb(240, 190, 110)));
                }
                ui.horizontal(|ui| {
                    if button(ui, Look::Filled, Some(Icon::Save), "Save", 96.0, 34.0).clicked() {
                        action = self.save(addon);
                    }
                    if self.dirty() && button(ui, Look::Ghost, None, "Undo changes", 0.0, 34.0).clicked() {
                        self.open(addon, &pack, rel.clone());
                    }
                    let lang = Lang::from_path(&rel);
                    if lang == Lang::Json && self.painter.is_none() && button(ui, Look::Ghost, None, "Tidy JSON", 0.0, 34.0).clicked() {
                        match parse_json_lenient(&self.text) {
                            Ok(v) => self.text = serde_json::to_string_pretty(&v).unwrap_or_default() + "\n",
                            Err(e) => self.error = Some(format!("Can't tidy it: {e}")),
                        }
                    }
                    if icon_button(ui, Icon::Open, 34.0, true, false, "Show in folder").clicked() {
                        open_folder(path.parent().unwrap_or(&addon.dir));
                    }
                    if icon_button(ui, Icon::Trash, 34.0, true, false, "Delete this file").clicked() {
                        self.confirm_delete = true;
                    }
                });
                if let Some(e) = &self.error {
                    ui.label(RichText::new(e).color(DANGER));
                }
                ui.add_space(6.0);
                if let Some(p) = &mut self.painter {
                    p.ui(ui, &[]);
                } else if self.original.is_empty() && self.text.is_empty() && self.error.is_some() {
                    // binary file, nothing to show
                } else {
                    let lang = Lang::from_path(&rel);
                    if lang == Lang::Json {
                        if let Err(e) = parse_json_lenient(&self.text) {
                            ui.label(RichText::new(format!("Not valid JSON: {e}")).size(12.5).color(DANGER));
                        }
                    }
                    ScrollArea::both().id_salt("code").auto_shrink([false, false]).show(ui, |ui| {
                        code_editor(ui, &mut self.text, lang, true, 30);
                    });
                }
            });
        });
        if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S)) && self.selected.is_some() {
            action = self.save(addon);
        }

        // ---------------- dialogs
        if let Some(mut path) = self.new_file.take() {
            let mut keep = true;
            let r = egui::Modal::new(Id::unique("new_file"))
                .frame(egui::Frame::NONE.fill(SURFACE).corner_radius(16).inner_margin(Margin::same(22)).stroke(egui::Stroke::new(1.0, BORDER)))
                .show(ui.ctx(), |ui| {
                    ui.set_width(460.0);
                    heading(ui, "New file", 18.0);
                    ui.label(RichText::new("Start with BP/ for the behavior pack or RP/ for the resource pack.").color(MUTED));
                    ui.add(TextEdit::singleline(&mut path).desired_width(f32::INFINITY).font(FontId::monospace(14.0)));
                    ui.horizontal_wrapped(|ui| {
                        for (label, p) in [
                            ("Function", "BP/functions/my_function.mcfunction"),
                            ("Script", "BP/scripts/my_script.js"),
                            ("Animation controller", "RP/animation_controllers/my.animation_controllers.json"),
                            ("Feature", "BP/features/my_feature.json"),
                            ("Loot table", "BP/loot_tables/my_loot.json"),
                        ] {
                            if ui.small_button(label).clicked() {
                                path = p.to_string();
                            }
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if button(ui, Look::Filled, None, "Create", 100.0, 36.0).clicked() {
                            return Some(true);
                        }
                        if button(ui, Look::Ghost, None, "Cancel", 90.0, 36.0).clicked() {
                            return Some(false);
                        }
                        None
                    })
                    .inner
                });
            match r.inner {
                Some(true) => {
                    let clean = path.trim().replace('\\', "/");
                    let ok = (clean.starts_with("BP/") || clean.starts_with("RP/")) && !clean.contains("..") && !clean.ends_with('/') && clean.len() > 3;
                    if !ok {
                        self.error = Some("The path must start with BP/ or RP/ and name a file.".into());
                    } else {
                        let full = addon.dir.join(&clean);
                        if full.exists() {
                            self.error = Some("That file already exists.".into());
                        } else {
                            let _ = std::fs::create_dir_all(full.parent().unwrap());
                            match crate::safety::write_atomic(&full, template(&clean)) {
                                Ok(()) => {
                                    let (pack, rel) = clean.split_at(2);
                                    self.open(addon, pack, PathBuf::from(rel.trim_start_matches('/')));
                                    action = FilesAction::Changed("File created".into());
                                }
                                Err(e) => self.error = Some(format!("Couldn't create it: {e}")),
                            }
                        }
                    }
                    keep = false;
                }
                Some(false) => keep = false,
                None => {}
            }
            if r.should_close() {
                keep = false;
            }
            if keep {
                self.new_file = Some(path);
            }
        }
        if self.confirm_delete {
            let name = self.selected.as_ref().map(|(p, r)| format!("{p}/{}", r.display())).unwrap_or_default();
            let r = egui::Modal::new(Id::unique("del_file"))
                .frame(egui::Frame::NONE.fill(SURFACE).corner_radius(16).inner_margin(Margin::same(22)).stroke(egui::Stroke::new(1.0, BORDER)))
                .show(ui.ctx(), |ui| {
                    ui.set_width(420.0);
                    heading(ui, "Delete this file?", 18.0);
                    ui.label(RichText::new(&name).font(FontId::monospace(13.0)).color(TEXT));
                    ui.label("You can't undo this.");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if button(ui, Look::Danger, Some(Icon::Trash), "Delete", 100.0, 36.0).clicked() {
                            return Some(true);
                        }
                        if button(ui, Look::Ghost, None, "Cancel", 90.0, 36.0).clicked() {
                            return Some(false);
                        }
                        None
                    })
                    .inner
                });
            match r.inner {
                Some(true) => {
                    if let Some(path) = self.path_of(addon) {
                        if path.starts_with(&addon.dir) {
                            match std::fs::remove_file(&path) {
                                Ok(()) => {
                                    self.selected = None;
                                    self.text.clear();
                                    self.original.clear();
                                    self.painter = None;
                                    action = FilesAction::Changed("File deleted".into());
                                }
                                Err(e) => self.error = Some(format!("Couldn't delete it: {e}")),
                            }
                        }
                    }
                    self.confirm_delete = false;
                }
                Some(false) => self.confirm_delete = false,
                None if r.should_close() => self.confirm_delete = false,
                None => {}
            }
        }
        action
    }
}

pub fn open_folder(p: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(p).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(p).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(p).spawn();
    }
}
