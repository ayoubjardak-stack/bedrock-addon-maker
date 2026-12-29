//! Full editors: one screen per item, block, entity or recipe, and the pack settings.
//! Left: the settings form. Right: the texture painter and a live JSON preview.

use crate::art;
use crate::content::{self, DropDef, RecipeKind, BIOME_TAGS};
use crate::painter::{quadruped_guides, PixelPainter};
use crate::project::{identifier, Addon, AddonMeta, Part, PartDef};
use crate::templates;
use crate::widgets::*;
use egui::{vec2, Color32, FontId, Layout, RichText, ScrollArea, TextEdit, Ui};
use serde_json::Value;

/// Minecraft items offered in the item pickers.
const VANILLA: &[&str] = &[
    // Materials
    "stick",
    "diamond",
    "emerald",
    "iron_ingot",
    "gold_ingot",
    "copper_ingot",
    "netherite_ingot",
    "netherite_scrap",
    "iron_nugget",
    "gold_nugget",
    "coal",
    "charcoal",
    "redstone",
    "lapis_lazuli",
    "quartz",
    "amethyst_shard",
    "glowstone_dust",
    "gunpowder",
    "flint",
    "clay_ball",
    "brick",
    "string",
    "leather",
    "feather",
    "bone",
    "bone_meal",
    "rotten_flesh",
    "spider_eye",
    "slime_ball",
    "ender_pearl",
    "ender_eye",
    "blaze_rod",
    "blaze_powder",
    "breeze_rod",
    "ghast_tear",
    "magma_cream",
    "nether_star",
    "prismarine_shard",
    "prismarine_crystals",
    "phantom_membrane",
    "shulker_shell",
    "heart_of_the_sea",
    "nautilus_shell",
    "echo_shard",
    "honeycomb",
    "ink_sac",
    "glow_ink_sac",
    "paper",
    "book",
    "sugar",
    "wheat",
    "egg",
    "experience_bottle",
    "totem_of_undying",
    "heavy_core",
    "wind_charge",
    // Food
    "apple",
    "golden_apple",
    "bread",
    "carrot",
    "golden_carrot",
    "potato",
    "baked_potato",
    "beef",
    "cooked_beef",
    "porkchop",
    "cooked_porkchop",
    "chicken",
    "cooked_chicken",
    "cod",
    "cooked_cod",
    "melon_slice",
    "sweet_berries",
    "cookie",
    "pumpkin_pie",
    "honey_bottle",
    // Tools and containers
    "bowl",
    "glass_bottle",
    "bucket",
    "water_bucket",
    "arrow",
    "bow",
    "crossbow",
    "trident",
    "mace",
    "shears",
    "flint_and_steel",
    "snowball",
    "fishing_rod",
    "compass",
    "clock",
    "saddle",
    "lead",
    "name_tag",
    "wooden_sword",
    "stone_sword",
    "iron_sword",
    "golden_sword",
    "diamond_sword",
    "netherite_sword",
    "iron_pickaxe",
    "diamond_pickaxe",
    "netherite_pickaxe",
    "iron_helmet",
    "diamond_helmet",
    "diamond_chestplate",
    // Blocks
    "oak_log",
    "oak_planks",
    "cobblestone",
    "stone",
    "glass",
    "sand",
    "gravel",
    "obsidian",
    "iron_block",
    "gold_block",
    "diamond_block",
    "emerald_block",
    "redstone_block",
    "tnt",
    "torch",
    "crafting_table",
    "furnace",
    "chest",
    "wool",
    "ice",
    "oak_leaves",
];

pub enum EditorAction {
    None,
    Save,
    Close,
    Delete,
    Detach,
    OpenBlockbench(std::path::PathBuf),
}

pub struct PartEditor {
    pub slug: String,
    /// None while the part is new and not saved yet.
    pub old_id: Option<String>,
    pub draft: PartDef,
    pub saved: PartDef,
    pub id_edited: bool,
    pub painters: Vec<(String, PixelPainter)>,
    pub right_tab: usize,
    pub json_file: usize,
    pub geo_bones: Vec<String>,
    pub geo_size: [u32; 2],
    pub preview_yaw: f32,
    pub preview_pitch: f32,
    pub preview_zoom: f32,
    pub error: Option<String>,
    /// The texture library is showing in place of the canvas.
    pub library_open: bool,
    library: Vec<(String, egui::TextureHandle, art::Pixels)>,
    /// The pictures the user imported, and the library version they were loaded at.
    yours: Vec<(String, egui::TextureHandle, art::Pixels, std::path::PathBuf)>,
    yours_gen: Option<u64>,
    /// Minecraft's item pictures from this PC, loaded when the library first opens.
    game_pics: Option<Vec<(String, egui::TextureHandle, std::path::PathBuf)>>,
    library_search: String,
}

fn placeholder(def: &PartDef, label: &str) -> art::Pixels {
    match def {
        PartDef::Item(x) if label == "Worn" => templates::armor_layer(x),
        PartDef::Item(x) => templates::icon(x),
        PartDef::Block(x) if x.look.is_empty() => art::block_placeholder(&format!("{}{}", x.id, label)),
        PartDef::Block(x) => crate::picker::block_face(&x.look, &x.id, label),
        PartDef::Entity(x) => art::entity_placeholder(&x.egg_base, &x.egg_spots),
        PartDef::Recipe(_) => art::Pixels::new(16, 16),
    }
}

impl PartEditor {
    pub fn new(addon: &Addon, def: PartDef, is_new: bool) -> Self {
        let mut e = Self {
            slug: addon.slug.clone(),
            old_id: (!is_new).then(|| def.id().to_string()),
            saved: def.clone(),
            draft: def,
            id_edited: !is_new,
            painters: vec![],
            right_tab: 0,
            json_file: 0,
            geo_bones: vec![],
            geo_size: [64, 64],
            preview_yaw: 0.65,
            preview_pitch: 0.42,
            preview_zoom: 1.0,
            error: None,
            library_open: false,
            library: vec![],
            yours: vec![],
            yours_gen: None,
            game_pics: None,
            library_search: String::new(),
        };
        if let PartDef::Entity(x) = &e.draft {
            if x.model == "custom" {
                if let Some((bones, size)) = find_geometry(addon, &x.geometry) {
                    e.geo_bones = bones;
                    e.geo_size = size;
                }
            }
        }
        e.sync_painters(addon);
        e
    }

    pub fn is_new(&self) -> bool {
        self.old_id.is_none()
    }

    pub fn dirty(&self) -> bool {
        self.draft != self.saved || self.painters.iter().any(|(_, p)| p.dirty)
    }

    /// Keeps one painter per texture the part needs (blocks can have 1 or 3).
    pub fn sync_painters(&mut self, addon: &Addon) {
        let wanted = addon.textures_of(&self.draft);
        let saved_paths = addon.textures_of(&self.saved);
        let mut next = vec![];
        for (label, _) in &wanted {
            if let Some(i) = self.painters.iter().position(|(l, _)| l == label) {
                next.push(self.painters.remove(i));
                continue;
            }
            // Load the saved file for this label if there is one.
            let keep_imported_model_texture = matches!(&self.draft, PartDef::Entity(x) if x.model == "custom");
            let from_file = if self.is_new() && !keep_imported_model_texture {
                None
            } else {
                saved_paths.iter().find(|(l, _)| l == label).and_then(|(_, p)| std::fs::read(p).ok()).and_then(|b| PixelPainter::from_png(&b))
            };
            // A texture that still points at the game's picture opens with that picture, as its
            // tile on the Select item screen showed.
            let from_game = || {
                crate::project::game_ref(&self.draft, label)
                    .and_then(|rel| crate::gameart::resolve(&rel))
                    .and_then(|p| std::fs::read(p).ok())
                    .and_then(|b| PixelPainter::from_png(&b))
            };
            let mut painter = from_game().or(from_file).unwrap_or_else(|| PixelPainter::new(placeholder(&self.draft, label)));
            if let PartDef::Entity(_) = &self.draft {
                let [w, h] = self.geo_size;
                painter.resize(w as usize, h as usize);
            }
            next.push((label.clone(), painter));
        }
        self.painters = next;
        if self.right_tab > self.painters.len() {
            self.right_tab = 0;
        }
    }

    /// The files this part becomes, as JSON, for the preview.
    pub fn preview_files(&self, ns: &str) -> Vec<(String, Result<Value, String>)> {
        let mut out = vec![];
        let id = if self.draft.id().is_empty() { identifier(&self.draft.display_name()) } else { identifier(self.draft.id()) };
        let mut def = self.draft.clone();
        *def.id_mut() = id.clone();
        let main = match &def {
            PartDef::Item(_) => format!("BP/items/{id}.json"),
            PartDef::Block(_) => format!("BP/blocks/{id}.json"),
            PartDef::Entity(_) => format!("BP/entities/{id}.json"),
            PartDef::Recipe(_) => format!("BP/recipes/{id}.json"),
        };
        out.push((main, def.json(ns)));
        match &def {
            PartDef::Block(b) => {
                if let Some(l) = content::block_loot_json(b) {
                    out.push((format!("BP/loot_tables/blocks/{id}.json"), Ok(l)));
                }
            }
            PartDef::Entity(e) => {
                out.push((format!("RP/entity/{id}.entity.json"), Ok(content::entity_client_json(ns, e))));
                if e.drops.iter().any(|d| !d.item.trim().is_empty()) {
                    out.push((format!("BP/loot_tables/entities/{id}.json"), Ok(content::loot_table(&e.drops))));
                }
                if e.spawn.enabled {
                    out.push((format!("BP/spawn_rules/{id}.json"), Ok(content::spawn_rules_json(ns, e))));
                }
                if e.model != "custom" {
                    out.push((format!("RP/models/entity/{ns}_{id}.geo.json"), Ok(content::entity_geometry_json(ns, e))));
                }
            }
            _ => {}
        }
        out
    }

