//! The window: sidebar tabs, the Creator main menu, details panel and dialogs.

use crate::art;
use crate::content::{BlockDef, EntityDef, RecipeDef, RecipeKind};
use crate::project::{identifier, Addon, ItemDef, NewAddon, Part, Workspace};
use crate::widgets::*;
use egui::{
    pos2, vec2, Align, Align2, Color32, CursorIcon, FontId, Frame, Id, Layout, Margin, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, TextureHandle, TextureOptions, Ui,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Creator,
    Manage,
    Addons,
    Showcase,
}

impl Tab {
    fn title(self) -> &'static str {
        match self {
            Tab::Creator => "Creator",
            Tab::Manage => "Manage",
            Tab::Addons => "Addons",
            Tab::Showcase => "Showcase",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Newest,
    Name,
}

#[derive(Clone)]
struct ItemForm {
    name: String,
    id: String,
    id_edited: bool,
    stack: u32,
    category: String,
}

#[derive(Clone)]
struct BlockForm {
    name: String,
    id: String,
    id_edited: bool,
    destroy_time: f32,
    light: u32,
    category: String,
    sound: String,
}

#[derive(Clone)]
struct EntityForm {
    name: String,
    id: String,
    id_edited: bool,
    health: u32,
    speed: f32,
    hostile: bool,
    damage: u32,
    base: [u8; 3],
    spots: [u8; 3],
}

#[derive(Clone)]
struct RecipeForm {
    kind: RecipeKind,
    grid: Vec<String>,
    result: String,
    count: u32,
}

enum Dialog {
    None,
    NewAddon(NewAddon),
    NewFolder(String),
    AddItem(String, ItemForm),
    Tick(String, String),
    EditInfo(String, String, String),
    ConfirmDelete(String),
    ConfirmDeleteFolder(String),
    PickExport,
    Exported(PathBuf),
    AddBlock(String, BlockForm),
    AddEntity(String, EntityForm),
    AddRecipe(String, RecipeForm),
    PickFor(Option<Part>),
}

enum Action {
    Select(Option<String>),
    OpenFolder(Option<String>),
    Export(String),
    Reveal(PathBuf),
    Launch(PathBuf),
    MoveTo(String, Option<String>),
    Bump(String),
    RemovePart(String, Part, String),
    RemoveTick(String, String),
    Dialog(Dialog),
    DeleteNow(String),
    DeleteFolderNow(String),
    Add(Part),
    Tick,
}

struct Toast {
    text: String,
    error: bool,
    until: f64,
}

struct Tex {
    block: TextureHandle,
    pickaxe: TextureHandle,
    chest: TextureHandle,
    showcase: TextureHandle,
}

pub struct AddonMakerApp {
    ws: Option<Workspace>,
    ws_error: Option<String>,
    tab: Tab,
    sidebar_wide: bool,
    search: String,
    grid: bool,
    sort: Sort,
    folder: Option<String>,
    selected: Option<String>,
    dialog: Dialog,
    toasts: Vec<Toast>,
    tex: Tex,
    item_tex: HashMap<PathBuf, (SystemTime, TextureHandle)>,
    author: String,
}

fn load(ctx: &egui::Context, name: &str, px: &art::Pixels) -> TextureHandle {
    ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied([px.w, px.h], &px.flat()),
        TextureOptions::NEAREST,
    )
}

fn block_atlas() -> art::Pixels {
    let top = art::grass_top();
    let side = art::grass_side();
    let mut out = art::Pixels::new(32, 16);
    for y in 0..16 {
        for x in 0..16 {
            out.set(x, y, top.get(x, y));
            out.set(x + 16, y, side.get(x, y));
        }
    }
    out
}

fn settings_path(root: &Path) -> PathBuf {
    root.join("settings.json")
}

pub fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = SURFACE;
    v.extreme_bg_color = SURFACE2;
    v.faint_bg_color = SURFACE;
    v.selection.bg_fill = orange_a(90);
    v.selection.stroke = Stroke::new(1.0, ORANGE);
    v.hyperlink_color = ORANGE;
    v.text_cursor.stroke = Stroke::new(2.0, ORANGE);
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.widgets.inactive.bg_fill = SURFACE2;
    v.widgets.inactive.weak_bg_fill = SURFACE2;
    v.widgets.hovered.weak_bg_fill = Color32::from_gray(58);
    v.widgets.active.weak_bg_fill = Color32::from_gray(70);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, orange_a(160));
    v.widgets.active.bg_stroke = Stroke::new(1.0, ORANGE);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
        w.corner_radius = egui::CornerRadius::same(8);
    }
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = vec2(10.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.interact_size.y = 30.0;
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(14.5));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(14.5));
    });
}