    pub fn ui(&mut self, ui: &mut Ui, addon: &Addon) -> EditorAction {
        let mut action = EditorAction::None;
        let ns = addon.meta.namespace.clone();
        let own = addon.meta.own_ids();
        let full_w = ui.available_width();
        let left_w = (full_w * 0.5).clamp(380.0, 620.0);
        let height = ui.available_height() - 58.0;
        let before = self.draft.clone();

        ui.horizontal_top(|ui| {
            // ---------------- form
            ui.allocate_ui_with_layout(vec2(left_w, height), Layout::top_down(egui::Align::Min), |ui| {
                ScrollArea::vertical().id_salt("form").auto_shrink([false, false]).max_height(height).show(ui, |ui| {
                    ui.set_width(left_w - 14.0);
                    self.form(ui, addon, &ns, &own);
                    ui.add_space(20.0);
                });
            });
            ui.add_space(14.0);
            // ---------------- textures and JSON
            ui.allocate_ui_with_layout(vec2(ui.available_width(), height), Layout::top_down(egui::Align::Min), |ui| {
                let custom_model = matches!(&self.draft, PartDef::Entity(x) if x.model == "custom");
                ui.horizontal_wrapped(|ui| {
                    for i in 0..self.painters.len() {
                        let label = self.painters[i].0.clone();
                        if tab(ui, &label, self.right_tab == i) {
                            self.right_tab = i;
                        }
                    }
                    if tab(ui, "JSON", self.right_tab == self.painters.len()) {
                        self.right_tab = self.painters.len();
                    }
                    if custom_model && tab(ui, "3D Preview", self.right_tab == self.painters.len() + 1) {
                        self.right_tab = self.painters.len() + 1;
                    }
                });
                ui.add_space(8.0);
                if self.right_tab < self.painters.len() {
                    let is_quad = matches!(&self.draft, PartDef::Entity(e) if e.model != "custom");
                    let guides = if is_quad { quadruped_guides() } else { vec![] };
                    let has_library = matches!(self.draft, PartDef::Item(_) | PartDef::Block(_)) && self.painters[self.right_tab].0 != "Worn";
                    ui.horizontal_wrapped(|ui| {
                        if has_library
                            && button(ui, if self.library_open { Look::Filled } else { Look::Outline }, Some(Icon::Grid), "Library", 0.0, 32.0)
                                .on_hover_text("Start from one of the drawn textures")
                                .clicked()
                        {
                            self.library_open = !self.library_open;
                        }
                        if button(ui, Look::Ghost, Some(Icon::Import), "Import png", 0.0, 32.0).clicked() {
                            if let Some(path) = rfd::FileDialog::new().add_filter("Pictures", &["png"]).pick_file() {
                                let bytes = std::fs::read(&path).unwrap_or_default();
                                match art::Pixels::from_png(&bytes) {
                                    Some(px) => {
                                        self.painters[self.right_tab].1.replace_with(px);
                                        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                                        library_add(&name, &bytes);
                                    }
                                    None => self.error = Some("That picture can't be read. Pick a .png file.".into()),
                                }
                            }
                        }
                        if button(ui, Look::Ghost, None, "Reset", 0.0, 32.0).on_hover_text("Go back to the starting picture").clicked() {
                            let label = self.painters[self.right_tab].0.clone();
                            // Back to the game's own picture, when the part still points at it.
                            let game = crate::project::game_ref(&self.draft, &label)
                                .and_then(|rel| crate::gameart::resolve(&rel))
                                .and_then(|p| std::fs::read(p).ok())
                                .and_then(|b| art::Pixels::from_png(&b));
                            if let Some(px) = game {
                                let painter = &mut self.painters[self.right_tab].1;
                                painter.replace_with(px);
                                painter.mark_saved();
                            } else {
                                let mut px = placeholder(&self.draft, &label);
                                if let PartDef::Entity(_) = &self.draft {
                                    let [w, h] = self.geo_size;
                                    let mut p = PixelPainter::new(px);
                                    p.resize(w as usize, h as usize);
                                    px = p.px;
                                }
                                self.painters[self.right_tab].1.replace_with(px);
                            }
                        }
                        if matches!(self.draft, PartDef::Item(_) | PartDef::Block(_)) && self.painters[self.right_tab].0 != "Worn" {
                            let p = &mut self.painters[self.right_tab].1;
                            let mut size = p.px.w;
                            egui::ComboBox::from_id_salt("tex_size").selected_text(format!("{size}×{size}")).width(84.0).show_ui(ui, |ui| {
                                for s in [16, 32, 64] {
                                    ui.selectable_value(&mut size, s, format!("{s}×{s}"));
                                }
                            });
                            if size != p.px.w {
                                p.resize(size, size);
                            }
                        }
                    });
                    ui.add_space(6.0);
                    let tab_i = self.right_tab;
                    if self.library_open && has_library {
                        if let Some(px) = self.library_ui(ui) {
                            self.painters[tab_i].1.replace_with(px);
                            self.library_open = false;
                        }
                    } else {
                        self.painters[tab_i].1.ui(ui, &guides);
                    }
                } else if custom_model && self.right_tab == self.painters.len() + 1 {
                    if let PartDef::Entity(entity) = &self.draft {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Drag to turn the model, scroll to zoom, double-click to reset.").size(12.5).color(MUTED));
                            if let Some(path) = find_geometry_path(addon, &entity.geometry) {
                                if button(ui, Look::Outline, Some(Icon::Open), "Edit in Blockbench", 0.0, 34.0)
                                    .on_hover_text("Open the model in the Blockbench editor inside Fire Maker.")
                                    .clicked()
                                {
                                    action = EditorAction::OpenBlockbench(path);
                                }
                            } else {
                                ui.label(RichText::new("Geometry file not found in this add-on.").size(12.5).color(DANGER));
                            }
                        });
                        let skin = self.painters.first().map(|(_, p)| &p.px);
                        let mut view = crate::geo::View { yaw: self.preview_yaw, pitch: self.preview_pitch, zoom: self.preview_zoom };
                        draw_model_preview(ui, addon, &entity.geometry, &entity.motion, skin, &mut view);
                        (self.preview_yaw, self.preview_pitch, self.preview_zoom) = (view.yaw, view.pitch, view.zoom);
                    }
                } else {
                    let files = self.preview_files(&ns);
                    if self.json_file >= files.len() {
                        self.json_file = 0;
                    }
                    if files.len() > 1 {
                        egui::ComboBox::from_id_salt("json_file").selected_text(&files[self.json_file].0).width(ui.available_width() - 10.0).show_ui(
                            ui,
                            |ui| {
                                for (i, (name, _)) in files.iter().enumerate() {
                                    ui.selectable_value(&mut self.json_file, i, name);
                                }
                            },
                        );
                    } else {
                        ui.label(RichText::new(&files[0].0).font(FontId::monospace(12.5)).color(MUTED));
                    }
                    ui.add_space(6.0);
                    match &files[self.json_file].1 {
                        Ok(v) => {
                            let mut text = serde_json::to_string_pretty(v).unwrap_or_default();
                            ScrollArea::both().id_salt("json_prev").auto_shrink([false, false]).show(ui, |ui| {
                                code_editor(ui, &mut text, Lang::Json, false, 20);
                            });
                        }
                        Err(e) => {
                            ui.label(RichText::new(e).color(DANGER));
                        }
                    }
                }
            });
        });

        let look = |d: &PartDef| match d {
            PartDef::Item(x) => format!("{}/{}/{}/{}", x.template, x.tier, x.armor_slot, x.color),
            _ => String::new(),
        };
        if self.is_new() && (before.id() != self.draft.id() || look(&before) != look(&self.draft)) && !self.painters.iter().any(|(_, p)| p.dirty) {
            // Nothing painted yet: make the placeholder fit the new name.
            self.painters.clear();
            self.sync_painters(addon);
        }
        if self.draft != before {
            // Block texture count or entity model changed: update painters.
            let need = addon.textures_of(&self.draft).len();
            if need != self.painters.len() || matches!((&before, &self.draft), (PartDef::Entity(a), PartDef::Entity(b)) if a.model != b.model) {
                self.sync_painters(addon);
            }
        }

        // ---------------- bottom bar
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let dirty = self.dirty();
            let label = if self.is_new() { "Create" } else { "Save" };
            if button(ui, Look::Filled, Some(Icon::Save), label, 120.0, 40.0).clicked() {
                action = EditorAction::Save;
            }
            if !self.is_new() && dirty && button(ui, Look::Ghost, None, "Undo changes", 0.0, 40.0).clicked() {
                let saved = self.saved.clone();
                *self = PartEditor::new(addon, saved, false);
            }
            if button(ui, Look::Ghost, None, if self.is_new() { "Cancel" } else { "Close" }, 90.0, 40.0).clicked() {
                action = EditorAction::Close;
            }
            if let Some(e) = &self.error {
                ui.label(RichText::new(e).color(DANGER));
            } else if dirty || self.is_new() {
                ui.label(RichText::new("Not saved yet").color(accent()));
            } else {
                ui.label(RichText::new("Saved").color(MUTED));
            }
            if !self.is_new() {
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    if button(ui, Look::Danger, Some(Icon::Trash), "Delete", 0.0, 40.0).clicked() {
                        action = EditorAction::Delete;
                    }
                    if button(ui, Look::Ghost, Some(Icon::Code), "Edit as files", 0.0, 40.0)
                        .on_hover_text("Stop using this form. The files stay and you edit them by hand in the Files view.")
                        .clicked()
                    {
                        action = EditorAction::Detach;
                    }
                });
            }
        });
        let save_key = ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S));
        if save_key {
            action = EditorAction::Save;
        }
        action
    }

    fn name_id(&mut self, ui: &mut Ui, ns: &str, hint: &str) {
        let is_new = self.is_new();
        let id_edited = self.id_edited;
        let (name, id) = match &mut self.draft {
            PartDef::Item(x) => (&mut x.display_name, &mut x.id),
            PartDef::Block(x) => (&mut x.display_name, &mut x.id),
            PartDef::Entity(x) => (&mut x.display_name, &mut x.id),
            PartDef::Recipe(x) => (&mut x.result, &mut x.id),
        };
        let before = name.clone();
        field_row(ui, "Name", |ui| {
            let r = ui.add(TextEdit::singleline(name).hint_text(hint).desired_width(f32::INFINITY));
            if is_new && ui.memory(|m| m.focused().is_none()) && name.is_empty() {
                r.request_focus();
            }
        });
        if is_new && !id_edited && before != *name {
            *id = identifier(name);
        }
        let before_id = id.clone();
        let shown = if id.trim().is_empty() { "your_id".to_string() } else { identifier(id) };
        field_row(ui, "Id", |ui| {
            ui.add(TextEdit::singleline(id).hint_text(identifier(hint)).desired_width(f32::INFINITY));
        });
        ui.label(RichText::new(format!("In game: {ns}:{shown}")).size(12.0).color(MUTED));
        if before_id != *id {
            self.id_edited = true;
        }
    }

    /// The texture library: every drawn texture, to start from. Returns the picked one.
    fn library_ui(&mut self, ui: &mut Ui) -> Option<art::Pixels> {
        let ctx = ui.ctx().clone();
        if self.library.is_empty() {
            let mut all = templates::library();
            for look in ["log", "glass", "leaves", "ice", "ore", "glowing"] {
                all.push((format!("{look} block side"), crate::picker::block_face(look, look, "Sides")));
                if look == "log" {
                    all.push(("log block top".into(), crate::picker::block_face(look, look, "Top")));
                }
            }
            all.push(("grass block top".into(), art::grass_top()));
            all.push(("grass block side".into(), art::grass_side()));
            self.library = all.into_iter().enumerate().map(|(i, (name, px))| (name, crate::gameart::texture(&ctx, &format!("lib{i}"), &px), px)).collect();
        }
        // Your pictures: reloaded when the library folder changed.
        let (dir, gen, game) = {
            let st = crate::gameart::store();
            (st.library.clone(), st.library_gen, st.game.clone())
        };
        if self.yours_gen != Some(gen) {
            self.yours = crate::gameart::library_pictures(&dir)
                .into_iter()
                .filter_map(|(name, p)| {
                    let px = std::fs::read(&p).ok().and_then(|b| art::Pixels::from_png(&b))?;
                    let tex = crate::gameart::texture(&ctx, &format!("yours:{}:{gen}", p.display()), &px);
                    Some((name, tex, px, p))
                })
                .collect();
            self.yours_gen = Some(gen);
        }
        if self.game_pics.is_none() {
            self.game_pics = Some(
                game.map(|g| {
                    g.item_pictures()
                        .into_iter()
                        .filter_map(|(name, p)| {
                            let px = std::fs::read(&p).ok().and_then(|b| art::Pixels::from_png(&b))?;
                            Some((name.replace('_', " "), crate::gameart::texture(&ctx, &format!("game:{}", p.display()), &px), p))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            );
        }
        ui.add(TextEdit::singleline(&mut self.library_search).hint_text("Search, like diamond or sword").desired_width(f32::INFINITY));
        let q = self.library_search.trim().to_lowercase();
        let fits = |n: &str| q.is_empty() || n.to_lowercase().contains(&q);
        let mut picked = None;
        let mut remove = None;
        let tile = |ui: &mut Ui, tex: egui::TextureId, name: &str| -> egui::Response {
            let (r, resp) = ui.allocate_exact_size(vec2(64.0, 64.0), egui::Sense::click());
            ui.painter().rect_filled(r, 8.0, if resp.hovered() { Color32::from_gray(60) } else { Color32::from_rgb(34, 37, 46) });
            ui.painter().image(tex, r.shrink(8.0), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            resp.on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand)
        };
        let heading = |ui: &mut Ui, t: String| {
            ui.add_space(4.0);
            ui.label(RichText::new(t).color(TEXT).strong());
        };
        ScrollArea::vertical().id_salt("library").max_height(ui.available_height() - 60.0).show(ui, |ui| {
            heading(ui, format!("Your pictures ({})", self.yours.len()));
            if self.yours.is_empty() {
                ui.label(RichText::new("Pictures you import with Import png, or drop on the window, are kept here.").size(12.5).color(MUTED));
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for (name, tex, px, path) in &self.yours {
                    if !fits(name) {
                        continue;
                    }
                    let r = tile(ui, tex.id(), name);
                    if r.clicked() {
                        picked = Some(px.clone());
                    }
                    r.context_menu(|ui| {
                        if ui.button("Remove from library").clicked() {
                            remove = Some(path.clone());
                            ui.close();
                        }
                    });
                }
            });
            let game = self.game_pics.as_deref().unwrap_or_default();
            if !game.is_empty() {
                heading(ui, format!("Minecraft, from this PC ({})", game.len()));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    for (name, tex, path) in game {
                        if fits(name) && tile(ui, tex.id(), name).clicked() {
                            picked = std::fs::read(path).ok().and_then(|b| art::Pixels::from_png(&b));
                        }
                    }
                });
            }
            heading(ui, format!("Drawn by the app ({})", self.library.len()));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for (name, tex, px) in &self.library {
                    if fits(name) && tile(ui, tex.id(), name).clicked() {
                        picked = Some(px.clone());
                    }
                }
            });
        });
        if let Some(p) = remove {
            let _ = std::fs::remove_file(p);
            crate::gameart::store().library_gen += 1;
        }
        picked
    }

    /// The item editor, laid out as cards like the phone app's Create Weapon screen.
    fn item_form(&mut self, ui: &mut Ui, ns: &str, own: &[String]) {
        let PartDef::Item(peek) = &self.draft else { return };
        if peek.uses_script() {
            egui::Frame::NONE.fill(Color32::from_rgb(22, 26, 58)).corner_radius(14).stroke(egui::Stroke::new(1.0, Color32::from_rgb(52, 60, 140))).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Note").size(15.0).strong().color(Color32::from_rgb(120, 130, 255)));
                ui.label(RichText::new("• This item uses a script, so scripts are turned on for the add-on when you save. Keep the Script API module in the exported add-on.").color(TEXT));
                ui.label(RichText::new("• If the effect doesn't work in game, check that your world allows scripts (Beta APIs aren't needed).").color(TEXT));
            });
            ui.add_space(10.0);
        }
        if let Some(tp) = templates::find(&peek.template) {
            let tier = templates::tiers_of(tp).iter().find(|t| t.key == peek.tier).map(|t| format!("{} ", t.name)).unwrap_or_default();
            ui.label(RichText::new(format!("Started from the {tier}{} template. Change anything below.", tp.name.to_lowercase())).size(12.5).color(MUTED));
            ui.add_space(4.0);
        }

        // General: name, id and the /give command.
        let full = {
            let PartDef::Item(x) = &self.draft else { return };
            let id = if x.id.trim().is_empty() { identifier(&x.display_name) } else { identifier(&x.id) };
            format!("{ns}:{}", if id.is_empty() { "your_id".into() } else { id })
        };
        card(ui, "General", "", None, |ui| {
            self.name_id(ui, ns, "Ruby Sword");
            card_row(ui, "Command", |ui| {
                let cmd = format!("/give @s {full}");
                ui.label(RichText::new(&cmd).font(FontId::monospace(13.5)).color(accent()));
                if ui.small_button("Copy").on_hover_text("Copy the command, then paste it in Minecraft's chat").clicked() {
                    ui.ctx().copy_text(cmd);
                }
            });
            let PartDef::Item(x) = &mut self.draft else { return };
            card_row(ui, "Category", |ui| category(ui, "icat", &mut x.category, &["items", "equipment", "construction", "nature"]));
            card_row(ui, "Group", |ui| choice(ui, "igroup", &mut x.group, &content::ITEM_GROUPS));
            card_row(ui, "Max stack", |ui| {
                if x.durability > 0 {
                    ui.label(RichText::new("1, because it has durability").color(MUTED));
                } else {
                    stepper(ui, &mut x.max_stack, 1.0, 1.0, 64.0);
                }
            });
        });
        let PartDef::Item(x) = &mut self.draft else { return };

        // Simple on/off cards.
        let flag = |ui: &mut Ui, title: &str, tip: &str, v: &mut bool| {
            card(ui, title, tip, Some(v), |_| {});
        };

        let mut on = !x.hit_effect.is_empty();
        if card(ui, "Effects", "Gives an effect to the mob or player you hit. Uses a script.", Some(&mut on), |ui| {
            card_row(ui, "Effect", |ui| choice(ui, "hit_eff", &mut x.hit_effect, &content::EFFECTS));
            card_row(ui, "Seconds", |ui| {
                stepper(ui, &mut x.hit_seconds, 1.0, 1.0, 600.0);
            });
            card_row(ui, "Level", |ui| {
                stepper(ui, &mut x.hit_level, 1.0, 1.0, 10.0);
            });
        }) {
            x.hit_effect = if on { "poison".into() } else { String::new() };
        }

        let mut on = x.durability > 0;
        if card(ui, "Durability", "How many uses before it breaks.", Some(&mut on), |ui| {
            card_row(ui, "Durability", |ui| {
                stepper(ui, &mut x.durability, 10.0, 1.0, 10000.0);
            });
        }) {
            x.durability = if on { 250 } else { 0 };
        }

        flag(ui, "Hand equipped", "Held like a tool or sword.", &mut x.hand_equipped);

        let mut on = !x.tool.is_empty();
        if card(ui, "Tool", "Mines some blocks faster.", Some(&mut on), |ui| {
            card_row(ui, "Mines", |ui| {
                choice(
                    ui,
                    "tool",
                    &mut x.tool,
                    &[
                        ("pickaxe", "Stone and ores (pickaxe)"),
                        ("axe", "Wood (axe)"),
                        ("shovel", "Dirt and sand (shovel)"),
                        ("hoe", "Crops and leaves (hoe)"),
                        ("paxel", "Pickaxe, axe and shovel"),
                        ("sword", "Webs (sword)"),
                        ("shears", "Webs, leaves, wool (shears)"),
                    ],
                );
            });
            if x.tool != "sword" && x.tool != "shears" {
                card_row(ui, "Mining speed", |ui| {
                    stepper(ui, &mut x.dig_speed, 0.5, 1.0, 50.0);
                });
                card_row(ui, "Mining tier", |ui| {
                    choice(
                        ui,
                        "tier",
                        &mut x.tier,
                        &[
                            ("", "None"),
                            ("wood", "Wood"),
                            ("stone", "Stone"),
                            ("iron", "Iron"),
                            ("gold", "Gold"),
                            ("diamond", "Diamond"),
                            ("netherite", "Netherite"),
                            ("custom", "Netherite (custom material)"),
                        ],
                    );
                });
                if x.tier == "custom" {
                    card_row(ui, "Material colour", |ui| {
                        color_hex(ui, &mut x.color);
                        ui.label(RichText::new("for the drawn texture").size(12.0).color(MUTED));
                    });
                }
            }
        }) {
            x.tool = if on { "pickaxe".into() } else { String::new() };
        }

        let mut on = !x.use_effect.is_empty();
        if card(ui, "On use", "Gives you an effect when you use the item. Uses a script.", Some(&mut on), |ui| {
            card_row(ui, "Effect", |ui| choice(ui, "use_eff", &mut x.use_effect, &content::EFFECTS));
            card_row(ui, "Seconds", |ui| {
                stepper(ui, &mut x.use_seconds, 1.0, 1.0, 600.0);
            });
            card_row(ui, "Level", |ui| {
                stepper(ui, &mut x.use_level, 1.0, 1.0, 10.0);
            });
        }) {
            x.use_effect = if on { "speed".into() } else { String::new() };
        }

        let mut on = !x.repair_item.is_empty();
        if card(ui, "Repairable items", "The item that repairs it in an anvil.", Some(&mut on), |ui| {
            card_row(ui, "Repaired with", |ui| item_field(ui, "repair", &mut x.repair_item, own));
        }) {
            x.repair_item = if on { "minecraft:iron_ingot".into() } else { String::new() };
        }

        let mut on = !x.ability.is_empty();
        if card(ui, "Special attack", "A mace smash or a spear lunge. Uses a script.", Some(&mut on), |ui| {
            card_row(ui, "Attack", |ui| {
                choice(ui, "ability", &mut x.ability, &[("smash", "Smash when falling (mace)"), ("lunge", "Lunge forward when used (spear)")])
            });
        }) {
            x.ability = if on { "smash".into() } else { String::new() };
        }

        let mut on = !x.block_placer.is_empty();
        if card(ui, "Block placer", "Using the item places this block.", Some(&mut on), |ui| {
            card_row(ui, "Block", |ui| item_field(ui, "bplace", &mut x.block_placer, own));
        }) {
            x.block_placer = if on { "minecraft:stone".into() } else { String::new() };
        }

        let mut on = !x.entity_placer.is_empty();
        if card(ui, "Entity placer", "Using the item spawns this mob, like a spawn egg.", Some(&mut on), |ui| {
            card_row(ui, "Entity", |ui| {
                ui.add(TextEdit::singleline(&mut x.entity_placer).hint_text("minecraft:pig or your mob's id").desired_width(220.0));
            });
        }) {
            x.entity_placer = if on { "minecraft:pig".into() } else { String::new() };
        }

        let mut on = x.cooldown > 0.0;
        if card(ui, "Cooldown", "Seconds before it can be used again.", Some(&mut on), |ui| {
            card_row(ui, "Cooldown", |ui| {
                stepper(ui, &mut x.cooldown, 0.1, 0.1, 60.0);
            });
        }) {
            x.cooldown = if on { 0.5 } else { 0.0 };
        }

        flag(ui, "Glint", "The enchanted shine.", &mut x.glint);
        let mut can_destroy = !x.weapon;
        if card(ui, "Can destroy in creative", "Turn off for weapons, so a creative hit doesn't break blocks.", Some(&mut can_destroy), |_| {}) {
            x.weapon = !can_destroy;
        }

        let mut on = x.damage > 0;
        if card(ui, "Damage", "Attack damage.", Some(&mut on), |ui| {
            card_row(ui, "Damage", |ui| {
                stepper(ui, &mut x.damage, 1.0, 1.0, 200.0);
            });
        }) {
            x.damage = if on { 4 } else { 0 };
        }

        let mut on = !x.enchant_slot.is_empty();
        if card(ui, "Enchantable", "Which enchantments it takes, and how good they are.", Some(&mut on), |ui| {
            card_row(ui, "Slot", |ui| {
                choice(
                    ui,
                    "ench",
                    &mut x.enchant_slot,
                    &[
                        ("sword", "Sword"),
                        ("axe", "Axe"),
                        ("pickaxe", "Pickaxe"),
                        ("shovel", "Shovel"),
                        ("hoe", "Hoe"),
                        ("bow", "Bow"),
                        ("crossbow", "Crossbow"),
                        ("shears", "Shears"),
                        ("fishing_rod", "Fishing rod"),
                        ("armor_head", "Helmet"),
                        ("armor_torso", "Chestplate"),
                        ("armor_legs", "Leggings"),
                        ("armor_feet", "Boots"),
                        ("all", "All"),
                    ],
                );
            });
            card_row(ui, "Value", |ui| {
                stepper(ui, &mut x.enchant_value, 1.0, 1.0, 50.0);
            });
        }) {
            x.enchant_slot = if on { "sword".into() } else { String::new() };
        }

        let mut on = !x.armor_slot.is_empty();
        if card(ui, "Armor", "Worn as armor. The Worn texture on the right is how it looks on the player.", Some(&mut on), |ui| {
            card_row(ui, "Worn on", |ui| choice(ui, "armor", &mut x.armor_slot, &[("head", "Head"), ("chest", "Body"), ("legs", "Legs"), ("feet", "Feet")]));
            card_row(ui, "Armor points", |ui| {
                stepper(ui, &mut x.protection, 1.0, 0.0, 20.0);
            });
        }) {
            if on {
                x.armor_slot = "chest".into();
                x.protection = 5;
            } else {
                x.armor_slot = String::new();
            }
        }

        let mut on = !x.shooter.is_empty();
        if card(ui, "Shooter", "Shoots arrows like a bow or crossbow.", Some(&mut on), |ui| {
            card_row(ui, "Shoots like", |ui| choice(ui, "shoot", &mut x.shooter, &[("bow", "A bow"), ("crossbow", "A crossbow")]));
            card_row(ui, "Ammo", |ui| item_field(ui, "ammo", &mut x.ammo, own));
        }) {
            x.shooter = if on { "bow".into() } else { String::new() };
        }

        let mut on = !x.throws.is_empty();
        if card(ui, "Throwable", "Thrown when used, like a snowball.", Some(&mut on), |ui| {
            card_row(ui, "Throws", |ui| {
                choice(
                    ui,
                    "throws",
                    &mut x.throws,
                    &[
                        ("minecraft:snowball", "Snowball"),
                        ("minecraft:egg", "Egg"),
                        ("minecraft:ender_pearl", "Ender pearl"),
                        ("minecraft:xp_bottle", "Bottle o' enchanting"),
                        ("minecraft:wind_charge_projectile", "Wind charge"),
                    ],
                );
            });
        }) {
            x.throws = if on { "minecraft:snowball".into() } else { String::new() };
        }

        card(ui, "Food", "Eaten or drunk to fill hunger.", Some(&mut x.food), |ui| {
            card_row(ui, "Drunk, not eaten", |ui| {
                switch(ui, &mut x.drink);
            });
            card_row(ui, "Hunger points", |ui| {
                stepper(ui, &mut x.nutrition, 1.0, 0.0, 20.0);
            });
            card_row(ui, "Saturation", |ui| {
                stepper(ui, &mut x.saturation, 0.1, 0.0, 2.0);
            });
            card_row(ui, "Eat when full", |ui| {
                switch(ui, &mut x.can_always_eat);
            });
            card_row(ui, "Leaves behind", |ui| item_field(ui, "leaves", &mut x.leaves_item, own));
        });

        let mut on = x.fuel > 0.0;
        if card(ui, "Fuel", "Burns in a furnace.", Some(&mut on), |ui| {
            card_row(ui, "Burn seconds", |ui| {
                stepper(ui, &mut x.fuel, 5.0, 1.0, 1000.0);
            });
        }) {
            x.fuel = if on { 80.0 } else { 0.0 };
        }

        flag(ui, "Fire resistant", "Doesn't burn in lava or fire, like netherite.", &mut x.fire_resistant);

        let mut on = !x.rarity.is_empty();
        if card(ui, "Rarity", "The colour of its name.", Some(&mut on), |ui| {
            card_row(ui, "Rarity", |ui| {
                choice(
                    ui,
                    "rarity",
                    &mut x.rarity,
                    &[("common", "Common (white)"), ("uncommon", "Uncommon (yellow)"), ("rare", "Rare (aqua)"), ("epic", "Epic (purple)")],
                )
            });
        }) {
            x.rarity = if on { "rare".into() } else { String::new() };
        }

        flag(ui, "Allow off hand", "Can be held in the off hand.", &mut x.allow_off_hand);

        card(ui, "Tags", "Item tags. The form adds the usual ones by itself.", None, |ui| {
            let mut remove = None;
            ui.horizontal_wrapped(|ui| {
                for (i, t) in x.tags.iter().enumerate() {
                    if ui.button(format!("{t}  ✕")).on_hover_text("Remove").clicked() {
                        remove = Some(i);
                    }
                }
            });
            if let Some(i) = remove {
                x.tags.remove(i);
            }
            let id = ui.make_persistent_id("new_tag");
            let mut text: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut text).hint_text("minecraft:is_sword").desired_width(220.0));
                if button(ui, Look::Outline, Some(Icon::Plus), "Add tag", 0.0, 30.0).clicked() && !text.trim().is_empty() {
                    x.tags.push(text.trim().to_string());
                    text.clear();
                }
            });
            ui.data_mut(|d| d.insert_temp(id, text));
        });

        card(ui, "Crafting", "A crafting table recipe that makes this item.", Some(&mut x.craft), |ui| {
            card_row(ui, "Count", |ui| {
                stepper(ui, &mut x.craft_count, 1.0, 1.0, 64.0);
            });
            ui.vertical_centered(|ui| ui.label(RichText::new("CRAFTING - RECIPE").strong().color(TEXT)));
            x.craft_grid.resize(9, String::new());
            egui::Grid::new("craft_grid").spacing(vec2(6.0, 6.0)).show(ui, |ui| {
                for row in 0..3 {
                    for col in 0..3 {
                        item_field(ui, &format!("craft{row}{col}"), &mut x.craft_grid[row * 3 + col], own);
                    }
                    ui.end_row();
                }
            });
        });

        extra(ui, &mut x.extra, &mut self.error);
    }

    fn form(&mut self, ui: &mut Ui, addon: &Addon, ns: &str, own: &[String]) {
        let part = self.draft.part();
        let hint = match part {
            Part::Item => "Ruby Sword",
            Part::Block => "Ruby Block",
            Part::Entity => "Ruby Golem",
            Part::Recipe => "",
        };
        if part == Part::Item {
            self.item_form(ui, ns, own);
            return;
        }
        if part != Part::Recipe {
            section(ui, "Basics");
            self.name_id(ui, ns, hint);
        }
        match &mut self.draft {
            PartDef::Item(_) => {}
            PartDef::Block(x) => {
                field_row(ui, "Creative tab", |ui| category(ui, "bcat", &mut x.category, &["construction", "nature", "equipment", "items"]));
                section(ui, "Breaking");
                field_row(ui, "Seconds to break", |ui| {
                    ui.add(egui::DragValue::new(&mut x.destroy_time).range(0.0..=50.0).speed(0.1).max_decimals(1));
                });
                field_row(ui, "Blast resistance", |ui| {
                    ui.add(egui::DragValue::new(&mut x.resistance).range(0.0..=1200.0).speed(0.5));
                });
                field_row(ui, "Drops", |ui| {
                    ui.radio_value(&mut x.drops, "itself".to_string(), "Itself");
                    ui.radio_value(&mut x.drops, "item".to_string(), "An item");
                    ui.radio_value(&mut x.drops, "nothing".to_string(), "Nothing");
                });
                if x.drops == "item" {
                    field_row(ui, "Item", |ui| item_field(ui, "bdrop", &mut x.drop_item, own));
                    field_row(ui, "How many", |ui| {
                        ui.add(egui::DragValue::new(&mut x.drop_min).range(1..=64).prefix("from "));
                        ui.add(egui::DragValue::new(&mut x.drop_max).range(1..=64).prefix("to "));
                    });
                }
                section(ui, "Look and light");
                field_row(ui, "Look", |ui| {
                    let label = match x.render.as_str() {
                        "alpha_test" => "See-through holes (leaves)",
                        "blend" => "Glass-like",
                        _ => "Solid",
                    };
                    egui::ComboBox::from_id_salt("render").selected_text(label).show_ui(ui, |ui| {
                        ui.selectable_value(&mut x.render, "opaque".into(), "Solid");
                        ui.selectable_value(&mut x.render, "alpha_test".into(), "See-through holes (leaves)");
                        ui.selectable_value(&mut x.render, "blend".into(), "Glass-like");
                    });
                });
                ui.checkbox(&mut x.top_bottom, "Different top and bottom textures");
                field_row(ui, "Glow", |ui| {
                    ui.add(egui::Slider::new(&mut x.light, 0..=15));
                });
                field_row(ui, "Blocks light", |ui| {
                    ui.add(egui::Slider::new(&mut x.light_dampening, 0..=15));
                });
                field_row(ui, "Slipperiness", |ui| {
                    ui.add(egui::Slider::new(&mut x.friction, 0.0..=0.9).max_decimals(2));
                    ui.label(RichText::new("0.4 is normal, lower is icier").size(12.0).color(MUTED));
                });
                field_row(ui, "Sound", |ui| category(ui, "sound", &mut x.sound, &["stone", "wood", "grass", "gravel", "sand", "glass", "metal", "cloth"]));
                field_row(ui, "Map colour", |ui| {
                    let mut on = !x.map_color.is_empty();
                    if ui.checkbox(&mut on, "").changed() {
                        x.map_color = if on { "#a03030".into() } else { String::new() };
                    }
                    if on {
                        let mut c = art::parse_hex(&x.map_color);
                        let mut rgb = [c[0], c[1], c[2]];
                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                            c = [rgb[0], rgb[1], rgb[2], 255];
                            x.map_color = format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
                        }
                    }
                });
                ui.checkbox(&mut x.flammable, "Catches fire");
                extra(ui, &mut x.extra, &mut self.error);
            }
            PartDef::Entity(x) => {
                section(ui, "Body");
                field_row(ui, "Health", |ui| {
                    ui.add(egui::DragValue::new(&mut x.health).range(1..=1000));
                    ui.label(RichText::new("a player has 20").size(12.0).color(MUTED));
                });
                field_row(ui, "Speed", |ui| {
                    ui.add(egui::Slider::new(&mut x.speed, 0.05..=0.6).max_decimals(2));
                });
                field_row(ui, "Hit box", |ui| {
                    ui.add(egui::DragValue::new(&mut x.width).range(0.1..=8.0).speed(0.05).prefix("width "));
                    ui.add(egui::DragValue::new(&mut x.height).range(0.1..=8.0).speed(0.05).prefix("height "));
                });
                field_row(ui, "Size", |ui| {
                    ui.add(egui::Slider::new(&mut x.scale, 0.2..=5.0).max_decimals(2));
                });
                field_row(ui, "Knockback resistance", |ui| {
                    ui.add(egui::Slider::new(&mut x.knockback_resistance, 0.0..=1.0).max_decimals(2));
                });
                ui.checkbox(&mut x.fire_immune, "Doesn't burn");
                section(ui, "Behaviour");
                ui.checkbox(&mut x.hostile, "Attacks");
                if x.hostile {
                    field_row(ui, "Damage", |ui| {
                        ui.add(egui::DragValue::new(&mut x.damage).range(1..=100));
                    });
                    field_row(ui, "Targets", |ui| {
                        for (fam, label) in [("player", "Players"), ("villager", "Villagers"), ("irongolem", "Iron golems"), ("animal", "Animals")] {
                            let mut on = x.targets.iter().any(|t| t == fam);
                            if ui.checkbox(&mut on, label).changed() {
                                if on {
                                    x.targets.push(fam.into());
                                } else {
                                    x.targets.retain(|t| t != fam);
                                }
                            }
                        }
                    });
                } else {
                    ui.label(RichText::new("It wanders around and runs away when hit.").size(12.5).color(MUTED));
                }
                section(ui, "Spawn egg");
                field_row(ui, "Colours", |ui| {
                    for col in [&mut x.egg_base, &mut x.egg_spots] {
                        let c = art::parse_hex(col);
                        let mut rgb = [c[0], c[1], c[2]];
                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                            *col = format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
                        }
                    }
                });
                section(ui, "Drops when killed");
                let mut remove = None;
                for (i, d) in x.drops.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        item_field(ui, &format!("edrop{i}"), &mut d.item, own);
                        ui.add(egui::DragValue::new(&mut d.min).range(0..=64).prefix("from "));
                        ui.add(egui::DragValue::new(&mut d.max).range(1..=64).prefix("to "));
                        let mut pct = (d.chance * 100.0).round() as u32;
                        if ui.add(egui::DragValue::new(&mut pct).range(1..=100).suffix("%")).changed() {
                            d.chance = pct as f32 / 100.0;
                        }
                        if icon_button(ui, Icon::Trash, 26.0, false, false, "Remove").clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    x.drops.remove(i);
                }
                if button(ui, Look::Outline, Some(Icon::Plus), "Add drop", 0.0, 32.0).clicked() {
                    x.drops.push(DropDef::default());
                }
                section(ui, "Natural spawning");
                ui.checkbox(&mut x.spawn.enabled, "Spawns in the world by itself");
                if x.spawn.enabled {
                    field_row(ui, "Where", |ui| {
                        ui.radio_value(&mut x.spawn.underground, false, "On the surface");
                        ui.radio_value(&mut x.spawn.underground, true, "In caves");
                    });
                    ui.label(RichText::new("Biomes").color(MUTED));
                    egui::Grid::new("biomes").num_columns(4).show(ui, |ui| {
                        for (i, b) in BIOME_TAGS.iter().enumerate() {
                            let mut on = x.spawn.biomes.iter().any(|t| t == b);
                            if ui.checkbox(&mut on, b.replace('_', " ")).changed() {
                                if on {
                                    x.spawn.biomes.push(b.to_string());
                                } else {
                                    x.spawn.biomes.retain(|t| t != b);
                                }
                            }
                            if i % 4 == 3 {
                                ui.end_row();
                            }
                        }
                    });
                    field_row(ui, "How common", |ui| {
                        ui.add(egui::Slider::new(&mut x.spawn.weight, 1..=100));
                    });
                    field_row(ui, "Group size", |ui| {
                        ui.add(egui::DragValue::new(&mut x.spawn.herd_min).range(1..=10).prefix("from "));
                        ui.add(egui::DragValue::new(&mut x.spawn.herd_max).range(1..=10).prefix("to "));
                    });
                }
                section(ui, "Model");
                let mut import = false;
                field_row(ui, "Model", |ui| {
                    ui.radio_value(&mut x.model, "quadruped".to_string(), "Built-in four legs");
                    let custom = x.model == "custom";
                    if ui.radio(custom, "Blockbench model").clicked() && !custom {
                        if x.geometry.is_empty() {
                            import = true;
                        } else {
                            x.model = "custom".into();
                        }
                    }
                });
                if x.model == "custom" {
                    ui.label(RichText::new(format!("Uses {}", x.geometry)).font(FontId::monospace(12.5)).color(TEXT));
                    if !self.geo_bones.is_empty() {
                        ui.label(RichText::new(format!("Bones: {}", self.geo_bones.join(", "))).size(12.0).color(MUTED));
                    }
                }
                if button(ui, Look::Outline, Some(Icon::Import), "Import Blockbench model (.geo.json)", 0.0, 34.0).clicked() {
                    import = true;
                }
                ui.checkbox(&mut x.animate, "Walk and look around with the game's animations")
                    .on_hover_text("Needs bones named leg0, leg1, leg2, leg3 and head, like the built-in model.");
                if import {
                    match import_geometry(addon) {
                        Ok(Some((id, bones, size))) => {
                            x.model = "custom".into();
                            x.geometry = id;
                            x.animate = bones.iter().any(|b| b == "leg0") && bones.iter().any(|b| b == "head");
                            self.geo_bones = bones;
                            self.geo_size = size;
                            for (_, p) in &mut self.painters {
                                p.resize(size[0] as usize, size[1] as usize);
                            }
                            self.error = None;
                        }
                        Ok(None) => {}
                        Err(e) => self.error = Some(e),
                    }
                }
                if x.model != "custom" && self.geo_size != [64, 64] {
                    self.geo_size = [64, 64];
                    for (_, p) in &mut self.painters {
                        p.resize(64, 64);
                    }
                }
                extra(ui, &mut x.extra, &mut self.error);
            }
            PartDef::Recipe(r) => {
                section(ui, "Recipe");
                field_row(ui, "Type", |ui| {
                    egui::ComboBox::from_id_salt("rkind").selected_text(r.kind.label()).show_ui(ui, |ui| {
                        for k in [RecipeKind::Shaped, RecipeKind::Shapeless, RecipeKind::Furnace] {
                            ui.selectable_value(&mut r.kind, k, k.label());
                        }
                    });
                });
                let help = match r.kind {
                    RecipeKind::Shaped => "Fill the crafting grid. Use ids like diamond, stick or your own ones.",
                    RecipeKind::Shapeless => "Put the ingredients anywhere in the grid. Order doesn't matter.",
                    RecipeKind::Furnace => "What you put in the furnace, and what comes out.",
                };
                ui.label(RichText::new(help).size(12.5).color(MUTED));
                ui.add_space(6.0);
                r.grid.resize(9, String::new());
                if r.kind == RecipeKind::Furnace {
                    field_row(ui, "Input", |ui| item_field(ui, "rin", &mut r.grid[0], own));
                } else {
                    egui::Grid::new("rgrid").spacing(vec2(6.0, 6.0)).show(ui, |ui| {
                        for i in 0..9 {
                            item_field(ui, &format!("rg{i}"), &mut r.grid[i], own);
                            if i % 3 == 2 {
                                ui.end_row();
                            }
                        }
                    });
                }
                ui.add_space(8.0);
                field_row(ui, "Makes", |ui| item_field(ui, "rres", &mut r.result, own));
                if r.kind != RecipeKind::Furnace {
                    field_row(ui, "Count", |ui| {
                        ui.add(egui::DragValue::new(&mut r.count).range(1..=64));
                    });
                }
                field_row(ui, "Id", |ui| {
                    ui.add(TextEdit::singleline(&mut r.id).hint_text("made from the result").desired_width(f32::INFINITY));
                });
            }
        }
    }
}