impl AddonMakerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        style(ctx);
        let tex = Tex {
            block: load(ctx, "block", &block_atlas()),
            pickaxe: load(ctx, "pickaxe", &art::pickaxe_icon()),
            chest: load(ctx, "chest", &art::chest_icon()),
            showcase: load(ctx, "showcase", &art::showcase_icon()),
        };
        let root = std::env::var_os("ADDON_MAKER_HOME").map(PathBuf::from).unwrap_or_else(crate::project::default_root);
        let (ws, ws_error) = match Workspace::open(&root) {
            Ok(w) => (Some(w), None),
            Err(e) => (None, Some(e)),
        };
        let author = std::fs::read_to_string(settings_path(&root))
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v["author"].as_str().map(String::from))
            .unwrap_or_default();
        Self {
            ws,
            ws_error,
            tab: Tab::Creator,
            sidebar_wide: true,
            search: String::new(),
            grid: true,
            sort: Sort::Newest,
            folder: None,
            selected: None,
            dialog: Dialog::None,
            toasts: vec![],
            tex,
            item_tex: HashMap::new(),
            author,
        }
    }

    fn toast(&mut self, ctx: &egui::Context, text: impl Into<String>, error: bool) {
        let now = ctx.input(|i| i.time);
        self.toasts.push(Toast { text: text.into(), error, until: now + if error { 6.0 } else { 3.5 } });
    }

    fn report(&mut self, ctx: &egui::Context, r: Result<(), String>, ok: &str) -> bool {
        match r {
            Ok(()) => {
                if !ok.is_empty() {
                    self.toast(ctx, ok, false);
                }
                true
            }
            Err(e) => {
                self.toast(ctx, e, true);
                false
            }
        }
    }

    fn item_texture(&mut self, ctx: &egui::Context, path: &Path) -> Option<TextureHandle> {
        let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
        if let Some((t, h)) = self.item_tex.get(path) {
            if *t == mtime {
                return Some(h.clone());
            }
        }
        let img = image::open(path).ok()?.to_rgba8();
        let h = ctx.load_texture(
            path.to_string_lossy(),
            egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()),
            TextureOptions::NEAREST,
        );
        self.item_tex.insert(path.to_path_buf(), (mtime, h.clone()));
        Some(h)
    }

    /// The add-on that Item / Tick Json act on.
    fn target(&self) -> Option<String> {
        let ws = self.ws.as_ref()?;
        if let Some(s) = &self.selected {
            if ws.get(s).is_some() {
                return Some(s.clone());
            }
        }
        if ws.addons.len() == 1 {
            return Some(ws.addons[0].slug.clone());
        }
        None
    }

    fn apply(&mut self, ctx: &egui::Context, actions: Vec<Action>) {
        for a in actions {
            let target = self.target();
            let Some(ws) = self.ws.as_mut() else { return };
            match a {
                Action::Select(s) => self.selected = s,
                Action::OpenFolder(f) => {
                    self.folder = f;
                    self.selected = None;
                }
                Action::Export(slug) => match ws.export(&slug) {
                    Ok(p) => self.dialog = Dialog::Exported(p),
                    Err(e) => self.toast(ctx, e, true),
                },
                Action::Reveal(p) => reveal(&p),
                Action::Launch(p) => launch(&p),
                Action::MoveTo(slug, f) => {
                    let r = ws.move_to_folder(&slug, f.clone());
                    let msg = match &f {
                        Some(f) => format!("Moved to {f}"),
                        None => "Moved out of the folder".into(),
                    };
                    self.report(ctx, r, &msg);
                }
                Action::Bump(slug) => {
                    let r = ws.bump_version(&slug);
                    let v = ws.get(&slug).map(|a| a.version_string()).unwrap_or_default();
                    self.report(ctx, r, &format!("Version is now {v}"));
                }
                Action::RemovePart(slug, part, id) => {
                    let r = ws.remove_part(&slug, part, &id);
                    self.report(ctx, r, &format!("{} removed", part.name()));
                }
                Action::RemoveTick(slug, f) => {
                    let r = ws.remove_tick_function(&slug, &f);
                    self.report(ctx, r, "");
                }
                Action::Dialog(d) => self.dialog = d,
                Action::DeleteNow(slug) => {
                    let r = ws.delete_addon(&slug);
                    if self.report(ctx, r, "Add-on deleted") && self.selected.as_deref() == Some(&slug) {
                        self.selected = None;
                    }
                }
                Action::DeleteFolderNow(name) => {
                    let r = ws.delete_folder(&name);
                    self.report(ctx, r, "Folder removed. Its add-ons are back on the main screen.");
                    if self.folder.as_deref() == Some(&name) {
                        self.folder = None;
                    }
                }
                Action::Add(part) => match target {
                    Some(s) => self.dialog = add_dialog(s, part),
                    None if ws.addons.is_empty() => self.toast(ctx, "Create an add-on first, then add things to it.", true),
                    None => self.dialog = Dialog::PickFor(Some(part)),
                },
                Action::Tick => match target {
                    Some(s) => self.dialog = Dialog::Tick(s, String::new()),
                    None if ws.addons.is_empty() => self.toast(ctx, "Create an add-on first.", true),
                    None => self.dialog = Dialog::PickFor(None),
                },
            }
        }
    }

    fn new_addon_dialog(&self) -> Dialog {
        Dialog::NewAddon(NewAddon { author: self.author.clone(), folder: self.folder.clone(), ..Default::default() })
    }

    // ---------------------------------------------------------------- sidebar

    fn sidebar(&mut self, ui: &mut Ui) {
        let wide = self.sidebar_wide;
        let w = if wide { 228.0 } else { 76.0 };
        egui::Panel::left("sidebar")
            .exact_size(w)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(SIDEBAR).inner_margin(Margin::symmetric(12, 16)))
            .show(ui, |ui| {
                let full = ui.max_rect();
                ui.painter().line_segment(
                    [pos2(full.right() + 12.0, full.top() - 16.0), pos2(full.right() + 12.0, full.bottom() + 16.0)],
                    Stroke::new(1.0, Color32::from_gray(40)),
                );
                // logo
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                    paint_block(ui.painter(), self.tex.block.id(), r.center() + vec2(0.0, 2.0), 30.0);
                    if wide {
                        ui.vertical(|ui| {
                            ui.add_space(2.0);
                            ui.label(RichText::new("Addon Maker").font(FontId::monospace(16.0)).color(TEXT).strong());
                            ui.label(RichText::new("for Minecraft Bedrock").size(11.5).color(MUTED));
                        });
                    }
                });
                ui.add_space(22.0);
                let tabs = [
                    (Tab::Creator, self.tex.pickaxe.id()),
                    (Tab::Manage, self.tex.chest.id()),
                    (Tab::Addons, self.tex.block.id()),
                    (Tab::Showcase, self.tex.showcase.id()),
                ];
                for (tab, tex) in tabs {
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
                    let active = self.tab == tab;
                    let p = ui.painter();
                    if active {
                        p.rect_filled(rect, 10.0, orange_a(26));
                        p.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 10.0), vec2(3.0, 26.0)), 2.0, ORANGE);
                    } else if resp.hovered() {
                        p.rect_filled(rect, 10.0, Color32::from_white_alpha(10));
                    }
                    let icon_c = if wide { pos2(rect.left() + 28.0, rect.center().y) } else { rect.center() };
                    if tab == Tab::Addons {
                        paint_block(p, tex, icon_c + vec2(0.0, 1.0), 22.0);
                    } else {
                        let img = Rect::from_center_size(icon_c, vec2(24.0, 24.0 * if tab == Tab::Creator { 13.0 / 16.0 } else { 12.0 / 16.0 }));
                        p.image(tex, img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), if active { Color32::WHITE } else { Color32::from_gray(170) });
                    }
                    if wide {
                        p.text(
                            pos2(rect.left() + 52.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            tab.title(),
                            FontId::proportional(15.0),
                            if active { TEXT } else { MUTED },
                        );
                    }
                    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                    let resp = if wide { resp } else { resp.on_hover_text(tab.title()) };
                    if resp.clicked() {
                        self.tab = tab;
                    }
                    ui.add_space(4.0);
                }

                if wide {
                    if let Some(ws) = &self.ws {
                        let root = ws.root.clone();
                        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                            if button(ui, Look::Ghost, Some(Icon::Open), "Open workspace", ui.available_width(), 34.0).clicked() {
                                reveal(&root);
                            }
                            ui.add(egui::Label::new(RichText::new(root.to_string_lossy()).size(11.0).color(MUTED)).truncate());
                            ui.label(RichText::new("Workspace").size(11.5).color(MUTED).strong());
                        });
                    }
                }
            });
    }

    // ---------------------------------------------------------------- details panel

    fn details(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let Some(slug) = self.selected.clone() else { return };
        let Some(addon) = self.ws.as_ref().and_then(|w| w.get(&slug)).cloned() else {
            self.selected = None;
            return;
        };
        let folders = self.ws.as_ref().map(|w| w.folders.clone()).unwrap_or_default();
        egui::Panel::right("details")
            .exact_size(318.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(SURFACE).inner_margin(Margin::same(18)).stroke(Stroke::new(1.0, Color32::from_gray(40))))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Add-on").size(12.5).color(MUTED).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Back, 30.0, false, false, "Close").clicked() {
                            actions.push(Action::Select(None));
                        }
                        if icon_button(ui, Icon::Open, 30.0, false, false, "Open the add-on's folder").clicked() {
                            actions.push(Action::Reveal(addon.dir.clone()));
                        }
                    });
                });
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                    paint_block(ui.painter(), self.tex.block.id(), r.center() + vec2(0.0, 2.0), 46.0);
                    ui.vertical(|ui| {
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(RichText::new(&addon.meta.name).size(18.0).color(TEXT).strong()).truncate());
                        ui.label(RichText::new(format!("v{}  ·  {}:", addon.version_string(), addon.meta.namespace)).color(MUTED));
                    });
                });
                if !addon.meta.description.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new(&addon.meta.description).color(Color32::from_gray(200)));
                }
                ui.add_space(10.0);
                let full = ui.available_width();
                if button(ui, Look::Filled, Some(Icon::Export), "Export .mcaddon", full, 40.0).clicked() {
                    actions.push(Action::Export(slug.clone()));
                }
                ui.add_space(4.0);
                let half = (full - 10.0) / 2.0;
                for pair in Part::ALL.chunks(2) {
                    ui.horizontal(|ui| {
                        for part in pair {
                            if button(ui, Look::Outline, Some(Icon::Plus), part.name(), half, 36.0).clicked() {
                                actions.push(Action::Dialog(add_dialog(slug.clone(), *part)));
                            }
                        }
                    });
                }
                ui.horizontal(|ui| {
                    if button(ui, Look::Ghost, Some(Icon::Clock), "Tick Json", half, 36.0).clicked() {
                        actions.push(Action::Dialog(Dialog::Tick(slug.clone(), String::new())));
                    }
                    if button(ui, Look::Ghost, Some(Icon::Pencil), "Edit info", half, 36.0).clicked() {
                        actions.push(Action::Dialog(Dialog::EditInfo(slug.clone(), addon.meta.name.clone(), addon.meta.description.clone())));
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Folder").color(MUTED));
                    let cur = addon.meta.folder.clone();
                    egui::ComboBox::from_id_salt("folder_pick")
                        .selected_text(cur.clone().unwrap_or_else(|| "None".into()))
                        .width(ui.available_width() - 8.0)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(cur.is_none(), "None").clicked() && cur.is_some() {
                                actions.push(Action::MoveTo(slug.clone(), None));
                            }
                            for f in &folders {
                                if ui.selectable_label(cur.as_deref() == Some(f), f).clicked() && cur.as_deref() != Some(f) {
                                    actions.push(Action::MoveTo(slug.clone(), Some(f.clone())));
                                }
                            }
                        });
                });

                ui.add_space(12.0);
                ScrollArea::vertical().auto_shrink([false, true]).max_height(ui.available_height() - 52.0).show(ui, |ui| {
                    let ns = addon.meta.namespace.clone();
                    if addon.meta.part_count() == 0 {
                        ui.label(RichText::new("Nothing added yet. Press Item, Block, Entity or Recipe.").color(MUTED));
                    }
                    for part in Part::ALL {
                        let rows: Vec<(String, String, Option<PathBuf>)> = match part {
                            Part::Item => addon.meta.items.iter().map(|x| (x.id.clone(), x.display_name.clone(), Some(addon.rp_dir().join(format!("textures/items/{ns}_{}.png", x.id))))).collect(),
                            Part::Block => addon.meta.blocks.iter().map(|x| (x.id.clone(), x.display_name.clone(), Some(addon.rp_dir().join(format!("textures/blocks/{ns}_{}.png", x.id))))).collect(),
                            Part::Entity => addon.meta.entities.iter().map(|x| (x.id.clone(), x.display_name.clone(), None)).collect(),
                            Part::Recipe => addon.meta.recipes.iter().map(|x| (x.id.clone(), format!("{} → {}", x.kind.label(), x.result), None)).collect(),
                        };
                        if rows.is_empty() {
                            continue;
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new(format!("{} ({})", part.plural(), rows.len())).size(12.5).color(MUTED).strong());
                        for (id, label, tex_path) in rows {
                            let tex = tex_path.and_then(|p| self.item_texture(ui.ctx(), &p));
                            row_frame().show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                                    match (&tex, part) {
                                        (Some(t), _) => {
                                            ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                                        }
                                        (None, Part::Entity) => paint_icon(ui.painter(), Icon::Gear, r.shrink(4.0), ORANGE),
                                        _ => paint_icon(ui.painter(), Icon::Grid, r.shrink(4.0), ORANGE),
                                    }
                                    ui.vertical(|ui| {
                                        ui.set_width(ui.available_width() - 40.0);
                                        ui.add(egui::Label::new(RichText::new(&label).color(TEXT)).truncate());
                                        ui.label(RichText::new(format!("{ns}:{id}")).size(11.5).color(MUTED));
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if icon_button(ui, Icon::Trash, 28.0, false, false, &format!("Remove {}", part.name().to_lowercase())).clicked() {
                                            actions.push(Action::RemovePart(slug.clone(), part, id.clone()));
                                        }
                                    });
                                });
                            });
                        }
                    }
                    ui.add_space(10.0);
                    let ticks = addon.tick_functions();
                    ui.label(RichText::new(format!("Runs every tick ({})", ticks.len())).size(12.5).color(MUTED).strong());
                    if ticks.is_empty() {
                        ui.label(RichText::new("Nothing yet. Press Tick Json.").color(MUTED));
                    }
                    for t in ticks {
                        ui.label(RichText::new(format!("functions/{t}.mcfunction")).font(FontId::monospace(12.5)).color(TEXT));
                    }
                });
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    if button(ui, Look::Danger, Some(Icon::Trash), "Delete add-on", ui.available_width(), 36.0).clicked() {
                        actions.push(Action::Dialog(Dialog::ConfirmDelete(slug.clone())));
                    }
                });
            });
    }

    // ---------------------------------------------------------------- creator

    fn top_bar(&mut self, ui: &mut Ui, title: &str, actions: &mut Vec<Action>, export: bool) {
        ui.horizontal(|ui| {
            ui.set_height(46.0);
            if icon_button(ui, Icon::Menu, 40.0, false, false, "Show or hide the menu").clicked() {
                self.sidebar_wide = !self.sidebar_wide;
            }
            if self.tab == Tab::Creator {
                if let Some(f) = self.folder.clone() {
                    if icon_button(ui, Icon::Back, 34.0, false, false, "Back to all add-ons").clicked() {
                        actions.push(Action::OpenFolder(None));
                    }
                    ui.label(RichText::new("Creator  /").font(FontId::monospace(22.0)).color(MUTED));
                    heading(ui, &f, 22.0);
                } else {
                    ui.add_space(8.0);
                    heading(ui, title, 22.0);
                }
            } else {
                ui.add_space(8.0);
                heading(ui, title, 22.0);
            }
            if export {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, Look::Filled, Some(Icon::Export), "Export", 112.0, 40.0).clicked() {
                        match self.target() {
                            Some(s) => actions.push(Action::Export(s)),
                            None if self.ws.as_ref().is_some_and(|w| w.addons.is_empty()) => {
                                self.toasts.push(Toast { text: "Nothing to export yet. Create an add-on first.".into(), error: true, until: ui.input(|i| i.time) + 4.0 })
                            }
                            None => actions.push(Action::Dialog(Dialog::PickExport)),
                        }
                    }
                    if let Some(folder) = self.folder.clone() {
                        if self.tab == Tab::Creator && button(ui, Look::Danger, Some(Icon::Trash), "Remove folder", 0.0, 40.0).clicked() {
                            actions.push(Action::Dialog(Dialog::ConfirmDeleteFolder(folder)));
                        }
                    }
                });
            }
        });
    }

    fn creator(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        self.top_bar(ui, "Creator", actions, true);
        ui.add_space(14.0);

        // Search row
        ui.horizontal(|ui| {
            let w = ui.available_width() - 2.0 * (44.0 + 10.0);
            let (rect, _) = ui.allocate_exact_size(vec2(w.max(120.0), 44.0), Sense::hover());
            ui.painter().rect_filled(rect, 12.0, SURFACE2);
            ui.painter().rect_stroke(rect, 12.0, Stroke::new(1.0, Color32::from_gray(70)), StrokeKind::Inside);
            paint_icon(ui.painter(), Icon::Search, Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(18.0, 18.0)), Color32::from_gray(190));
            let edit_rect = Rect::from_min_max(pos2(rect.left() + 44.0, rect.top() + 11.0), pos2(rect.right() - 12.0, rect.bottom() - 9.0));
            ui.put(
                edit_rect,
                TextEdit::singleline(&mut self.search).frame(Frame::NONE).hint_text("Search").font(FontId::proportional(15.5)),
            );
            ui.add_space(12.0);
            let sort_tip = match self.sort {
                Sort::Newest => "Sort: newest first (click for A to Z)",
                Sort::Name => "Sort: A to Z (click for newest first)",
            };
            if icon_button(ui, Icon::Filter, 44.0, true, self.sort == Sort::Name, sort_tip).clicked() {
                self.sort = if self.sort == Sort::Newest { Sort::Name } else { Sort::Newest };
            }
            let (icon, tip) = if self.grid { (Icon::Grid, "Grid view (click for list)") } else { (Icon::List, "List view (click for grid)") };
            if icon_button(ui, icon, 44.0, true, false, tip).clicked() {
                self.grid = !self.grid;
            }
        });
        ui.add_space(12.0);

        // Chip row
        ui.horizontal(|ui| {
            if button(ui, Look::Outline, Some(Icon::Gear), "Item", 96.0, 38.0).on_hover_text("Add an item to the selected add-on").clicked() {
                actions.push(Action::Add(Part::Item));
            }
            if button(ui, Look::Outline, Some(Icon::Grid), "Block", 100.0, 38.0).on_hover_text("Add a block").clicked() {
                actions.push(Action::Add(Part::Block));
            }
            if button(ui, Look::Outline, Some(Icon::Pencil), "Entity", 104.0, 38.0).on_hover_text("Add a mob").clicked() {
                actions.push(Action::Add(Part::Entity));
            }
            if button(ui, Look::Outline, Some(Icon::List), "Recipe", 106.0, 38.0).on_hover_text("Add a crafting or furnace recipe").clicked() {
                actions.push(Action::Add(Part::Recipe));
            }
            if button(ui, Look::Outline, Some(Icon::FolderPlus), "Folder", 104.0, 38.0).on_hover_text("Make a folder to group add-ons").clicked() {
                actions.push(Action::Dialog(Dialog::NewFolder(String::new())));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, Look::Ghost, None, "Tick Json", 104.0, 38.0).on_hover_text("Functions that run every game tick").clicked() {
                    actions.push(Action::Tick);
                }
            });
        });
        ui.add_space(16.0);

        let Some(ws) = &self.ws else { return };
        let q = self.search.trim().to_lowercase();
        let in_view = |a: &&Addon| {
            let folder_ok = q.is_empty() && a.meta.folder == self.folder || !q.is_empty() && (self.folder.is_none() || a.meta.folder == self.folder);
            let search_ok = q.is_empty() || a.meta.name.to_lowercase().contains(&q) || a.meta.description.to_lowercase().contains(&q);
            folder_ok && search_ok
        };
        let mut addons: Vec<Addon> = ws.addons.iter().filter(in_view).cloned().collect();
        if self.sort == Sort::Name {
            addons.sort_by_key(|a| a.meta.name.to_lowercase());
        }
        let mut folders: Vec<(String, usize)> = if self.folder.is_none() {
            ws.folders
                .iter()
                .filter(|f| q.is_empty() || f.to_lowercase().contains(&q))
                .map(|f| (f.clone(), ws.addons.iter().filter(|a| a.meta.folder.as_deref() == Some(f)).count()))
                .collect()
        } else {
            vec![]
        };
        if self.sort == Sort::Name {
            folders.sort_by_key(|f| f.0.to_lowercase());
        }

        if addons.is_empty() && folders.is_empty() {
            if !q.is_empty() {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(format!("Nothing matches \"{}\".", self.search.trim())).font(FontId::monospace(15.0)).color(MUTED));
                });
            } else {
                self.empty_state(ui, actions);
            }
            return;
        }

        let selected = self.selected.clone();
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if self.grid {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(16.0, 16.0);
                    for (f, n) in &folders {
                        folder_card(ui, f, *n, actions);
                    }
                    for a in &addons {
                        addon_card(ui, a, selected.as_deref() == Some(&a.slug), self.tex.block.id(), &ws.folders, actions);
                    }
                });
            } else {
                for (f, n) in &folders {
                    folder_row(ui, f, *n, actions);
                }
                for a in &addons {
                    addon_row(ui, a, selected.as_deref() == Some(&a.slug), self.tex.block.id(), &ws.folders, actions);
                }
            }
            ui.add_space(90.0);
        });
    }

    fn empty_state(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let avail = ui.available_rect_before_wrap();
        let content_h = 150.0 + 30.0 + 40.0 + 44.0 + 12.0 + 40.0;
        let top = ((avail.height() - content_h) / 2.0 - 30.0).max(10.0);
        ui.add_space(top);
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(170.0, 160.0), Sense::hover());
            paint_block(ui.painter(), self.tex.block.id(), r.center() + vec2(0.0, -4.0), 132.0);
            ui.add_space(18.0);
            let msg = if self.folder.is_some() { "This folder is empty..." } else { "Start building your addons..." };
            ui.label(RichText::new(msg).font(FontId::monospace(17.0)).color(Color32::from_gray(215)));
            ui.add_space(22.0);
            if button(ui, Look::Filled, Some(Icon::Gear), "Create new addon", 232.0, 44.0).clicked() {
                actions.push(Action::Dialog(self.new_addon_dialog()));
            }
            ui.add_space(10.0);
            if self.folder.is_none() && button(ui, Look::Ghost, Some(Icon::FolderPlus), "Create new folder", 232.0, 42.0).clicked() {
                actions.push(Action::Dialog(Dialog::NewFolder(String::new())));
            }
        });
    }

    // ---------------------------------------------------------------- other tabs

    fn manage(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        self.top_bar(ui, "Manage", actions, false);
        ui.add_space(6.0);
        ui.label(RichText::new("Every add-on in your workspace. Raise the version before you share an update, so Minecraft picks up the change.").color(MUTED));
        ui.add_space(12.0);
        let Some(ws) = &self.ws else { return };
        if ws.addons.is_empty() {
            self.empty_state(ui, actions);
            return;
        }
        let block = self.tex.block.id();
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for a in &ws.addons {
                row_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
                        paint_block(ui.painter(), block, r.center() + vec2(0.0, 2.0), 32.0);
                        ui.vertical(|ui| {
                            ui.set_width(260.0);
                            ui.add(egui::Label::new(RichText::new(&a.meta.name).size(15.5).color(TEXT).strong()).truncate());
                            ui.label(
                                RichText::new(format!(
                                    "v{}  ·  {} parts  ·  {}",
                                    a.version_string(),
                                    a.meta.part_count(),
                                    a.meta.folder.clone().unwrap_or_else(|| "No folder".into())
                                ))
                                .color(MUTED),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_button(ui, Icon::Trash, 36.0, true, false, "Delete").clicked() {
                                actions.push(Action::Dialog(Dialog::ConfirmDelete(a.slug.clone())));
                            }
                            if icon_button(ui, Icon::Open, 36.0, true, false, "Open folder").clicked() {
                                actions.push(Action::Reveal(a.dir.clone()));
                            }
                            if icon_button(ui, Icon::Pencil, 36.0, true, false, "Edit name and description").clicked() {
                                actions.push(Action::Dialog(Dialog::EditInfo(a.slug.clone(), a.meta.name.clone(), a.meta.description.clone())));
                            }
                            if icon_button(ui, Icon::Up, 36.0, true, false, "Raise version (1.0.0 → 1.0.1)").clicked() {
                                actions.push(Action::Bump(a.slug.clone()));
                            }
                            if button(ui, Look::Outline, Some(Icon::Export), "Export", 0.0, 36.0).clicked() {
                                actions.push(Action::Export(a.slug.clone()));
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
        });
    }

    fn exports(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        self.top_bar(ui, "Addons", actions, false);
        ui.add_space(6.0);
        ui.label(RichText::new("Your exported .mcaddon files. Open one and Minecraft imports it.").color(MUTED));
        ui.add_space(12.0);
        let Some(ws) = &self.ws else { return };
        let files = ws.exported_files();
        let dir = ws.exports_dir();
        if files.is_empty() {
            ui.add_space(60.0);
            ui.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(120.0, 110.0), Sense::hover());
                paint_block(ui.painter(), self.tex.block.id(), r.center(), 80.0);
                ui.add_space(14.0);
                ui.label(RichText::new("Nothing exported yet...").font(FontId::monospace(16.0)).color(Color32::from_gray(215)));
                ui.label(RichText::new("Press Export on the Creator screen.").color(MUTED));
            });
            return;
        }
        ui.horizontal(|ui| {
            if button(ui, Look::Ghost, Some(Icon::Open), "Open exports folder", 0.0, 36.0).clicked() {
                actions.push(Action::Reveal(dir.clone()));
            }
        });
        ui.add_space(8.0);
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (p, size) in files {
                row_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                        paint_block(ui.painter(), self.tex.block.id(), r.center() + vec2(0.0, 2.0), 28.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(p.file_name().unwrap_or_default().to_string_lossy()).size(15.0).color(TEXT).strong());
                            ui.label(RichText::new(format!("{:.1} KB", size as f64 / 1024.0)).color(MUTED));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if button(ui, Look::Ghost, Some(Icon::Open), "Show in folder", 0.0, 36.0).clicked() {
                                actions.push(Action::Reveal(p.clone()));
                            }
                            if button(ui, Look::Filled, None, "Open in Minecraft", 0.0, 36.0).clicked() {
                                actions.push(Action::Launch(p.clone()));
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
        });
    }

    fn showcase(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        self.top_bar(ui, "Showcase", actions, false);
        ui.add_space(80.0);
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(96.0, 66.0), Sense::hover());
            ui.painter().image(self.tex.showcase.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            ui.add_space(16.0);
            ui.label(RichText::new("Showcase is coming soon...").font(FontId::monospace(17.0)).color(Color32::from_gray(215)));
            ui.label(RichText::new("A place to show off your finished add-ons with pictures.").color(MUTED));
        });
    }

    // ---------------------------------------------------------------- dialogs

    fn dialogs(&mut self, ctx: &egui::Context) {
        let dialog = std::mem::replace(&mut self.dialog, Dialog::None);
        let mut keep = true;
        let mut next: Option<Dialog> = None;
        let mut actions = vec![];
        let folders = self.ws.as_ref().map(|w| w.folders.clone()).unwrap_or_default();
        let addons: Vec<(String, String)> =
            self.ws.as_ref().map(|w| w.addons.iter().map(|a| (a.slug.clone(), a.meta.name.clone())).collect()).unwrap_or_default();
        let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter));

        let mut dialog = dialog;
        match &mut dialog {
            Dialog::None => {}
            Dialog::NewAddon(form) => {
                let resp = modal(ctx, "new_addon", "Create new addon", |ui| {
                    field(ui, "Name", &mut form.name, "My first add-on", true);
                    field(ui, "Author", &mut form.author, "Your name", false);
                    let src = if form.author.trim().is_empty() { form.name.trim() } else { form.author.trim() };
                    let auto = if src.is_empty() { "made from your name".to_string() } else { identifier(src) };
                    field(ui, "Namespace (used in ids like name:ruby)", &mut form.namespace, &auto, false);
                    field(ui, "Description", &mut form.description, "What does it add?", false);
                    if !folders.is_empty() {
                        ui.label(RichText::new("Folder").color(MUTED));
                        egui::ComboBox::from_id_salt("new_folder")
                            .selected_text(form.folder.clone().unwrap_or_else(|| "None".into()))
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut form.folder, None, "None");
                                for f in &folders {
                                    ui.selectable_value(&mut form.folder, Some(f.clone()), f);
                                }
                            });
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new("Makes a behavior pack and a resource pack that are linked to each other.").size(12.5).color(MUTED));
                    dialog_buttons(ui, "Create")
                });
                let valid = !form.name.trim().is_empty();
                let resp = if resp.is_none() && enter && valid { Some(true) } else { resp };
                match resp {
                    Some(true) => {
                        let form = form.clone();
                        if let Some(ws) = self.ws.as_mut() {
                            let root = ws.root.clone();
                            match ws.create_addon(&form) {
                                Ok(slug) => {
                                    if !form.author.trim().is_empty() && form.author.trim() != self.author {
                                        self.author = form.author.trim().to_string();
                                        let _ = std::fs::write(settings_path(&root), serde_json::json!({ "author": self.author }).to_string());
                                    }
                                    self.selected = Some(slug);
                                    self.search.clear();
                                    self.toast(ctx, format!("Created {}", form.name.trim()), false);
                                    keep = false;
                                }
                                Err(e) => self.toast(ctx, e, true),
                            }
                        }
                    }
                    Some(false) => keep = false,
                    None => {}
                }
            }
            Dialog::NewFolder(name) => {
                let resp = modal(ctx, "new_folder", "Create new folder", |ui| {
                    field(ui, "Folder name", name, "Weapons", true);
                    ui.label(RichText::new("Folders only group add-ons in this app. They don't change the add-ons.").size(12.5).color(MUTED));
                    dialog_buttons(ui, "Create")
                });
                if resp == Some(true) || (resp.is_none() && enter && !name.trim().is_empty()) {
                    if let Some(ws) = self.ws.as_mut() {
                        let r = ws.create_folder(name);
                        if self.report(ctx, r, "Folder created") {
                            keep = false;
                        }
                    }
                } else if resp == Some(false) {
                    keep = false;
                }
            }
            Dialog::AddItem(slug, form) => {
                let addon_name = addons.iter().find(|a| &a.0 == slug).map(|a| a.1.clone()).unwrap_or_default();
                let ns = self.ws.as_ref().and_then(|w| w.get(slug)).map(|a| a.meta.namespace.clone()).unwrap_or_default();
                let resp = modal(ctx, "add_item", &format!("Add item to {addon_name}"), |ui| {
                    let before = form.name.clone();
                    field(ui, "Item name", &mut form.name, "Ruby", true);
                    if !form.id_edited && before != form.name {
                        form.id = identifier(&form.name);
                    }
                    let before_id = form.id.clone();
                    let shown = if form.id.trim().is_empty() { "your_item".to_string() } else { identifier(&form.id) };
                    field(ui, &format!("Id (becomes {ns}:{shown})"), &mut form.id, "ruby", false);
                    if before_id != form.id {
                        form.id_edited = true;
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Max stack").color(MUTED));
                        ui.add(egui::DragValue::new(&mut form.stack).range(1..=64));
                        ui.add_space(16.0);
                        ui.label(RichText::new("Creative tab").color(MUTED));
                        egui::ComboBox::from_id_salt("cat").selected_text(&form.category).show_ui(ui, |ui| {
                            for c in ["items", "equipment", "construction", "nature"] {
                                ui.selectable_value(&mut form.category, c.to_string(), c);
                            }
                        });
                    });
                    ui.label(RichText::new("You get a placeholder texture. Swap the png in RP/textures/items for your own art.").size(12.5).color(MUTED));
                    dialog_buttons(ui, "Add item")
                });
                if resp == Some(true) || (resp.is_none() && enter && !form.name.trim().is_empty()) {
                    let item = ItemDef { id: if form.id.trim().is_empty() { form.name.clone() } else { form.id.clone() }, display_name: form.name.clone(), max_stack: form.stack, category: form.category.clone() };
                    let slug = slug.clone();
                    if let Some(ws) = self.ws.as_mut() {
                        let r = ws.add_item(&slug, item);
                        if self.report(ctx, r, "Item added") {
                            self.selected = Some(slug);
                            keep = false;
                        }
                    }
                } else if resp == Some(false) {
                    keep = false;
                }
            }
            Dialog::AddBlock(slug, f) => {
                let addon_name = addons.iter().find(|a| &a.0 == slug).map(|a| a.1.clone()).unwrap_or_default();
                let ns = self.ws.as_ref().and_then(|w| w.get(slug)).map(|a| a.meta.namespace.clone()).unwrap_or_default();
                let resp = modal(ctx, "add_block", &format!("Add block to {addon_name}"), |ui| {
                    name_and_id(ui, "Block", "Ruby Block", &ns, &mut f.name, &mut f.id, &mut f.id_edited);
                    egui::Grid::new("block_grid").num_columns(2).spacing(vec2(14.0, 10.0)).show(ui, |ui| {
                        ui.label(RichText::new("Seconds to break").color(MUTED));
                        ui.add(egui::DragValue::new(&mut f.destroy_time).range(0.0..=50.0).speed(0.1).max_decimals(1));
                        ui.end_row();
                        ui.label(RichText::new("Glow (0 to 15)").color(MUTED));
                        ui.add(egui::Slider::new(&mut f.light, 0..=15));
                        ui.end_row();
                        ui.label(RichText::new("Sound").color(MUTED));
                        egui::ComboBox::from_id_salt("sound").selected_text(&f.sound).show_ui(ui, |ui| {
                            for c in ["stone", "wood", "grass", "gravel", "sand", "glass", "metal", "cloth"] {
                                ui.selectable_value(&mut f.sound, c.to_string(), c);
                            }
                        });
                        ui.end_row();
                        ui.label(RichText::new("Creative tab").color(MUTED));
                        egui::ComboBox::from_id_salt("bcat").selected_text(&f.category).show_ui(ui, |ui| {
                            for c in ["construction", "nature", "equipment", "items"] {
                                ui.selectable_value(&mut f.category, c.to_string(), c);
                            }
                        });
                        ui.end_row();
                    });
                    ui.label(RichText::new("You get a placeholder texture. Swap the png in RP/textures/blocks for your own art.").size(12.5).color(MUTED));
                    dialog_buttons(ui, "Add block")
                });
                if resp == Some(true) || (resp.is_none() && enter && !f.name.trim().is_empty()) {
                    let b = BlockDef { id: f.id.clone(), display_name: f.name.clone(), destroy_time: f.destroy_time, light: f.light, category: f.category.clone(), sound: f.sound.clone() };
                    let slug = slug.clone();
                    if let Some(ws) = self.ws.as_mut() {
                        let r = ws.add_block(&slug, b);
                        if self.report(ctx, r, "Block added") {
                            self.selected = Some(slug);
                            keep = false;
                        }
                    }
                } else if resp == Some(false) {
                    keep = false;
                }
            }
            Dialog::AddEntity(slug, f) => {
                let addon_name = addons.iter().find(|a| &a.0 == slug).map(|a| a.1.clone()).unwrap_or_default();
                let ns = self.ws.as_ref().and_then(|w| w.get(slug)).map(|a| a.meta.namespace.clone()).unwrap_or_default();
                let resp = modal(ctx, "add_entity", &format!("Add entity to {addon_name}"), |ui| {
                    name_and_id(ui, "Entity", "Ruby Golem", &ns, &mut f.name, &mut f.id, &mut f.id_edited);
                    egui::Grid::new("entity_grid").num_columns(2).spacing(vec2(14.0, 10.0)).show(ui, |ui| {
                        ui.label(RichText::new("Health").color(MUTED));
                        ui.add(egui::DragValue::new(&mut f.health).range(1..=1000));
                        ui.end_row();
                        ui.label(RichText::new("Speed").color(MUTED));
                        ui.add(egui::Slider::new(&mut f.speed, 0.05..=0.6).max_decimals(2));
                        ui.end_row();
                        ui.label(RichText::new("Attacks players").color(MUTED));
                        ui.checkbox(&mut f.hostile, "");
                        ui.end_row();
                        if f.hostile {
                            ui.label(RichText::new("Damage").color(MUTED));
                            ui.add(egui::DragValue::new(&mut f.damage).range(1..=100));
                            ui.end_row();
                        }
                        ui.label(RichText::new("Spawn egg colours").color(MUTED));
                        ui.horizontal(|ui| {
                            ui.color_edit_button_srgb(&mut f.base);
                            ui.color_edit_button_srgb(&mut f.spots);
                        });
                        ui.end_row();
                    });
                    ui.label(RichText::new("Makes a four-legged mob that walks with the game's own animation, plus a spawn egg. Its texture uses the egg colours; swap the png in RP/textures/entity.").size(12.5).color(MUTED));
                    dialog_buttons(ui, "Add entity")
                });
                if resp == Some(true) || (resp.is_none() && enter && !f.name.trim().is_empty()) {
                    let e = EntityDef { id: f.id.clone(), display_name: f.name.clone(), health: f.health, speed: f.speed, hostile: f.hostile, damage: f.damage, egg_base: hex(f.base), egg_spots: hex(f.spots) };
                    let slug = slug.clone();
                    if let Some(ws) = self.ws.as_mut() {
                        let r = ws.add_entity(&slug, e);
                        if self.report(ctx, r, "Entity added") {
                            self.selected = Some(slug);
                            keep = false;
                        }
                    }
                } else if resp == Some(false) {
                    keep = false;
                }
            }
            Dialog::AddRecipe(slug, f) => {
                let addon = self.ws.as_ref().and_then(|w| w.get(slug)).cloned();
                let addon_name = addon.as_ref().map(|a| a.meta.name.clone()).unwrap_or_default();
                let own: Vec<String> = addon
                    .as_ref()
                    .map(|a| {
                        let ns = &a.meta.namespace;
                        a.meta.items.iter().map(|x| format!("{ns}:{}", x.id)).chain(a.meta.blocks.iter().map(|x| format!("{ns}:{}", x.id))).collect()
                    })
                    .unwrap_or_default();
                let resp = modal(ctx, "add_recipe", &format!("Add recipe to {addon_name}"), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Type").color(MUTED));
                        egui::ComboBox::from_id_salt("rkind").selected_text(f.kind.label()).show_ui(ui, |ui| {
                            for k in [RecipeKind::Shaped, RecipeKind::Shapeless, RecipeKind::Furnace] {
                                ui.selectable_value(&mut f.kind, k, k.label());
                            }
                        });
                    });
                    ui.add_space(4.0);
                    let help = match f.kind {
                        RecipeKind::Shaped => "Fill the crafting grid. Write item ids like diamond, stick or your own ayub:ruby.",
                        RecipeKind::Shapeless => "Put the ingredients anywhere in the grid. Order doesn't matter.",
                        RecipeKind::Furnace => "What you put in the furnace, and what comes out.",
                    };
                    ui.label(RichText::new(help).size(12.5).color(MUTED));
                    ui.add_space(4.0);
                    if f.kind == RecipeKind::Furnace {
                        field(ui, "Input", &mut f.grid[0], "raw_iron", true);
                    } else {
                        egui::Grid::new("rgrid").spacing(vec2(8.0, 8.0)).show(ui, |ui| {
                            for i in 0..9 {
                                ui.add_sized([128.0, 34.0], TextEdit::singleline(&mut f.grid[i]).hint_text("empty").margin(vec2(8.0, 8.0)));
                                if i % 3 == 2 {
                                    ui.end_row();
                                }
                            }
                        });
                        ui.add_space(6.0);
                    }
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(300.0);
                            field(ui, "Makes", &mut f.result, own.first().map(String::as_str).unwrap_or("diamond_sword"), false);
                        });
                        if f.kind != RecipeKind::Furnace {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Count").color(MUTED));
                                ui.add(egui::DragValue::new(&mut f.count).range(1..=64));
                            });
                        }
                    });
                    if !own.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Your ids:").size(12.5).color(MUTED));
                            for id in &own {
                                if ui.small_button(id).on_hover_text("Use as the result").clicked() {
                                    f.result = id.clone();
                                }
                            }
                        });
                    }
                    dialog_buttons(ui, "Add recipe")
                });
                if resp == Some(true) {
                    let r = RecipeDef { id: String::new(), kind: f.kind, grid: f.grid.clone(), result: f.result.clone(), count: f.count };
                    let slug = slug.clone();
                    if let Some(ws) = self.ws.as_mut() {
                        let res = ws.add_recipe(&slug, r);
                        if self.report(ctx, res, "Recipe added") {
                            self.selected = Some(slug);
                            keep = false;
                        }
                    }
                } else if resp == Some(false) {
                    keep = false;
                }
            }
            Dialog::Tick(slug, new_fn) => {
                let addon = self.ws.as_ref().and_then(|w| w.get(slug)).cloned();
                let ticks = addon.as_ref().map(|a| a.tick_functions()).unwrap_or_default();
                let title = format!("Tick Json: {}", addon.as_ref().map(|a| a.meta.name.clone()).unwrap_or_default());
                let mut add = false;
                let resp = modal(ctx, "tick", &title, |ui| {
                    ui.label(RichText::new("These functions run every game tick (20 times a second). They live in BP/functions.").size(12.5).color(MUTED));
                    ui.add_space(6.0);
                    if ticks.is_empty() {
                        ui.label(RichText::new("None yet.").color(MUTED));
                    }
                    for t in &ticks {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{t}.mcfunction")).font(FontId::monospace(13.5)).color(TEXT));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(ui, Icon::Trash, 26.0, false, false, "Stop running it every tick").clicked() {
                                    actions.push(Action::RemoveTick(slug.clone(), t.clone()));
                                }
                                if let Some(a) = &addon {
                                    if icon_button(ui, Icon::Open, 26.0, false, false, "Open the file").clicked() {
                                        actions.push(Action::Launch(a.bp_dir().join("functions").join(format!("{t}.mcfunction"))));
                                    }
                                }
                            });
                        });
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let r = ui.add(TextEdit::singleline(new_fn).hint_text("function name, e.g. main").desired_width(ui.available_width() - 90.0));
                        if ui.memory(|m| m.focused().is_none()) {
                            r.request_focus();
                        }
                        if button(ui, Look::Outline, Some(Icon::Plus), "Add", 80.0, 32.0).clicked() {
                            add = true;
                        }
                    });
                    ui.add_space(8.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| button(ui, Look::Ghost, None, "Done", 90.0, 36.0).clicked())
                        .inner
                        .then_some(false)
                });
                if add || (enter && !new_fn.trim().is_empty()) {
                    let name = new_fn.clone();
                    if let Some(ws) = self.ws.as_mut() {
                        let r = ws.add_tick_function(slug, &name);
                        if self.report(ctx, r, "") {
                            new_fn.clear();
                        }
                    }
                }
                if resp == Some(false) {
                    keep = false;
                }
            }
            Dialog::EditInfo(slug, name, desc) => {
                let resp = modal(ctx, "edit", "Edit add-on", |ui| {
                    field(ui, "Name", name, "", true);
                    field(ui, "Description", desc, "", false);
                    dialog_buttons(ui, "Save")
                });
                if resp == Some(true) {
                    let (s, n, d) = (slug.clone(), name.clone(), desc.clone());
                    if let Some(ws) = self.ws.as_mut() {
                        let r = ws.edit_info(&s, &n, &d);
                        if self.report(ctx, r, "Saved") {
                            keep = false;
                        }
                    }
                } else if resp == Some(false) {
                    keep = false;
                }
            }
            Dialog::ConfirmDelete(slug) => {
                let name = addons.iter().find(|a| &a.0 == slug).map(|a| a.1.clone()).unwrap_or_default();
                let resp = modal(ctx, "confirm_delete", &format!("Delete {name}?"), |ui| {
                    ui.label("This removes the add-on's folder from your workspace. You can't undo it. Files you already exported stay.");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if button(ui, Look::Danger, Some(Icon::Trash), "Delete", 110.0, 36.0).clicked() {
                            return Some(true);
                        }
                        if button(ui, Look::Ghost, None, "Cancel", 100.0, 36.0).clicked() {
                            return Some(false);
                        }
                        None
                    })
                    .inner
                });
                match resp {
                    Some(true) => {
                        actions.push(Action::DeleteNow(slug.clone()));
                        keep = false;
                    }
                    Some(false) => keep = false,
                    None => {}
                }
            }
            Dialog::ConfirmDeleteFolder(name) => {
                let resp = modal(ctx, "confirm_delete_folder", &format!("Remove folder {name}?"), |ui| {
                    ui.label("The add-ons inside are kept and go back to the main screen.");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if button(ui, Look::Danger, Some(Icon::Trash), "Remove", 110.0, 36.0).clicked() {
                            return Some(true);
                        }
                        if button(ui, Look::Ghost, None, "Cancel", 100.0, 36.0).clicked() {
                            return Some(false);
                        }
                        None
                    })
                    .inner
                });
                match resp {
                    Some(true) => {
                        actions.push(Action::DeleteFolderNow(name.clone()));
                        keep = false;
                    }
                    Some(false) => keep = false,
                    None => {}
                }
            }
            Dialog::PickExport | Dialog::PickFor(_) => {
                let title_owned;
                let (id, title) = match &dialog {
                    Dialog::PickExport => ("pick_export", "Which add-on do you want to export?"),
                    Dialog::PickFor(Some(part)) => {
                        title_owned = format!("Add {} {} to which add-on?", if *part == Part::Item || *part == Part::Entity { "an" } else { "a" }, part.name().to_lowercase());
                        ("pick_part", title_owned.as_str())
                    }
                    _ => ("pick_tick", "Edit Tick Json for which add-on?"),
                };
                let mut picked = None;
                let resp = modal(ctx, id, title, |ui| {
                    ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for (slug, name) in &addons {
                            if button(ui, Look::Ghost, None, name, ui.available_width(), 36.0).clicked() {
                                picked = Some(slug.clone());
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| button(ui, Look::Ghost, None, "Cancel", 90.0, 34.0).clicked())
                        .inner
                        .then_some(false)
                });
                if let Some(slug) = picked {
                    keep = false;
                    match dialog {
                        Dialog::PickExport => actions.push(Action::Export(slug)),
                        Dialog::PickFor(Some(part)) => next = Some(add_dialog(slug, part)),
                        _ => next = Some(Dialog::Tick(slug, String::new())),
                    }
                } else if resp == Some(false) {
                    keep = false;
                }
            }
            Dialog::Exported(path) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                let resp = modal(ctx, "exported", "Exported!", |ui| {
                    ui.label(RichText::new(&name).font(FontId::monospace(14.0)).color(ORANGE));
                    ui.label(RichText::new("Open it and Minecraft imports both packs. Then turn on the behavior pack in your world's settings.").color(Color32::from_gray(210)));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if button(ui, Look::Filled, None, "Open in Minecraft", 0.0, 36.0).clicked() {
                            actions.push(Action::Launch(path.clone()));
                        }
                        if button(ui, Look::Ghost, Some(Icon::Open), "Show in folder", 0.0, 36.0).clicked() {
                            actions.push(Action::Reveal(path.clone()));
                        }
                        if button(ui, Look::Ghost, None, "Close", 80.0, 36.0).clicked() {
                            return Some(false);
                        }
                        None
                    })
                    .inner
                });
                if resp.is_some() {
                    keep = false;
                }
            }
        }
        if escape_pressed(ctx) && !matches!(dialog, Dialog::None) {
            keep = false;
        }
        self.dialog = match next {
            Some(d) => d,
            None if keep => dialog,
            None => Dialog::None,
        };
        self.apply(ctx, actions);
    }
}