/// The model file with this geometry id. The answer is kept for a moment, because the
/// 3D Preview asks every frame and reading every model file each time is slow.
fn find_geometry_path(addon: &Addon, id: &str) -> Option<std::path::PathBuf> {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex};
    use std::time::{Duration, Instant};
    type Memo = HashMap<(std::path::PathBuf, String), (Instant, Option<std::path::PathBuf>)>;
    static MEMO: LazyLock<Mutex<Memo>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    let key = (addon.rp_dir(), id.to_string());
    if let Some((at, found)) = MEMO.lock().ok().and_then(|m| m.get(&key).cloned()) {
        if at.elapsed() < Duration::from_secs(2) && found.as_ref().is_none_or(|p| p.is_file()) {
            return found;
        }
    }
    let found = scan_geometry_path(addon, id);
    if let Ok(mut m) = MEMO.lock() {
        m.insert(key, (Instant::now(), found.clone()));
    }
    found
}

fn scan_geometry_path(addon: &Addon, id: &str) -> Option<std::path::PathBuf> {
    let dir = addon.rp_dir().join("models");
    for rel in crate::project::list_files(&dir) {
        let path = dir.join(rel);
        if let Ok(text) = std::fs::read_to_string(&path) {
            if content::read_geometry(&crate::project::strip_comments(&text)).is_ok_and(|(gid, _, _)| gid == id) {
                return Some(path);
            }
        }
    }
    None
}

fn find_geometry(addon: &Addon, id: &str) -> Option<(Vec<String>, [u32; 2])> {
    let path = find_geometry_path(addon, id)?;
    let text = std::fs::read_to_string(path).ok()?;
    let (_, bones, size) = content::read_geometry(&crate::project::strip_comments(&text)).ok()?;
    Some((bones, size))
}

/// Replace the current Bedrock geometry with an updated file exported from Blockbench.
/// The existing geometry identifier is retained so the entity's client JSON keeps working.
pub fn replace_model_from_file(
    addon: &Addon,
    entity: &mut crate::content::EntityDef,
    source: &std::path::Path,
    texture_source: Option<&std::path::Path>,
) -> Result<(Vec<String>, [u32; 2]), String> {
    let source_text = std::fs::read_to_string(source).map_err(|e| format!("Could not read model JSON: {e}"))?;
    let (_, bones, size) = content::read_geometry(&crate::project::strip_comments(&source_text))?;
    // The old model is kept in a backup, so a bad import can be undone.
    if let Some(root) = addon.dir.parent().and_then(|p| p.parent()) {
        crate::safety::backup(root, &addon.dir, &addon.slug, "before model replace")?;
    }
    let texture_bytes = if let Some(texture) = texture_source {
        let bytes = std::fs::read(texture).map_err(|e| format!("Could not read model texture: {e}"))?;
        if art::Pixels::from_png(&bytes).is_none() {
            return Err("The model texture must be a PNG image.".into());
        }
        Some(bytes)
    } else {
        None
    };
    let target = find_geometry_path(addon, &entity.geometry).ok_or("Could not find the model file currently used by this entity.")?;
    let mut model = crate::project::parse_json_lenient(&source_text).map_err(|e| format!("The updated model JSON is invalid: {e}"))?;
    let geometry = model["minecraft:geometry"].as_array_mut().and_then(|items| items.first_mut()).ok_or("The updated file has no Bedrock geometry.")?;
    geometry["description"]["identifier"] = serde_json::json!(entity.geometry);
    let encoded = serde_json::to_vec_pretty(&model).map_err(|e| format!("Could not encode model JSON: {e}"))?;

    let texture_dest = addon.rp_dir().join("textures/entity").join(format!("{}_{}.png", addon.meta.namespace, entity.id));
    if texture_bytes.is_some() {
        if let Some(parent) = texture_dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("Could not create entity texture folder: {e}"))?;
        }
    }
    crate::safety::write_atomic(&target, encoded).map_err(|e| format!("Could not replace the model file: {e}"))?;
    if let Some(bytes) = texture_bytes {
        crate::safety::write_atomic(&texture_dest, bytes).map_err(|e| format!("Could not update model texture: {e}"))?;
    }
    entity.model = "custom".into();
    entity.animate = false;
    Ok((bones, size))
}