fn escape_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Escape))
}

fn add_dialog(slug: String, part: Part) -> Dialog {
    match part {
        Part::Item => Dialog::AddItem(slug, new_item_form()),
        Part::Block => Dialog::AddBlock(
            slug,
            BlockForm { name: String::new(), id: String::new(), id_edited: false, destroy_time: 1.5, light: 0, category: "construction".into(), sound: "stone".into() },
        ),
        Part::Entity => Dialog::AddEntity(
            slug,
            EntityForm { name: String::new(), id: String::new(), id_edited: false, health: 20, speed: 0.25, hostile: false, damage: 3, base: [70, 150, 90], spots: [230, 210, 90] },
        ),
        Part::Recipe => Dialog::AddRecipe(slug, RecipeForm { kind: RecipeKind::Shaped, grid: vec![String::new(); 9], result: String::new(), count: 1 }),
    }
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Name field plus an id that follows the name until you type your own.
fn name_and_id(ui: &mut Ui, what: &str, hint: &str, ns: &str, name: &mut String, id: &mut String, id_edited: &mut bool) {
    let before = name.clone();
    field(ui, &format!("{what} name"), name, hint, true);
    if !*id_edited && before != *name {
        *id = identifier(name);
    }
    let shown = if id.trim().is_empty() { "your_id".to_string() } else { identifier(id) };
    let before_id = id.clone();
    field(ui, &format!("Id (becomes {ns}:{shown})"), id, &identifier(hint), false);
    if before_id != *id {
        *id_edited = true;
    }
}

fn new_item_form() -> ItemForm {
    ItemForm { name: String::new(), id: String::new(), id_edited: false, stack: 64, category: "items".into() }
}

fn row_frame() -> Frame {
    Frame::NONE.fill(Color32::from_rgba_unmultiplied(36, 36, 38, 235)).corner_radius(12).inner_margin(Margin::symmetric(12, 10)).stroke(Stroke::new(1.0, Color32::from_gray(52)))
}

/// Shows a dialog box. The closure returns Some(true) to confirm, Some(false) to cancel.
fn modal(ctx: &egui::Context, id: &str, title: &str, body: impl FnOnce(&mut Ui) -> Option<bool>) -> Option<bool> {
    egui::Modal::new(Id::unique(id))
        .frame(Frame::NONE.fill(SURFACE).corner_radius(16).inner_margin(Margin::same(22)).stroke(Stroke::new(1.0, BORDER)))
        .show(ctx, |ui| {
            ui.set_width(440.0);
            heading(ui, title, 18.0);
            ui.add_space(10.0);
            body(ui)
        })
        .inner
}

fn field(ui: &mut Ui, label: &str, value: &mut String, hint: &str, focus: bool) {
    ui.label(RichText::new(label).color(MUTED));
    let r = ui.add(TextEdit::singleline(value).hint_text(hint).desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)));
    if focus && ui.memory(|m| m.focused().is_none()) {
        r.request_focus();
    }
    ui.add_space(4.0);
}