/// What the 3D Preview keeps between frames.
#[derive(Clone)]
struct PreviewCache {
    path: std::path::PathBuf,
    modified: Option<std::time::SystemTime>,
    model: std::sync::Arc<Result<crate::geo::Model, String>>,
    /// The file itself, to move its bones when the movement plays.
    raw: std::sync::Arc<Option<Value>>,
    drawn_for: u64,
    picture: Option<egui::TextureHandle>,
}

fn pixels_hash(px: Option<&art::Pixels>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if let Some(px) = px {
        (px.w, px.h).hash(&mut h);
        px.data.hash(&mut h);
    }
    h.finish()
}

/// Draws the model in 3D with its texture: drag to turn, scroll to zoom, double-click to reset.
fn draw_model_preview(ui: &mut Ui, addon: &Addon, id: &str, motion: &str, skin: Option<&art::Pixels>, view: &mut crate::geo::View) {
    let Some(path) = find_geometry_path(addon, id) else {
        ui.label(RichText::new("The model geometry file could not be found.").color(DANGER));
        return;
    };
    let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let cache_id = egui::Id::unique(("model_preview", addon.slug.as_str(), id));
    let mut cache: PreviewCache =
        ui.ctx().data(|d| d.get_temp::<PreviewCache>(cache_id)).filter(|c| c.path == path && c.modified == modified).unwrap_or_else(|| {
            let raw = std::fs::read_to_string(&path)
                .map_err(|e| format!("The model file could not be read: {e}"))
                .and_then(|t| crate::project::parse_json_lenient(&t).map_err(|e| format!("The model file isn't valid JSON: {e}")));
            let model = raw.clone().and_then(|v| crate::geo::parse(&v));
            PreviewCache { path: path.clone(), modified, model: std::sync::Arc::new(model), raw: std::sync::Arc::new(raw.ok()), drawn_for: 0, picture: None }
        });
    // A model made from a 3D template can play its built-in movement.
    let play_id = cache_id.with("play");
    let mut playing = ui.ctx().data(|d| d.get_temp::<bool>(play_id)).unwrap_or(false);
    let can_play = crate::model_templates::has_motion(motion);
    if can_play {
        ui.checkbox(&mut playing, "Play its movement (wheels, rotors, walking...), as in the game");
        ui.ctx().data_mut(|d| d.insert_temp(play_id, playing));
    }
    let playing = playing && can_play;
    let time = ui.input(|i| i.time) as f32;
    let posed = if playing {
        let pose = crate::model_templates::motion_pose(motion, time);
        cache.raw.as_ref().as_ref().and_then(|v| crate::geo::parse_posed(v, &|b| pose.get(b).copied()).ok())
    } else {
        None
    };
    let model = cache.model.clone();
    let model = match posed.as_ref().map(Ok).unwrap_or_else(|| model.as_ref().as_ref()) {
        Ok(m) if !m.faces.is_empty() => m,
        Ok(_) => {
            ui.label(RichText::new("This geometry has no cubes to preview.").color(MUTED));
            return;
        }
        Err(e) => {
            ui.label(RichText::new(e).color(DANGER));
            return;
        }
    };

    let view_h = ui.available_height().clamp(280.0, 520.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), view_h), egui::Sense::click_and_drag());
    if response.dragged() {
        let delta = response.drag_delta();
        view.yaw += delta.x * 0.012;
        view.pitch = (view.pitch + delta.y * 0.008).clamp(-1.45, 1.45);
    }
    if response.hovered() {
        let scroll = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta).y);
        if scroll != 0.0 {
            view.zoom = (view.zoom * (1.0 + scroll * 0.0015)).clamp(0.3, 6.0);
        }
    }
    if response.double_clicked() {
        *view = crate::geo::View::default();
    }

    // Draw again only when something changed.
    let ppp = ui.ctx().pixels_per_point();
    let (w, h) = (((rect.width() * ppp) as usize).clamp(64, 1400), ((rect.height() * ppp) as usize).clamp(64, 1000));
    let moving = response.dragged() || playing;
    if playing {
        ui.ctx().request_repaint();
    }
    let key = {
        use std::hash::{Hash, Hasher};
        let mut k = std::collections::hash_map::DefaultHasher::new();
        (view.yaw.to_bits(), view.pitch.to_bits(), view.zoom.to_bits(), w, h, moving).hash(&mut k);
        if playing {
            time.to_bits().hash(&mut k);
        }
        pixels_hash(skin).hash(&mut k);
        k.finish()
    };
    if cache.picture.is_none() || cache.drawn_for != key {
        let opt = crate::geo::Options { ss: if moving { 1 } else { 2 }, floor: true, background: [22, 26, 32, 255], tight: false };
        let px = crate::geo::render(model, skin, w, h, *view, &opt);
        let image = egui::ColorImage::from_rgba_unmultiplied([px.w, px.h], &px.flat());
        match &mut cache.picture {
            Some(t) => t.set(image, egui::TextureOptions::LINEAR),
            None => cache.picture = Some(ui.ctx().load_texture("model_preview", image, egui::TextureOptions::LINEAR)),
        }
        cache.drawn_for = key;
    }
    let painter = ui.painter_at(rect);
    if let Some(t) = &cache.picture {
        let shape = egui::epaint::RectShape::filled(rect, 12.0, Color32::WHITE)
            .with_texture(t.id(), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)));
        painter.add(shape);
    }
    painter.rect_stroke(rect, 12.0, egui::Stroke::new(1.0, BORDER), egui::StrokeKind::Inside);
    let cubes = model.faces.len() / 6;
    let mut info = format!("{} bones · about {} cubes · texture {}×{}", model.bones.len(), cubes.max(1), model.tex_w, model.tex_h);
    if skin.is_none() {
        info.push_str(" · no texture yet");
    }
    painter.text(rect.left_bottom() + egui::vec2(14.0, -12.0), egui::Align2::LEFT_BOTTOM, info, FontId::proportional(12.0), MUTED);
    if let Some(px) = skin {
        // A texture with a different shape than the model expects shows up stretched in the game.
        let want = model.tex_w / model.tex_h.max(1.0);
        let have = px.w as f32 / px.h.max(1) as f32;
        if (want - have).abs() > 0.01 {
            painter.text(
                rect.left_top() + egui::vec2(14.0, 12.0),
                egui::Align2::LEFT_TOP,
                format!("The texture is {}×{} but the model expects {}×{}, so it will look stretched.", px.w, px.h, model.tex_w, model.tex_h),
                FontId::proportional(12.5),
                DANGER,
            );
        }
    }
    let reset = egui::Rect::from_min_size(rect.right_top() + egui::vec2(-96.0, 10.0), egui::vec2(86.0, 26.0));
    if ui.put(reset, egui::Button::new(RichText::new("Reset view").size(12.0))).clicked() {
        *view = crate::geo::View::default();
    }
    ui.ctx().data_mut(|d| d.insert_temp(cache_id, cache));
}

/// Lets you pick a Blockbench .geo.json and copies it into the resource pack.
/// A model's geometry id, its bone names and its texture size.
type GeometryInfo = (String, Vec<String>, [u32; 2]);

fn import_geometry(addon: &Addon) -> Result<Option<GeometryInfo>, String> {
    let Some(path) = rfd::FileDialog::new().add_filter("Bedrock model", &["json"]).pick_file() else { return Ok(None) };
    let text = std::fs::read_to_string(&path).map_err(|e| format!("Can't read that file: {e}"))?;
    let (id, bones, size) = content::read_geometry(&crate::project::strip_comments(&text))?;
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "model.geo.json".into());
    let dest = addon.rp_dir().join("models/entity").join(crate::project::file_safe(&name));
    std::fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
    crate::safety::write_atomic(&dest, text).map_err(|e| e.to_string())?;
    Ok(Some((id, bones, size)))
}

fn tab(ui: &mut Ui, label: &str, active: bool) -> bool {
    button(ui, if active { Look::Outline } else { Look::Ghost }, None, label, 0.0, 32.0).clicked()
}

/// A brown section header, like the cards of the phone app.
pub fn section(ui: &mut Ui, title: &str) {
    ui.add_space(12.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 12.0, card_head());
    ui.painter().text(r.left_center() + vec2(16.0, 0.0), egui::Align2::LEFT_CENTER, title, FontId::monospace(15.0), TEXT);
    ui.add_space(6.0);
}