fn dialog_buttons(ui: &mut Ui, ok: &str) -> Option<bool> {
    ui.add_space(10.0);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if button(ui, Look::Filled, None, ok, 100.0, 38.0).clicked() {
            return Some(true);
        }
        if button(ui, Look::Ghost, None, "Cancel", 90.0, 38.0).clicked() {
            return Some(false);
        }
        None
    })
    .inner
}

const CARD: egui::Vec2 = egui::Vec2 { x: 212.0, y: 196.0 };

fn card_menu(ui: &mut Ui, a: &Addon, folders: &[String], actions: &mut Vec<Action>) {
    if ui.button("Export .mcaddon").clicked() {
        actions.push(Action::Export(a.slug.clone()));
    }
    for part in Part::ALL {
        if ui.button(format!("Add {}", part.name().to_lowercase())).clicked() {
            actions.push(Action::Dialog(add_dialog(a.slug.clone(), part)));
        }
    }
    if ui.button("Open folder").clicked() {
        actions.push(Action::Reveal(a.dir.clone()));
    }
    if !folders.is_empty() || a.meta.folder.is_some() {
        ui.menu_button("Move to folder", |ui| {
            if a.meta.folder.is_some() && ui.button("No folder").clicked() {
                actions.push(Action::MoveTo(a.slug.clone(), None));
            }
            for f in folders {
                if a.meta.folder.as_deref() != Some(f) && ui.button(f).clicked() {
                    actions.push(Action::MoveTo(a.slug.clone(), Some(f.clone())));
                }
            }
        });
    }
    ui.separator();
    if ui.button(RichText::new("Delete").color(DANGER)).clicked() {
        actions.push(Action::Dialog(Dialog::ConfirmDelete(a.slug.clone())));
    }
}

fn addon_card(ui: &mut Ui, a: &Addon, selected: bool, block: egui::TextureId, folders: &[String], actions: &mut Vec<Action>) {
    let (rect, resp) = ui.allocate_exact_size(CARD, Sense::click());
    let p = ui.painter();
    let hov = resp.hovered();
    p.rect_filled(rect, 16.0, Color32::from_rgba_unmultiplied(34, 34, 36, 240));
    let art = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(rect.width() - 16.0, 112.0));
    p.rect_filled(art, 12.0, Color32::from_rgba_unmultiplied(20, 20, 21, 255));
    paint_block(p, block, art.center() + vec2(0.0, 4.0), 64.0);
    let n = a.meta.part_count();
    if n > 0 {
        let badge = Rect::from_min_size(art.right_top() + vec2(-66.0, 8.0), vec2(58.0, 22.0));
        p.rect_filled(badge, 11.0, orange_a(40));
        p.text(badge.center(), Align2::CENTER_CENTER, format!("{n} part{}", if n == 1 { "" } else { "s" }), FontId::proportional(11.5), ORANGE);
    }
    fit_text(p, pos2(rect.left() + 16.0, art.bottom() + 14.0), Align2::LEFT_TOP, &a.meta.name, FontId::proportional(16.0), TEXT, rect.width() - 32.0);
    fit_text(
        p,
        pos2(rect.left() + 16.0, art.bottom() + 38.0),
        Align2::LEFT_TOP,
        &format!("v{}  ·  {}:", a.version_string(), a.meta.namespace),
        FontId::proportional(12.5),
        MUTED,
        rect.width() - 32.0,
    );
    let stroke = if selected {
        Stroke::new(2.0, ORANGE)
    } else if hov {
        Stroke::new(1.0, orange_a(150))
    } else {
        Stroke::new(1.0, Color32::from_gray(54))
    };
    p.rect_stroke(rect, 16.0, stroke, StrokeKind::Inside);
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() {
        actions.push(Action::Select(if selected { None } else { Some(a.slug.clone()) }));
    }
    resp.context_menu(|ui| card_menu(ui, a, folders, actions));
}