pub fn field_row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(150.0, 24.0), egui::Sense::hover());
        ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, label, FontId::proportional(14.0), MUTED);
        add(ui);
    });
}

/// A drop-down of (value, label) pairs.
fn choice(ui: &mut Ui, id: &str, value: &mut String, options: &[(&str, &str)]) {
    let shown = options.iter().find(|(k, _)| *k == value.as_str()).map(|(_, l)| l.to_string()).unwrap_or_else(|| value.clone());
    egui::ComboBox::from_id_salt(id).selected_text(shown).width(220.0).show_ui(ui, |ui| {
        for (k, l) in options {
            ui.selectable_value(value, k.to_string(), *l);
        }
    });
}

fn category(ui: &mut Ui, id: &str, value: &mut String, options: &[&str]) {
    egui::ComboBox::from_id_salt(id).selected_text(value.as_str()).show_ui(ui, |ui| {
        for c in options {
            ui.selectable_value(value, c.to_string(), *c);
        }
    });
}

/// Keeps an imported picture in the library folder, so it can be used again.
pub fn library_add(name: &str, bytes: &[u8]) {
    let mut st = crate::gameart::store();
    if st.library.as_os_str().is_empty() {
        return;
    }
    if crate::gameart::add_to_library(&st.library, name, bytes).is_ok() {
        st.library_gen += 1;
    }
}