fn folder_card(ui: &mut Ui, name: &str, count: usize, actions: &mut Vec<Action>) {
    let (rect, resp) = ui.allocate_exact_size(CARD, Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 16.0, Color32::from_rgba_unmultiplied(34, 34, 36, 240));
    let art = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(rect.width() - 16.0, 112.0));
    p.rect_filled(art, 12.0, orange_a(16));
    paint_icon(p, Icon::Folder, Rect::from_center_size(art.center(), vec2(62.0, 62.0)), ORANGE);
    fit_text(p, pos2(rect.left() + 16.0, art.bottom() + 14.0), Align2::LEFT_TOP, name, FontId::proportional(16.0), TEXT, rect.width() - 32.0);
    p.text(
        pos2(rect.left() + 16.0, art.bottom() + 38.0),
        Align2::LEFT_TOP,
        format!("Folder  ·  {count} add-on{}", if count == 1 { "" } else { "s" }),
        FontId::proportional(12.5),
        MUTED,
    );
    p.rect_stroke(rect, 16.0, Stroke::new(1.0, if resp.hovered() { orange_a(150) } else { Color32::from_gray(54) }), StrokeKind::Inside);
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() {
        actions.push(Action::OpenFolder(Some(name.to_string())));
    }
    resp.context_menu(|ui| {
        if ui.button("Open").clicked() {
            actions.push(Action::OpenFolder(Some(name.to_string())));
        }
        if ui.button(RichText::new("Remove folder").color(DANGER)).clicked() {
            actions.push(Action::Dialog(Dialog::ConfirmDeleteFolder(name.to_string())));
        }
    });
}

fn addon_row(ui: &mut Ui, a: &Addon, selected: bool, block: egui::TextureId, folders: &[String], actions: &mut Vec<Action>) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 12.0, Color32::from_rgba_unmultiplied(34, 34, 36, 240));
    paint_block(p, block, pos2(rect.left() + 34.0, rect.center().y + 2.0), 32.0);
    fit_text(p, pos2(rect.left() + 66.0, rect.center().y - 2.0), Align2::LEFT_BOTTOM, &a.meta.name, FontId::proportional(15.5), TEXT, rect.width() - 260.0);
    p.text(pos2(rect.left() + 66.0, rect.center().y + 2.0), Align2::LEFT_TOP, format!("v{}  ·  {}:", a.version_string(), a.meta.namespace), FontId::proportional(12.5), MUTED);
    p.text(pos2(rect.right() - 18.0, rect.center().y), Align2::RIGHT_CENTER, format!("{} parts", a.meta.part_count()), FontId::proportional(13.0), MUTED);
    let stroke = if selected { Stroke::new(2.0, ORANGE) } else if resp.hovered() { Stroke::new(1.0, orange_a(150)) } else { Stroke::new(1.0, Color32::from_gray(54)) };
    p.rect_stroke(rect, 12.0, stroke, StrokeKind::Inside);
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() {
        actions.push(Action::Select(if selected { None } else { Some(a.slug.clone()) }));
    }
    resp.context_menu(|ui| card_menu(ui, a, folders, actions));
    ui.add_space(4.0);
}