/// One picture tile in an item picker. Returns true when clicked.
fn icon_tile(ui: &mut Ui, item: &str, size: f32, picked: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), egui::Sense::click());
    let p = ui.painter();
    p.rect_filled(r, 8.0, if resp.hovered() { Color32::from_gray(64) } else { Color32::from_rgb(34, 37, 46) });
    if picked {
        p.rect_stroke(r, 8.0, egui::Stroke::new(2.0, accent()), egui::StrokeKind::Inside);
    }
    let tex = crate::gameart::icon(ui.ctx(), item);
    p.image(tex, r.shrink(size * 0.16), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
    resp.on_hover_text(item.trim_start_matches("minecraft:")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A box for an item id: its picture, the id, and a picker that shows item pictures to click.
pub fn item_field(ui: &mut Ui, id: &str, value: &mut String, own: &[String]) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::hover());
        if value.trim().is_empty() {
            ui.painter().rect_stroke(r, 6.0, egui::Stroke::new(1.0, Color32::from_gray(70)), egui::StrokeKind::Inside);
        } else {
            let tex = crate::gameart::icon(ui.ctx(), value.trim());
            ui.painter().image(tex, r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        ui.add(TextEdit::singleline(value).hint_text("item id").desired_width(108.0));
        ui.menu_button("▾", |ui| {
            let qid = egui::Id::unique((id, "item_search"));
            let mut q: String = ui.data_mut(|d| d.get_temp(qid).unwrap_or_default());
            ui.set_width(330.0);
            ui.add(TextEdit::singleline(&mut q).hint_text("Search").desired_width(f32::INFINITY));
            ui.data_mut(|d| d.insert_temp(qid, q.clone()));
            let q = q.trim().to_lowercase();
            let fits = |s: &str| q.is_empty() || s.to_lowercase().contains(&q);
            ScrollArea::vertical().id_salt(id).max_height(340.0).show(ui, |ui| {
                let mut grid = |ui: &mut Ui, title: &str, items: Vec<String>| {
                    if items.is_empty() {
                        return;
                    }
                    ui.label(RichText::new(title).size(12.0).color(MUTED));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        for it in items {
                            let picked = value.trim() == it || value.trim() == it.trim_start_matches("minecraft:");
                            if icon_tile(ui, &it, 46.0, picked) {
                                *value = it.trim_start_matches("minecraft:").to_string();
                                ui.close();
                            }
                        }
                    });
                    ui.add_space(6.0);
                };
                grid(ui, "This add-on", own.iter().filter(|o| fits(o)).cloned().collect());
                grid(ui, "Minecraft", VANILLA.iter().filter(|v| fits(v)).map(|v| format!("minecraft:{v}")).collect());
            });
            if !value.is_empty() && ui.button(RichText::new("Clear").color(DANGER)).clicked() {
                value.clear();
                ui.close();
            }
        });
    });
}

fn extra(ui: &mut Ui, text: &mut String, error: &mut Option<String>) {
    section(ui, "Extra components (advanced)");
    ui.label(RichText::new("Any Bedrock components as JSON. They are added last, so they can also replace one the form made.").size(12.5).color(MUTED));
    if code_editor(ui, text, Lang::Json, true, 4) {
        *error = content::check_extra(text).err();
    }
    if text.trim().is_empty() {
        ui.label(RichText::new("Example: { \"minecraft:cooldown\": { \"category\": \"ruby\", \"duration\": 1.5 } }").size(11.5).color(MUTED));
    }
}

// ------------------------------------------------------------------ pack settings

pub enum PackAction {
    None,
    Save,
    Close,
    ImportIcon,
}

pub struct PackEditor {
    pub slug: String,
    pub draft: AddonMeta,
    pub saved: AddonMeta,
}

impl PackEditor {
    pub fn new(addon: &Addon) -> Self {
        Self { slug: addon.slug.clone(), draft: addon.meta.clone(), saved: addon.meta.clone() }
    }

    pub fn ui(&mut self, ui: &mut Ui, icon: Option<egui::TextureId>) -> PackAction {
        let mut action = PackAction::None;
        let has_parts = self.draft.part_count() > 0;
        let height = ui.available_height() - 58.0;
        ScrollArea::vertical().id_salt("pack").max_height(height).auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(680.0);
            let d = &mut self.draft;
            section(ui, "Pack");
            field_row(ui, "Name", |ui| {
                ui.add(TextEdit::singleline(&mut d.name).desired_width(f32::INFINITY));
            });
            field_row(ui, "Description", |ui| {
                ui.add(TextEdit::multiline(&mut d.description).desired_rows(2).desired_width(f32::INFINITY));
            });
            field_row(ui, "Author", |ui| {
                ui.add(TextEdit::singleline(&mut d.author).desired_width(f32::INFINITY));
            });
            field_row(ui, "Namespace", |ui| {
                ui.add_enabled(!has_parts, TextEdit::singleline(&mut d.namespace).desired_width(200.0));
                if has_parts {
                    ui.label(RichText::new("locked, your parts' ids use it").size(12.0).color(MUTED));
                }
            });
            field_row(ui, "Version", |ui| version(ui, &mut d.version));
            ui.label(RichText::new("Raise the version each time you share an update, so Minecraft replaces the old one.").size(12.0).color(MUTED));
            field_row(ui, "Needs Minecraft", |ui| version(ui, &mut d.min_engine));
            section(ui, "Pack icon");
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(96.0, 96.0), egui::Sense::hover());
                crate::painter::checker(ui.painter(), r, 8.0);
                if let Some(t) = icon {
                    ui.painter().image(t, r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                }
                ui.vertical(|ui| {
                    ui.label(RichText::new("Shown in Minecraft's pack list. Square pictures look best.").color(MUTED));
                    if button(ui, Look::Outline, Some(Icon::Import), "Pick a picture", 0.0, 34.0).clicked() {
                        action = PackAction::ImportIcon;
                    }
                });
            });
            section(ui, "Scripts");
            ui.checkbox(&mut d.scripts, "Use JavaScript (Script API)");
            ui.label(RichText::new("Adds a script module to the behavior pack. You write the code in the Files view.").size(12.5).color(MUTED));
            if d.scripts {
                field_row(ui, "@minecraft/server", |ui| {
                    ui.add(TextEdit::singleline(&mut d.script_version).desired_width(110.0));
                    ui.menu_button("▾", |ui| {
                        for v in ["2.0.0", "1.17.0", "1.16.0", "1.11.0"] {
                            if ui.button(v).clicked() {
                                d.script_version = v.into();
                                ui.close();
                            }
                        }
                    });
                });
                field_row(ui, "Entry file", |ui| {
                    ui.add(TextEdit::singleline(&mut d.script_entry).desired_width(220.0));
                });
            }
            section(ui, "Ids");
            ui.label(RichText::new(format!("Behavior pack: {}", d.bp_uuid)).font(FontId::monospace(12.0)).color(MUTED));
            ui.label(RichText::new(format!("Resource pack: {}", d.rp_uuid)).font(FontId::monospace(12.0)).color(MUTED));
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if button(ui, Look::Filled, Some(Icon::Save), "Save", 120.0, 40.0).clicked() {
                action = PackAction::Save;
            }
            if button(ui, Look::Ghost, None, "Close", 90.0, 40.0).clicked() {
                action = PackAction::Close;
            }
            if self.draft != self.saved {
                ui.label(RichText::new("Not saved yet").color(accent()));
            }
        });
        if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S)) {
            action = PackAction::Save;
        }
        action
    }
}

fn version(ui: &mut Ui, v: &mut [u32; 3]) {
    for (i, n) in v.iter_mut().enumerate() {
        ui.add(egui::DragValue::new(n).range(0..=999));
        if i < 2 {
            ui.label(".");
        }
    }
}

/// A colour button for a "#rrggbb" setting.
fn color_hex(ui: &mut Ui, hex: &mut String) {
    let c = if hex.trim().is_empty() { [214, 48, 49, 255] } else { art::parse_hex(hex) };
    let mut rgb = [c[0], c[1], c[2]];
    if ui.color_edit_button_srgb(&mut rgb).changed() {
        *hex = format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
    }
}