fn folder_row(ui: &mut Ui, name: &str, count: usize, actions: &mut Vec<Action>) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 12.0, Color32::from_rgba_unmultiplied(34, 34, 36, 240));
    paint_icon(p, Icon::Folder, Rect::from_center_size(pos2(rect.left() + 34.0, rect.center().y), vec2(30.0, 30.0)), ORANGE);
    p.text(pos2(rect.left() + 66.0, rect.center().y - 2.0), Align2::LEFT_BOTTOM, name, FontId::proportional(15.5), TEXT);
    p.text(pos2(rect.left() + 66.0, rect.center().y + 2.0), Align2::LEFT_TOP, format!("Folder  ·  {count} add-ons"), FontId::proportional(12.5), MUTED);
    p.rect_stroke(rect, 12.0, Stroke::new(1.0, if resp.hovered() { orange_a(150) } else { Color32::from_gray(54) }), StrokeKind::Inside);
    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        actions.push(Action::OpenFolder(Some(name.to_string())));
    }
    ui.add_space(4.0);
}

/// Opens Explorer with the file selected (or the folder itself).
fn reveal(p: &Path) {
    #[cfg(windows)]
    {
        let _ = if p.is_file() {
            std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn()
        } else {
            std::process::Command::new("explorer").arg(p).spawn()
        };
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg("-R").arg(p).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let dir = if p.is_file() { p.parent().unwrap_or(p) } else { p };
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
}

/// Opens a file with its default app. For .mcaddon that is Minecraft.
fn launch(p: &Path) {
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

impl eframe::App for AddonMakerApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut actions = vec![];
        self.sidebar(ui);
        if self.tab == Tab::Creator {
            self.details(ui, &mut actions);
        }
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(BG).inner_margin(Margin { left: 26, right: 26, top: 16, bottom: 12 }))
            .show(ui, |ui| {
                let full = ui.max_rect().expand2(vec2(26.0, 16.0));
                paint_pattern(ui.painter(), full);
                if let Some(e) = &self.ws_error {
                    ui.label(RichText::new(format!("Couldn't open the workspace folder: {e}")).color(DANGER));
                    return;
                }
                match self.tab {
                    Tab::Creator => {
                        self.creator(ui, &mut actions);
                        let has_any = self.ws.as_ref().is_some_and(|w| !w.addons.is_empty() || !w.folders.is_empty());
                        if has_any {
                            let pos = full.right_bottom() - vec2(90.0, 90.0);
                            egui::Area::new(Id::unique("fab")).fixed_pos(pos).order(egui::Order::Foreground).show(&ctx, |ui| {
                                if fab(ui, Icon::FilePlus, 60.0).clicked() {
                                    actions.push(Action::Dialog(self.new_addon_dialog()));
                                }
                            });
                        }
                    }
                    Tab::Manage => self.manage(ui, &mut actions),
                    Tab::Addons => self.exports(ui, &mut actions),
                    Tab::Showcase => self.showcase(ui, &mut actions),
                }
            });
        self.apply(&ctx, actions);
        self.dialogs(&ctx);

        // Toasts
        let now = ctx.input(|i| i.time);
        self.toasts.retain(|t| t.until > now);
        if !self.toasts.is_empty() {
            let screen = ctx.content_rect();
            egui::Area::new(Id::unique("toasts"))
                .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -24.0))
                .order(egui::Order::Tooltip)
                .interactable(false)
                .show(&ctx, |ui| {
                    ui.set_max_width(screen.width() * 0.6);
                    for t in &self.toasts {
                        Frame::NONE
                            .fill(if t.error { Color32::from_rgb(70, 28, 28) } else { Color32::from_rgb(40, 40, 42) })
                            .stroke(Stroke::new(1.0, if t.error { DANGER } else { orange_a(160) }))
                            .corner_radius(10)
                            .inner_margin(Margin::symmetric(16, 10))
                            .show(ui, |ui| {
                                ui.label(RichText::new(&t.text).color(TEXT));
                            });
                        ui.add_space(6.0);
                    }
                });
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }
}
