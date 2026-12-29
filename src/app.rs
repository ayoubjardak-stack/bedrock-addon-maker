//! The window: sidebar tabs, the Creator main menu, the details panel, the
//! editors, and the Manage, Addons, Showcase and Settings screens.

use crate::art;
use crate::check::{check, Issue};
use crate::content::RecipeKind;
use crate::editor::{section, EditorAction, PackAction, PackEditor, PartEditor};
use crate::files::{open_folder, FilesAction, FilesView};
use crate::project::{identifier, Addon, ItemDef, NewAddon, Part, PartDef, Workspace};
use crate::widgets::*;
use egui::{
    pos2, vec2, Align, Align2, Color32, CursorIcon, FontId, Frame, Id, Layout, Margin, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit,
    TextureHandle, TextureId, TextureOptions, Ui,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Creator,
    Manage,
    Addons,
    Showcase,
    Settings,
}

impl Tab {
    fn title(self) -> &'static str {
        match self {
            Tab::Creator => "Creator",
            Tab::Manage => "Manage",
            Tab::Addons => "Addons",
            Tab::Showcase => "Showcase",
            Tab::Settings => "Settings",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Newest,
    Name,
}

/// The answer of a model list being loaded in the background.
type ModelListRx = std::sync::mpsc::Receiver<Result<Vec<String>, String>>;

#[allow(clippy::large_enum_variant)] // one View lives at a time
enum View {
    Home,
    Part(Box<PartEditor>),
    Pack(PackEditor),
    Files(FilesView),
    Picker(PickerState),
    Blockbench(Box<PartEditor>),
}

/// The Select item screen.
struct PickerState {
    slug: String,
    search: String,
    tier: String,
    /// Category shown as current on the left.
    cat: usize,
    /// Category to scroll to on the next frame.
    jump: Option<usize>,
    /// User templates are loaded once when the picker opens, not on every frame.
    extra_categories: Vec<crate::picker::Category>,
}

fn catalog() -> &'static [crate::picker::Category] {
    static CAT: std::sync::OnceLock<Vec<crate::picker::Category>> = std::sync::OnceLock::new();
    CAT.get_or_init(crate::picker::catalog)
}

fn user_template_categories(root: &Path) -> Vec<crate::picker::Category> {
    let templates = crate::model_templates::list_user_templates(root);
    if templates.is_empty() {
        return Vec::new();
    }
    vec![crate::picker::Category {
        name: "Your templates",
        entries: templates
            .into_iter()
            .map(|template| crate::picker::Entry {
                name: Box::leak(template.name.into_boxed_str()),
                about: "Your saved Blockbench model. Select it to copy it into this add-on.",
                make: crate::picker::Make::UserModel(template.geometry_path),
            })
            .collect(),
    }]
}

/// App settings, kept outside the workspace so the workspace itself can move.
#[derive(Default, Clone, Serialize, Deserialize)]
struct Config {
    #[serde(default)]
    workspace: Option<PathBuf>,
    #[serde(default)]
    minecraft: Option<PathBuf>,
    #[serde(default)]
    author: String,
    /// The Claude API key for the AI helper. Kept in plain text in config.json.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    claude_key: String,
    /// The AI helper's provider key (see ai::PROVIDERS); empty means Claude.
    #[serde(default)]
    ai_provider: String,
    /// API keys by provider. Kept on this PC only, as plain text.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    ai_keys: std::collections::BTreeMap<String, String>,
    /// The chosen model by provider.
    #[serde(default)]
    ai_models: std::collections::BTreeMap<String, String>,
    /// Addresses for Ollama and other OpenAI-compatible providers.
    #[serde(default)]
    ai_urls: std::collections::BTreeMap<String, String>,
    /// The colour theme's key; empty means the default (blue).
    #[serde(default)]
    theme: String,
    /// The Minecraft game folder picked in Settings, for its item pictures.
    #[serde(default)]
    game_art: Option<PathBuf>,
    /// Don't look for updates when the app starts.
    #[serde(default)]
    no_update_check: bool,
    /// A GitHub token, so the updater can read releases of a private repo.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    github_token: String,
    /// Let the in-app agent read public GitHub repositories (read-only).
    #[serde(default)]
    ai_allow_github: bool,
    /// Let the in-app agent delete existing add-on parts.
    #[serde(default)]
    ai_allow_delete: bool,
    /// Let the in-app agent export .mcaddon files.
    #[serde(default)]
    ai_allow_export: bool,
    /// Let the in-app agent install packs into this PC's Minecraft folder.
    #[serde(default)]
    ai_allow_install: bool,
    /// The welcome screen was shown.
    #[serde(default)]
    welcomed: bool,
    /// An add-on was put in Minecraft with Test in game at least once.
    #[serde(default)]
    tested_once: bool,
    /// The Getting started steps on the Creator screen are hidden.
    #[serde(default)]
    hide_guide: bool,
    /// How big text and buttons are (1.0 is normal). Also changed with Ctrl + and Ctrl -.
    #[serde(default = "one")]
    ui_scale: f32,
}

fn one() -> f32 {
    1.0
}

/// Where a crash is written, so the next start can say what happened.
pub fn crash_file() -> PathBuf {
    config_path().with_file_name("last-crash.txt")
}

/// Where the updater is.
enum Updater {
    Idle,
    /// Checking; true when asked for in Settings (then "up to date" is shown).
    Checking(std::sync::mpsc::Receiver<Result<Option<crate::update::Release>, String>>, bool),
    UpToDate,
    Found(crate::update::Release),
    Installing(std::sync::mpsc::Receiver<Result<(), String>>, String),
    Failed(String),
}

/// The workspace folder, Minecraft folder and author the app uses, for the MCP server.
pub fn mcp_settings() -> (PathBuf, Option<PathBuf>, String) {
    let config = Config::load();
    let root = std::env::var_os("ADDON_MAKER_HOME").map(PathBuf::from).or_else(|| config.workspace.clone()).unwrap_or_else(crate::project::default_root);
    (root, config.minecraft.clone(), config.author.clone())
}

fn config_path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("Bedrock Addon Maker").join("config.json")
    // kept from the old name, so settings stay
}

impl Config {
    fn load() -> Self {
        let mut c: Config = std::fs::read_to_string(config_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        if !(0.5..=3.0).contains(&c.ui_scale) {
            c.ui_scale = 1.0;
        }
        // 0.6.0 kept one Claude key.
        if !c.claude_key.is_empty() {
            let k = std::mem::take(&mut c.claude_key);
            c.ai_keys.entry("claude".into()).or_insert(k);
        }
        c
    }

    fn provider(&self) -> &'static crate::ai::Provider {
        crate::ai::provider(&self.ai_provider)
    }

    /// What Make with AI runs with.
    fn ai_setup(&self) -> crate::ai::Setup {
        let p = self.provider().key;
        crate::ai::Setup {
            provider: p.to_string(),
            model: self.ai_models.get(p).cloned().unwrap_or_else(|| if p == "claude" { crate::ai::MODEL.to_string() } else { String::new() }),
            base_url: self.ai_urls.get(p).cloned().unwrap_or_default(),
            key: self.ai_keys.get(p).cloned().unwrap_or_default(),
            access: crate::mcp::ToolAccess {
                github_read: self.ai_allow_github,
                delete_parts: self.ai_allow_delete,
                export: self.ai_allow_export,
                install: self.ai_allow_install,
            },
        }
    }

    /// True when Make with AI has what it needs to start.
    fn ai_ready(&self) -> bool {
        let s = self.ai_setup();
        let p = self.provider();
        let key_ok = !p.needs_key || !s.key.trim().is_empty() || (p.key == "claude" && std::env::var("ANTHROPIC_API_KEY").is_ok_and(|k| !k.trim().is_empty()));
        let url_ok = !p.base_url.is_empty() || p.key == "claude" || !s.base_url.trim().is_empty();
        key_ok && url_ok && !s.model.trim().is_empty()
    }
    fn save(&self) {
        let p = config_path();
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        let _ = crate::safety::write_atomic(p, serde_json::to_string_pretty(self).unwrap_or_default());
    }
}

enum Dialog {
    None,
    /// The old "name it first" dialog, kept for later.
    #[allow(dead_code)]
    NewAddon(NewAddon),
    NewFolder(String),
    Tick(String, String),
    ConfirmDelete(String),
    ConfirmDeleteFolder(String),
    ConfirmDeletePart(String, Part, String),
    ConfirmDetach(String, Part, String),
    PickExport,
    PickFor(Option<Part>),
    /// Name the add-on, then export it: slug, name, description.
    ExportName(String, String, String),
    /// A list of one kind of part (None: everything that drops items), with Edit buttons.
    Manager(String, Option<Part>),
    Exported(PathBuf),
    Issues(String, Vec<Issue>),
    Message(String, String),
    Leave(Box<Action>),
    /// The AI helper: what to make.
    Ai(String),
    /// An add-on's backups, to bring an older copy back.
    Backups(String),
    /// Restore this backup? (add-on slug, backup zip, when it was made)
    ConfirmRestore(String, PathBuf, String),
    /// Add-ons deleted in the last 30 days.
    Deleted,
    /// Make a material set in this add-on.
    MaterialSet(String, crate::sets::SetForm),
    /// The first screen a new person sees.
    Welcome,
    /// The app closed because of an error last time; what was written down then.
    Crashed(String),
}

/// The AI helper while it works, and what it did.
struct AiRun {
    rx: std::sync::mpsc::Receiver<crate::ai::Note>,
    /// Each step and whether it worked.
    steps: Vec<(String, bool)>,
    end: Option<Result<String, String>>,
    /// Set to ask the helper to stop before its next step.
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// The add-ons there were before it started, and the one it worked in.
    before: Vec<String>,
    target: Option<String>,
    /// How to take its changes back.
    undo: Option<AiUndo>,
    /// The app's own check of the add-ons it touched, once it's done.
    checked: Option<(String, bool)>,
    /// The Undo button was pressed once and waits for a second press.
    undo_armed: bool,
}

enum AiUndo {
    /// Put the add-on back from the backup made just before the helper started.
    Restore(String, PathBuf),
    /// Move the add-ons it made to Recently deleted.
    Remove(Vec<String>),
}

enum Action {
    Select(Option<String>),
    OpenFolder(Option<String>),
    Export(String),
    Reveal(PathBuf),
    Launch(PathBuf),
    MoveTo(String, Option<String>),
    Bump(String),
    Dialog(Dialog),
    DeleteNow(String),
    DeleteFolderNow(String),
    DeletePartNow(String, Part, String),
    BackupNow(String),
    MakeSet(String, crate::sets::SetForm),
    RestoreBackup(String, PathBuf),
    RestoreDeleted(PathBuf),
    DetachNow(String, Part, String),
    #[allow(dead_code)]
    Add(Part),
    AddTo(String, Part),
    /// Open a new item made from a template.
    AddItem(String, Box<ItemDef>),
    /// Make an add-on right away (it's named on export) and open Select item for it.
    NewAddonNow,
    /// Export without asking for the name again.
    ExportNow(String),
    HideDetails,
    /// Something picked on the Select item screen, with the material.
    Make(String, crate::picker::Make, String),
    Edit(String, Part, String),
    Pack(String),
    Files(String),
    Tick,
    Install(String),
    Check(String),
    Import,
    ImportPath(PathBuf),
    Home,
    Tab(Tab),
    /// Do the action even if an editor has unsaved changes.
    Force(Box<Action>),
}

struct Toast {
    text: String,
    error: bool,
    until: f64,
}

struct Tex {
    /// The app icon (Ayub's flame).
    logo: TextureHandle,
    block: TextureHandle,
    pickaxe: TextureHandle,
    chest: TextureHandle,
    showcase: TextureHandle,
}

pub struct AddonMakerApp {
    ws: Option<Workspace>,
    ws_error: Option<String>,
    config: Config,
    tab: Tab,
    view: View,
    blockbench: Option<egui_webview::WebViewInstance>,
    blockbench_error: Option<String>,
    /// A script that opens a big model once Blockbench has loaded.
    /// Someone is moving around with the keyboard, so focus is shown.
    keyboard_nav: bool,
    blockbench_script: Option<String>,
    blockbench_script_seen_loading: bool,
    /// None follows the window width.
    sidebar_wide: Option<bool>,
    template_tex: HashMap<String, TextureHandle>,
    /// The add-on details panel is open on the Creator screen.
    show_details: bool,
    search: String,
    grid: bool,
    sort: Sort,
    folder: Option<String>,
    selected: Option<String>,
    dialog: Dialog,
    toasts: Vec<Toast>,
    tex: Tex,
    images: HashMap<PathBuf, (SystemTime, TextureHandle)>,
    showcase_pick: Option<String>,
    showcase_text: String,
    issue_counts: HashMap<String, (usize, f64)>,
    ai: Option<AiRun>,
    /// AI settings screen: loaded model lists, a running list or test, and its answer.
    ai_lists: HashMap<String, Vec<String>>,
    ai_list_rx: Option<(String, ModelListRx)>,
    ai_test_rx: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    ai_answer: Option<Result<String, String>>,
    show_key: bool,
    updater: Updater,
    /// The update banner was closed with Later.
    update_later: bool,
    /// When the add-ons were last looked at on disk, and what they looked like, so changes
    /// from the MCP server or the AI helper show up by themselves.
    disk_check: (f64, u64),
}

fn load(ctx: &egui::Context, name: &str, px: &art::Pixels) -> TextureHandle {
    ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied([px.w, px.h], &px.flat()), TextureOptions::NEAREST)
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

pub fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = SURFACE;
    v.extreme_bg_color = SURFACE2;
    v.faint_bg_color = SURFACE;
    v.selection.bg_fill = accent_a(90);
    v.selection.stroke = Stroke::new(1.0, accent());
    v.hyperlink_color = accent();
    v.text_cursor.stroke = Stroke::new(2.0, accent());
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.widgets.inactive.bg_fill = SURFACE2;
    v.widgets.inactive.weak_bg_fill = SURFACE2;
    v.widgets.hovered.weak_bg_fill = Color32::from_gray(58);
    v.widgets.active.weak_bg_fill = Color32::from_gray(70);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, accent_a(160));
    v.widgets.active.bg_stroke = Stroke::new(1.0, accent());
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
        w.corner_radius = egui::CornerRadius::same(8);
    }
    // Always the dark look: on a Windows PC set to light mode, egui would otherwise use its
    // light style, which made text boxes and menus white.
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);
    ctx.all_styles_mut(|s| {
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
        let logo = art::Pixels::from_png(include_bytes!("../assets/icon.png")).unwrap_or_else(|| art::iso_block(48));
        let tex = Tex {
            logo: load(ctx, "logo", &logo),
            block: load(ctx, "block", &block_atlas()),
            pickaxe: load(ctx, "pickaxe", &crate::templates::light(art::pickaxe_icon())),
            chest: load(ctx, "chest", &crate::templates::light(art::chest_icon())),
            showcase: load(ctx, "showcase", &crate::templates::light(art::showcase_icon())),
        };
        let mut config = Config::load();
        set_theme(&config.theme);
        style(ctx);
        ctx.set_zoom_factor(config.ui_scale);
        // If the app crashed last time, say so once, with what was written down.
        let crashed = std::fs::read_to_string(crash_file()).ok();
        if crashed.is_some() {
            let _ = std::fs::rename(crash_file(), crash_file().with_extension("seen.txt"));
        }
        let no_check = config.no_update_check;
        let token = config.github_token.clone();
        let root = std::env::var_os("ADDON_MAKER_HOME").map(PathBuf::from).or_else(|| config.workspace.clone()).unwrap_or_else(crate::project::default_root);
        if config.author.is_empty() {
            // older versions kept the author in the workspace
            if let Some(a) = std::fs::read_to_string(root.join("settings.json"))
                .ok()
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .and_then(|v| v["author"].as_str().map(String::from))
            {
                config.author = a;
            }
        }
        let (ws, ws_error) = match Workspace::open(&root) {
            Ok(w) => (Some(w), None),
            Err(e) => (None, Some(e)),
        };
        {
            let mut st = crate::gameart::store();
            st.library = root.join("library");
        }
        crate::gameart::start_search(config.game_art.clone());
        let blockbench_source = egui_webview::WebViewSource::Html(
            "<!doctype html><html><body style='margin:0;background:#171717;color:#ddd;font:16px sans-serif;display:grid;place-items:center;height:100vh'><div style='text-align:center'><h2>Blockbench workspace</h2><p>Choose Edit in Blockbench from a model's 3D Preview tab to open it here.</p></div></body></html>".to_string(),
        );
        let (blockbench, blockbench_error) =
            match egui_webview::WebViewInstance::new(ctx, egui::Id::unique("fire-maker-blockbench"), &blockbench_source, cc.embedded_views()) {
                Ok(view) => (Some(view), None),
                Err(error) => (None, Some(format!("Embedded Blockbench is unavailable in this build: {error}"))),
            };
        Self {
            ws,
            ws_error,
            config,
            tab: Tab::Creator,
            view: View::Home,
            blockbench,
            blockbench_error,
            blockbench_script: None,
            keyboard_nav: false,
            blockbench_script_seen_loading: false,
            sidebar_wide: None,
            template_tex: HashMap::new(),
            show_details: false,
            search: String::new(),
            grid: true,
            sort: Sort::Newest,
            folder: None,
            selected: None,
            dialog: crashed.map(Dialog::Crashed).unwrap_or(Dialog::None),
            toasts: vec![],
            tex,
            images: HashMap::new(),
            showcase_pick: None,
            showcase_text: String::new(),
            issue_counts: HashMap::new(),
            ai: None,
            ai_lists: HashMap::new(),
            ai_list_rx: None,
            ai_test_rx: None,
            ai_answer: None,
            show_key: false,
            updater: if no_check { Updater::Idle } else { Updater::Checking(crate::update::start_check(token), false) },
            update_later: false,
            disk_check: (0.0, 0),
        }
    }

    /// Takes in what the updater found, and shows the update banner.
    fn updates(&mut self, ctx: &egui::Context) {
        let mut toast = None;
        match &self.updater {
            Updater::Checking(rx, asked) => match rx.try_recv() {
                Ok(Ok(Some(rel))) => self.updater = Updater::Found(rel),
                Ok(Ok(None)) => {
                    if *asked {
                        toast = Some((format!("Fire Maker {} is the newest version", env!("CARGO_PKG_VERSION")), false));
                    }
                    self.updater = Updater::UpToDate;
                }
                Ok(Err(e)) => {
                    if *asked {
                        toast = Some((e.clone(), true));
                    }
                    self.updater = Updater::Failed(e);
                }
                Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(300)),
            },
            Updater::Installing(rx, _) => match rx.try_recv() {
                Ok(Ok(())) => crate::update::restart(),
                Ok(Err(e)) => {
                    toast = Some((e.clone(), true));
                    self.updater = Updater::Failed(e);
                }
                Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(300)),
            },
            _ => {}
        }
        if let Some((t, err)) = toast {
            self.toast(ctx, t, err);
        }
        let show = match &self.updater {
            Updater::Found(r) if !self.update_later => Some((format!("Fire Maker {} is out.", r.version.trim_start_matches('v')), false, r.notes.clone())),
            Updater::Installing(_, v) => Some((format!("Downloading Fire Maker {}...", v.trim_start_matches('v')), true, String::new())),
            _ => None,
        };
        let Some((text, busy, notes)) = show else { return };
        let mut go = false;
        egui::Area::new(Id::unique("update_banner")).anchor(Align2::CENTER_TOP, vec2(0.0, 14.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            Frame::NONE.fill(SURFACE).stroke(Stroke::new(1.0, accent())).corner_radius(12).inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    paint_icon(ui.painter(), Icon::Download, r, accent());
                    let l = ui.label(RichText::new(&text).color(TEXT));
                    if !notes.is_empty() {
                        l.on_hover_text(&notes);
                    }
                    if busy {
                        ui.add(egui::Spinner::new().color(accent()));
                    } else {
                        if button(ui, Look::Filled, None, "Update and restart", 0.0, 32.0).clicked() {
                            go = true;
                        }
                        if button(ui, Look::Ghost, None, "Later", 0.0, 32.0).clicked() {
                            self.update_later = true;
                        }
                    }
                });
            });
        });
        if go {
            self.install_update(ctx);
        }
    }

    /// The AI helper card in Settings: provider, key, model, address and a test.
    fn ai_settings(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        // Answers from the model list and the test.
        if let Some((p, rx)) = &self.ai_list_rx {
            match rx.try_recv() {
                Ok(r) => {
                    match r {
                        Ok(list) => {
                            self.ai_lists.insert(p.clone(), list);
                            self.ai_answer = None;
                        }
                        Err(e) => self.ai_answer = Some(Err(e)),
                    }
                    self.ai_list_rx = None;
                }
                Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
            }
        }
        if let Some(rx) = &self.ai_test_rx {
            match rx.try_recv() {
                Ok(r) => {
                    self.ai_answer = Some(r);
                    self.ai_test_rx = None;
                }
                Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
            }
        }
        let busy = self.ai_list_rx.is_some() || self.ai_test_rx.is_some();
        let mut changed = false;
        Frame::NONE.fill(SURFACE).stroke(Stroke::new(1.0, BORDER)).corner_radius(14).inner_margin(Margin::same(18)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Make with AI can use Claude or another AI provider. Pick one, add your key and choose a model.").color(MUTED));
            ui.add_space(8.0);
            ui.label(RichText::new("Provider").color(TEXT).strong());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                let now = self.config.provider().key;
                for p in crate::ai::PROVIDERS.iter() {
                    let picked = p.key == now;
                    let w = ui.fonts_mut(|f| f.layout_no_wrap(p.name.to_string(), FontId::proportional(14.0), TEXT).size().x) + 28.0;
                    let (r, resp) = ui.allocate_exact_size(vec2(w.max(90.0), 38.0), Sense::click());
                    let pt = ui.painter();
                    pt.rect_filled(r, 10.0, if picked { accent_a(46) } else { SURFACE2 });
                    if picked || resp.hovered() {
                        pt.rect_stroke(r, 10.0, Stroke::new(if picked { 2.0 } else { 1.0 }, accent()), StrokeKind::Inside);
                    }
                    pt.text(r.center(), Align2::CENTER_CENTER, p.name, FontId::proportional(14.0), if picked { TEXT } else { Color32::from_gray(205) });
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !picked {
                        self.config.ai_provider = p.key.to_string();
                        self.ai_answer = None;
                        changed = true;
                    }
                }
            });
            let p = self.config.provider();
            let pk = p.key.to_string();
            ui.add_space(12.0);

            // Key
            if p.needs_key || pk == "custom" {
                ui.label(RichText::new(format!("{} API key", p.name)).color(TEXT).strong());
                ui.horizontal(|ui| {
                    let key = self.config.ai_keys.entry(pk.clone()).or_default();
                    let hint = if pk == "claude" { "sk-ant-..." } else { "Paste your key" };
                    if ui.add(TextEdit::singleline(key).password(!self.show_key).hint_text(hint).desired_width(380.0).margin(vec2(10.0, 7.0))).changed() {
                        changed = true;
                    }
                    if button(ui, Look::Ghost, None, if self.show_key { "Hide" } else { "Show" }, 0.0, 32.0).clicked() {
                        self.show_key = !self.show_key;
                    }
                    if !key.is_empty() && button(ui, Look::Ghost, Some(Icon::Trash), "Remove", 0.0, 32.0).clicked() {
                        key.clear();
                        changed = true;
                    }
                });
                let empty = self.config.ai_keys.get(&pk).is_none_or(|k| k.trim().is_empty());
                let note = if pk == "claude" && empty && std::env::var("ANTHROPIC_API_KEY").is_ok_and(|k| !k.trim().is_empty()) {
                    "Using the ANTHROPIC_API_KEY set on this PC.".to_string()
                } else if !p.key_page.is_empty() {
                    format!("Get a key at {}.", p.key_page)
                } else {
                    "Some providers need no key.".to_string()
                };
                ui.label(RichText::new(note).size(12.5).color(MUTED));
                ui.add_space(10.0);
            } else {
                ui.label(RichText::new("No key needed. Ollama has to be running on this PC, with a model that can use tools.").size(12.5).color(MUTED));
                ui.add_space(10.0);
            }

            // Address
            if pk == "ollama" || pk == "custom" {
                ui.label(RichText::new("Address (base URL)").color(TEXT).strong());
                let url = self.config.ai_urls.entry(pk.clone()).or_default();
                let hint = if p.base_url.is_empty() { "https://example.com/v1" } else { p.base_url };
                if ui.add(TextEdit::singleline(url).hint_text(hint).desired_width(380.0).margin(vec2(10.0, 7.0))).changed() {
                    changed = true;
                }
                ui.label(RichText::new("The address of an OpenAI-compatible API, ending in /v1 for most.").size(12.5).color(MUTED));
                ui.add_space(10.0);
            }

            // Model
            ui.label(RichText::new("Model").color(TEXT).strong());
            let list: Vec<(String, String)> = if pk == "claude" {
                crate::ai::CLAUDE_MODELS.iter().map(|(id, name)| (id.to_string(), name.to_string())).collect()
            } else {
                self.ai_lists.get(&pk).map(|l| l.iter().map(|m| (m.clone(), m.clone())).collect()).unwrap_or_default()
            };
            ui.horizontal(|ui| {
                let model = self.config.ai_models.entry(pk.clone()).or_insert_with(|| if pk == "claude" { crate::ai::MODEL.to_string() } else { String::new() });
                if !list.is_empty() {
                    let shown = list.iter().find(|(id, _)| id == model).map(|(_, n)| n.clone()).unwrap_or_else(|| if model.is_empty() { "Pick a model".into() } else { model.clone() });
                    egui::ComboBox::from_id_salt("ai_model").selected_text(shown).width(300.0).height(320.0).show_ui(ui, |ui| {
                        for (id, name) in &list {
                            if ui.selectable_label(model == id, name).clicked() {
                                *model = id.clone();
                                changed = true;
                            }
                        }
                    });
                }
                if ui.add(TextEdit::singleline(model).hint_text("or type the model's name").desired_width(220.0).margin(vec2(10.0, 7.0))).changed() {
                    changed = true;
                }
                if pk != "claude" && ui.add_enabled_ui(!busy, |ui| button(ui, Look::Outline, Some(Icon::List), "Load models", 0.0, 32.0)).inner.clicked() {
                    self.ai_answer = None;
                    self.ai_list_rx = Some((pk.clone(), crate::ai::start_list(self.config.ai_setup())));
                }
            });
            ui.label(RichText::new("The model has to support tools (function calling).").size(12.5).color(MUTED));
            ui.add_space(12.0);

            ui.horizontal(|ui| {
                if ui.add_enabled_ui(!busy && self.config.ai_ready(), |ui| button(ui, Look::Filled, Some(Icon::Check), "Test", 96.0, 34.0)).inner.clicked() {
                    self.ai_answer = None;
                    self.ai_test_rx = Some(crate::ai::start_test(self.config.ai_setup()));
                }
                if busy {
                    ui.add(egui::Spinner::new().color(accent()));
                }
                match &self.ai_answer {
                    Some(Ok(t)) => {
                        ui.label(RichText::new(t).color(Color32::from_rgb(110, 210, 120)));
                    }
                    Some(Err(e)) => {
                        ui.add(egui::Label::new(RichText::new(e).color(DANGER)).wrap());
                    }
                    None => {}
                }
            });
            ui.add_space(12.0);
            ui.separator();
            ui.label(RichText::new("Agent permissions").color(TEXT).strong());
            ui.label(RichText::new("Pack-file reading and writing is available so the agent can build scripts and custom Bedrock files. Existing files are backed up before the agent overwrites them.").size(12.5).color(MUTED));
            ui.horizontal_wrapped(|ui| {
                if ui.checkbox(&mut self.config.ai_allow_github, "Read public GitHub repositories").on_hover_text("Read-only repository search, file lists and source files. No GitHub token or GitHub Actions access.").changed() {
                    changed = true;
                }
                if ui.checkbox(&mut self.config.ai_allow_delete, "Allow deleting add-on parts").on_hover_text("Adds delete_part to the agent's available tools.").changed() {
                    changed = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.checkbox(&mut self.config.ai_allow_export, "Allow exporting add-ons").on_hover_text("Adds export_addon to the agent's available tools.").changed() {
                    changed = true;
                }
                if ui.checkbox(&mut self.config.ai_allow_install, "Allow installing into Minecraft").on_hover_text("Adds install_addon to the agent's available tools.").changed() {
                    changed = true;
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new("GitHub access is public and read-only. Deleting, exporting and installing are disabled until you enable them here.").size(12.5).color(MUTED));

        });
        if changed {
            self.config.save();
        }
    }

    fn install_update(&mut self, ctx: &egui::Context) {
        let Updater::Found(rel) = &self.updater else { return };
        if !matches!(self.view, View::Home) {
            self.toast(ctx, "Save and close what you're editing first, then update.", true);
            return;
        }
        if self.ai.as_ref().is_some_and(|r| r.end.is_none()) {
            self.toast(ctx, "Wait for the AI helper to finish, then update.", true);
            return;
        }
        let v = rel.version.clone();
        self.updater = Updater::Installing(crate::update::start_install(rel.clone(), self.config.github_token.clone()), v);
    }

    /// A number that changes when any add-on's addon.json changes on disk.
    fn disk_print(&self) -> u64 {
        let Some(ws) = &self.ws else { return 0 };
        let mut h: u64 = 1469598103934665603;
        let mut mix = |x: u64| h = (h ^ x).wrapping_mul(1099511628211);
        if let Ok(rd) = std::fs::read_dir(ws.root.join("addons")) {
            for e in rd.flatten() {
                let f = e.path().join("addon.json");
                if let Ok(m) = std::fs::metadata(&f) {
                    let t = m.modified().ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map(|d| d.as_nanos() as u64).unwrap_or(0);
                    mix(t ^ m.len());
                    for b in e.file_name().to_string_lossy().bytes() {
                        mix(b as u64);
                    }
                }
            }
        }
        h
    }

    /// Reloads the add-ons when another program (the MCP server, the AI helper) changed them.
    /// Only on the home screens, so nothing being edited is lost.
    fn watch_disk(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if now - self.disk_check.0 < 2.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs(2));
            return;
        }
        let print = self.disk_print();
        let changed = self.disk_check.0 > 0.0 && print != self.disk_check.1;
        self.disk_check = (now, print);
        if changed && matches!(self.view, View::Home) {
            if let Some(ws) = self.ws.as_mut() {
                let _ = ws.reload();
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(2));
    }

    fn start_ai(&mut self, prompt: String) {
        let Some(ws) = &self.ws else { return };
        let addon = self.current_slug().and_then(|s| ws.get(&s).map(|a| a.slug.clone()));
        let before: Vec<String> = ws.addons.iter().map(|a| a.slug.clone()).collect();
        // A backup first, so everything the helper changes can be taken back in one click.
        let undo = addon.as_ref().and_then(|s| ws.backup(s, "Before the AI helper").ok().map(|zip| AiUndo::Restore(s.clone(), zip)));
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let rx = crate::ai::start(
            self.config.ai_setup(),
            prompt,
            addon.clone(),
            ws.root.clone(),
            self.config.minecraft.clone(),
            self.config.author.clone(),
            stop.clone(),
        );
        self.ai = Some(AiRun { rx, steps: vec![], end: None, stop, before, target: addon, undo, checked: None, undo_armed: false });
    }

    /// Takes in what the AI helper sent since the last frame.
    fn poll_ai(&mut self, ctx: &egui::Context) {
        let Some(run) = self.ai.as_mut() else { return };
        let mut finished = false;
        let mut got = false;
        while let Ok(n) = run.rx.try_recv() {
            got = true;
            match n {
                crate::ai::Note::Step(t, ok) => run.steps.push((t, ok)),
                crate::ai::Note::Done(t) => {
                    run.end = Some(Ok(t));
                    finished = true;
                }
                crate::ai::Note::Failed(t) => {
                    run.end = Some(Err(t));
                    finished = true;
                }
            }
        }
        if run.end.is_none() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        if got {
            if let Some(ws) = self.ws.as_mut() {
                if matches!(self.view, View::Home) {
                    let _ = ws.reload();
                }
            }
            // A new add-on made by the helper becomes the current one.
            if self.current_slug().is_none() {
                self.selected = self.ws.as_ref().and_then(|w| w.addons.last().map(|a| a.slug.clone()));
            }
        }
        if finished {
            self.after_ai();
        }
        if finished && !matches!(self.dialog, Dialog::Ai(_)) {
            let ok = matches!(self.ai.as_ref().and_then(|r| r.end.as_ref()), Some(Ok(_)));
            self.toast(ctx, if ok { "The AI helper is done" } else { "The AI helper stopped. Open it to see why." }, !ok);
        }
    }

    /// Once the helper is done: the app checks what it touched itself, rather than taking the
    /// helper's word for it, and works out how to undo it.
    fn after_ai(&mut self) {
        let (Some(ws), Some(run)) = (self.ws.as_mut(), self.ai.as_mut()) else { return };
        let _ = ws.reload();
        let made: Vec<String> = ws.addons.iter().map(|a| a.slug.clone()).filter(|s| !run.before.contains(s)).collect();
        if run.undo.is_none() && !made.is_empty() {
            run.undo = Some(AiUndo::Remove(made.clone()));
        }
        let touched: Vec<String> = run.target.iter().cloned().chain(made).collect();
        if touched.is_empty() {
            return;
        }
        let errors: usize = touched.iter().filter_map(|s| ws.get(s)).map(|a| check(a).iter().filter(|i| i.error).count()).sum();
        run.checked = Some(if errors == 0 {
            ("I checked the add-on afterwards: no problems found. It hasn't been tried in Minecraft yet.".to_string(), true)
        } else {
            (
                format!(
                    "I checked the add-on afterwards: {errors} problem{} to fix. Open Check in the add-on to see {}.",
                    if errors == 1 { "" } else { "s" },
                    if errors == 1 { "it" } else { "them" }
                ),
                false,
            )
        });
    }

    /// Takes back what the helper did.
    fn undo_ai(&mut self, ctx: &egui::Context) {
        let Some(undo) = self.ai.as_mut().and_then(|r| r.undo.take()) else { return };
        let Some(ws) = self.ws.as_mut() else { return };
        let r = match undo {
            AiUndo::Restore(slug, zip) => ws.restore_backup(&slug, &zip).map_err(|e| e.to_string()),
            AiUndo::Remove(slugs) => slugs.iter().try_for_each(|s| ws.delete_addon(s)).map_err(|e| e.to_string()),
        };
        let _ = ws.reload();
        if r.is_ok() {
            if let Some(run) = self.ai.as_mut() {
                run.checked = Some((
                    "Undone. The add-on is back as it was before the AI helper. Manage > Backups (or Recently deleted) can bring the changes back.".into(),
                    true,
                ));
            }
        }
        self.report(ctx, r, "Undone");
    }

    /// A clear ring around whatever has keyboard focus, once someone moves with Tab.
    /// The app's own buttons and tiles don't draw one themselves.
    fn keyboard_focus_ring(&mut self, ctx: &egui::Context) {
        let (tabbed, pointed) =
            ctx.input(|i| (i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Tab, pressed: true, .. })), i.pointer.any_pressed()));
        if tabbed {
            self.keyboard_nav = true;
        } else if pointed {
            self.keyboard_nav = false;
        }
        if !self.keyboard_nav {
            return;
        }
        let Some(id) = ctx.memory(|m| m.focused()) else { return };
        let Some(r) = ctx.read_response(id) else { return };
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("focus-ring")));
        p.rect_stroke(r.rect.expand(3.0), 10.0, Stroke::new(2.5, Color32::WHITE), StrokeKind::Outside);
        p.rect_stroke(r.rect.expand(5.5), 12.0, Stroke::new(2.0, accent()), StrokeKind::Outside);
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

    /// Loads a png from disk as a texture, again when the file changes.
    fn image(&mut self, ctx: &egui::Context, path: &Path) -> Option<TextureHandle> {
        let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
        if let Some((t, h)) = self.images.get(path) {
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
        self.images.insert(path.to_path_buf(), (mtime, h.clone()));
        Some(h)
    }

    fn issues(&mut self, ctx: &egui::Context, slug: &str) -> usize {
        let now = ctx.input(|i| i.time);
        if let Some((n, at)) = self.issue_counts.get(slug) {
            if now - at < 3.0 {
                return *n;
            }
        }
        let n = self.ws.as_ref().and_then(|w| w.get(slug)).map(|a| check(a).iter().filter(|i| i.error).count()).unwrap_or(0);
        self.issue_counts.insert(slug.to_string(), (n, now));
        n
    }

    /// The add-on that the Item / Block / Tick Json buttons act on.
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

    fn unsaved(&self) -> bool {
        match &self.view {
            View::Part(e) | View::Blockbench(e) => e.dirty(),
            View::Pack(p) => p.draft != p.saved,
            View::Files(f) => f.dirty(),
            View::Picker(_) | View::Home => false,
        }
    }

    fn open_editor(&mut self, slug: &str, def: PartDef, is_new: bool) {
        if let Some(a) = self.ws.as_ref().and_then(|w| w.get(slug)) {
            self.view = View::Part(Box::new(PartEditor::new(a, def, is_new)));
            self.tab = Tab::Creator;
            self.selected = Some(slug.to_string());
        }
    }

    /// Opens a model in the Blockbench panel. `texture` is the picture from the Skin tab, as it
    /// is now (painting not saved yet included), sent along so the model doesn't show blank.
    fn load_blockbench_model(&mut self, path: &Path, texture: Option<Vec<u8>>, ctx: &egui::Context) {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) => {
                self.toast(ctx, format!("Could not read model for Blockbench: {error}"), true);
                return;
            }
        };
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("model.geo.json");
        let compact = match crate::blockbench::compact_model(&text) {
            Ok(c) => c,
            Err(error) => {
                self.toast(ctx, error, true);
                return;
            }
        };
        // Small models go in the address, which Blockbench reads when it starts.
        // Big ones are handed to the page once it has loaded.
        let (address, mut script) = match crate::blockbench::address(name, &compact) {
            Some(a) => (a, None),
            None => (crate::blockbench::HOME.to_string(), Some(crate::blockbench::load_script(name, &compact))),
        };
        // The texture always goes by script: in the address it would make it far too long.
        if let Some(png) = texture {
            let tex_name = format!("{}.png", name.trim_end_matches(".json").trim_end_matches(".geo"));
            let add = crate::blockbench::texture_script(&tex_name, &png);
            script = Some(script.map(|s| s + &add).unwrap_or(add));
        }
        let url = match egui_webview::Url::parse(&address) {
            Ok(url) => url,
            Err(error) => {
                self.toast(ctx, format!("Could not prepare Blockbench: {error}"), true);
                return;
            }
        };
        match self.blockbench.as_mut() {
            Some(webview) => {
                webview.load_url(url);
                self.blockbench_script = script;
                self.blockbench_script_seen_loading = false;
            }
            None => {
                let reason = self.blockbench_error.clone().unwrap_or_else(|| "No embedded webview is available in this build.".into());
                self.toast(ctx, reason, true);
            }
        }
    }

    fn apply(&mut self, ctx: &egui::Context, actions: Vec<Action>) {
        for a in actions {
            // Leaving an editor with unsaved changes asks first.
            // Picking an item template happens first; leaving is asked when the item opens.
            let leaves =
                matches!(a, Action::Home | Action::Tab(_) | Action::Edit(..) | Action::Pack(_) | Action::Files(_) | Action::AddTo(..) | Action::Add(_));
            if leaves && self.unsaved() {
                self.dialog = Dialog::Leave(Box::new(a));
                continue;
            }
            let a = match a {
                Action::Force(inner) => *inner,
                other => other,
            };
            let target = self.target();
            let Some(ws) = self.ws.as_mut() else { return };
            match a {
                Action::Force(_) => {}
                Action::Select(s) => self.selected = s,
                Action::OpenFolder(f) => {
                    self.folder = f;
                    self.selected = None;
                }
                Action::Export(slug) => {
                    if let Some(a) = ws.get(&slug) {
                        self.dialog = Dialog::ExportName(slug.clone(), a.meta.name.clone(), a.meta.description.clone());
                    }
                }
                Action::HideDetails => self.show_details = false,
                Action::NewAddonNow => {
                    let author = self.config.author.clone();
                    let ns = if author.trim().is_empty() { "mod".to_string() } else { identifier(&author) };
                    let form = NewAddon { name: "New Addon".into(), namespace: ns, description: String::new(), author, folder: self.folder.clone() };
                    match ws.create_addon(&form) {
                        Ok(slug) => {
                            self.search.clear();
                            self.tab = Tab::Creator;
                            self.toast(ctx, "New add-on made. Add your first item; you name it when you export.", false);
                            self.apply(ctx, vec![Action::AddTo(slug, Part::Item)]);
                            return;
                        }
                        Err(e) => self.toast(ctx, e, true),
                    }
                }
                Action::ExportNow(slug) => {
                    let errors: Vec<Issue> = ws.get(&slug).map(check).unwrap_or_default().into_iter().filter(|i| i.error).collect();
                    match ws.export(&slug) {
                        Ok(p) if errors.is_empty() => self.dialog = Dialog::Exported(p),
                        Ok(_) => self.dialog = Dialog::Issues(slug, errors),
                        Err(e) => self.toast(ctx, e, true),
                    }
                }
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
                Action::Dialog(d) => self.dialog = d,
                Action::DeleteNow(slug) => {
                    let r = ws.delete_addon(&slug);
                    if self.report(ctx, r, "Add-on deleted") && self.selected.as_deref() == Some(&slug) {
                        self.selected = None;
                        self.view = View::Home;
                    }
                }
                Action::MakeSet(slug, form) => {
                    let Some(addon) = ws.get(&slug).cloned() else { continue };
                    let made = match crate::sets::make(&form, &addon.meta.namespace) {
                        Ok(m) => m,
                        Err(e) => {
                            self.toast(ctx, e, true);
                            continue;
                        }
                    };
                    let _ = ws.backup(&slug, "before material set");
                    let mut names = vec![];
                    let mut error = None;
                    // The material's own id is used by every recipe, so it must stay free.
                    let mat_id = made.items[0].id.clone();
                    if addon.meta.id_taken(Part::Item, &mat_id, None) {
                        self.toast(ctx, format!("This add-on already has something with the id \"{mat_id}\". Pick another material name."), true);
                        continue;
                    }
                    for mut it in made.items {
                        if let Some(a) = ws.get(&slug) {
                            if it.id != mat_id {
                                it.id = free_id(a, Part::Item, &it.display_name);
                            }
                        }
                        let n = it.display_name.clone();
                        match ws.save_part(&slug, None, PartDef::Item(it)) {
                            Ok(_) => names.push(n),
                            Err(e) => error = Some(e),
                        }
                    }
                    if let Some(mut b) = made.ore {
                        if let Some(a) = ws.get(&slug) {
                            b.id = free_id(a, Part::Block, &b.display_name);
                        }
                        let n = b.display_name.clone();
                        match ws.save_part(&slug, None, PartDef::Block(b.clone())) {
                            Ok(_) => {
                                names.push(n);
                                if let Some(a) = ws.get(&slug) {
                                    for (_, path) in a.textures_of(&PartDef::Block(b.clone())) {
                                        let _ = crate::safety::write_atomic(&path, crate::sets::ore_texture(&b, &form.color).png());
                                    }
                                }
                            }
                            Err(e) => error = Some(e),
                        }
                    }
                    self.view = View::Home;
                    self.selected = Some(slug.clone());
                    self.issue_counts.remove(&slug);
                    self.images.clear();
                    match error {
                        Some(e) => self.toast(ctx, e, true),
                        None => self.toast(ctx, format!("Made {} things: {}", names.len(), names.join(", ")), false),
                    }
                }
                Action::BackupNow(slug) => {
                    let r = ws.backup(&slug, "made by you").map(|_| ());
                    self.report(ctx, r, "Backup made");
                }
                Action::RestoreBackup(slug, zip) => {
                    let r = ws.restore_backup(&slug, &zip);
                    if self.report(ctx, r, "The add-on is back to that backup. The version before it was backed up too.") {
                        // An open editor would hold the old content.
                        if self.current_slug().as_deref() == Some(slug.as_str()) && !matches!(self.view, View::Home) {
                            self.view = View::Home;
                        }
                        self.issue_counts.remove(&slug);
                        self.images.clear();
                    }
                }
                Action::RestoreDeleted(path) => match ws.restore_deleted(&path) {
                    Ok(slug) => {
                        self.selected = Some(slug);
                        self.toast(ctx, "The add-on is back", false);
                    }
                    Err(e) => self.toast(ctx, e, true),
                },
                Action::DeleteFolderNow(name) => {
                    let r = ws.delete_folder(&name);
                    self.report(ctx, r, "Folder removed. Its add-ons are back on the main screen.");
                    if self.folder.as_deref() == Some(&name) {
                        self.folder = None;
                    }
                }
                Action::DeletePartNow(slug, part, id) => {
                    let r = ws.remove_part(&slug, part, &id);
                    if self.report(ctx, r, &format!("{} deleted", part.name())) {
                        self.view = View::Home;
                    }
                }
                Action::DetachNow(slug, part, id) => {
                    let r = ws.detach_part(&slug, part, &id);
                    if self.report(ctx, r, "Its files are yours to edit now") {
                        self.view = View::Files(FilesView::new(&slug));
                    }
                }
                Action::AddItem(slug, def) => {
                    let mut def = *def;
                    // A free id from the name: iron_sword, then iron_sword_2 and so on.
                    if let Some(a) = ws.get(&slug) {
                        def.id = free_id(a, Part::Item, &def.display_name);
                    }
                    self.open_editor(&slug, PartDef::Item(def), true);
                }
                Action::Add(part) => match target {
                    Some(s) => self.open_picker(s, part),
                    None if ws.addons.is_empty() => self.toast(ctx, "Create an add-on first, then add things to it.", true),
                    None => self.dialog = Dialog::PickFor(Some(part)),
                },
                Action::AddTo(slug, part) => self.open_picker(slug, part),
                Action::Make(slug, make, tier) => {
                    use crate::picker::Make;
                    match &make {
                        Make::Item(_) | Make::Throw(..) | Make::GoldenFood | Make::Drawn(..) | Make::ArmorPiece(..) => {
                            if let Some(def) = crate::picker::item(&make, &tier) {
                                self.apply(ctx, vec![Action::AddItem(slug, Box::new(def))]);
                            }
                            return;
                        }
                        Make::MaterialSet => {
                            self.dialog = Dialog::MaterialSet(slug.clone(), crate::sets::SetForm::default());
                        }
                        Make::ArmorSet(t) => {
                            let mut made = vec![];
                            let mut error = None;
                            for mut piece in crate::picker::armor_set(t) {
                                if let Some(a) = ws.get(&slug) {
                                    piece.id = free_id(a, Part::Item, &piece.display_name);
                                }
                                let name = piece.display_name.clone();
                                match ws.save_part(&slug, None, PartDef::Item(piece)) {
                                    Ok(_) => made.push(name),
                                    Err(e) => error = Some(e),
                                }
                            }
                            self.view = View::Home;
                            self.selected = Some(slug.clone());
                            self.issue_counts.remove(&slug);
                            match error {
                                Some(e) => self.toast(ctx, e, true),
                                None => self.toast(ctx, format!("Made {}", made.join(", ")), false),
                            }
                        }
                        Make::Block(look) => {
                            let mut b = crate::picker::block(look);
                            if let Some(a) = ws.get(&slug) {
                                b.id = free_id(a, Part::Block, &b.display_name);
                            }
                            self.open_editor(&slug, PartDef::Block(b), true);
                        }
                        Make::Entity(kind) => {
                            let mut x = crate::picker::entity(kind);
                            if let Some(a) = ws.get(&slug) {
                                x.id = free_id(a, Part::Entity, &x.display_name);
                            }
                            self.open_editor(&slug, PartDef::Entity(x), true);
                        }
                        Make::Model(key) => {
                            let Some(addon) = ws.get(&slug).cloned() else { continue };
                            let Some(template) = crate::model_templates::preset(key) else {
                                self.toast(ctx, "That model template is not available.", true);
                                continue;
                            };
                            let mut entity = crate::picker::entity("animal");
                            entity.display_name = template.name.to_string();
                            entity.id = free_id(&addon, Part::Entity, &entity.display_name);
                            match crate::model_templates::install_preset(&addon, &mut entity, key) {
                                Ok(()) => self.open_editor(&slug, PartDef::Entity(entity), true),
                                Err(e) => self.toast(ctx, e, true),
                            }
                        }
                        Make::UserModel(path) => {
                            let Some(addon) = ws.get(&slug).cloned() else { continue };
                            let mut entity = crate::picker::entity("animal");
                            entity.display_name = path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("Custom model")
                                .trim_end_matches(".geo.json")
                                .trim_end_matches(".json")
                                .replace('_', " ");
                            entity.id = free_id(&addon, Part::Entity, &entity.display_name);
                            match crate::model_templates::install_user_template(&addon, &mut entity, path) {
                                Ok(()) => self.open_editor(&slug, PartDef::Entity(entity), true),
                                Err(e) => self.toast(ctx, e, true),
                            }
                        }
                        Make::Recipe(kind) => self.open_editor(&slug, PartDef::Recipe(crate::picker::recipe(*kind)), true),
                        Make::Tick => {
                            self.view = View::Home;
                            self.dialog = Dialog::Tick(slug, String::new());
                        }
                        Make::Scripts => {
                            if let Some(mut m) = ws.get(&slug).map(|a| a.meta.clone()) {
                                let was_on = m.scripts;
                                m.scripts = true;
                                let r = ws.save_settings(&slug, &m);
                                if self.report(
                                    ctx,
                                    r,
                                    if was_on {
                                        "Scripts are on. Your main script is in the Files view."
                                    } else {
                                        "Scripts are on now. Your main script is in the Files view."
                                    },
                                ) {
                                    self.view = View::Files(FilesView::new(&slug));
                                }
                            }
                        }
                    }
                }
                Action::Edit(slug, part, id) => {
                    if let Some(def) = ws.get(&slug).and_then(|a| a.meta.get_part(part, &id)) {
                        self.open_editor(&slug, def, false);
                    }
                }
                Action::Pack(slug) => {
                    if let Some(a) = ws.get(&slug) {
                        self.view = View::Pack(PackEditor::new(a));
                        self.tab = Tab::Creator;
                        self.selected = Some(slug);
                    }
                }
                Action::Files(slug) => {
                    self.view = View::Files(FilesView::new(&slug));
                    self.tab = Tab::Creator;
                    self.selected = Some(slug);
                }
                Action::Tick => match target {
                    Some(s) => self.dialog = Dialog::Tick(s, String::new()),
                    None if ws.addons.is_empty() => self.toast(ctx, "Create an add-on first.", true),
                    None => self.dialog = Dialog::PickFor(None),
                },
                Action::Install(slug) => {
                    let Some(addon) = ws.get(&slug).cloned() else { continue };
                    match crate::install::find_com_mojang(self.config.minecraft.as_deref()) {
                        None => {
                            self.dialog = Dialog::Message(
                                "Minecraft's folder wasn't found".into(),
                                "I looked for the com.mojang folder where Minecraft Bedrock keeps its packs and didn't find it. Open Minecraft once, or pick the folder in Settings.".into(),
                            )
                        }
                        Some(dir) => match crate::install::install(&addon, &dir) {
                            Ok((bp, _)) => {
                                if !self.config.tested_once {
                                    self.config.tested_once = true;
                                    self.config.save();
                                }
                                self.dialog = Dialog::Message(
                                    "Installed for testing".into(),
                                    format!(
                                        "{} is now in Minecraft's development packs ({}). In Minecraft, edit a world, open Behavior Packs and turn it on. Install again after each change; the world picks it up next time it loads.",
                                        addon.meta.name,
                                        bp.parent().map(|p| p.display().to_string()).unwrap_or_default()
                                    ),
                                )
                            }
                            Err(e) => self.toast(ctx, e, true),
                        },
                    }
                }
                Action::Check(slug) => {
                    let list = ws.get(&slug).map(check).unwrap_or_default();
                    self.issue_counts.remove(&slug);
                    self.dialog = Dialog::Issues(slug, list);
                }
                Action::Import => {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Add-ons and packs", &["mcaddon", "mcpack", "zip"]).pick_file() {
                        self.apply(ctx, vec![Action::ImportPath(p)]);
                    }
                    return;
                }
                Action::ImportPath(p) => match crate::import::import(ws, &p) {
                    Ok((slugs, notes)) => {
                        let names: Vec<String> = slugs.iter().filter_map(|s| ws.get(s)).map(|a| a.meta.name.clone()).collect();
                        self.selected = slugs.first().cloned();
                        self.folder = None;
                        self.tab = Tab::Creator;
                        self.view = View::Home;
                        let mut text = format!("Imported {}. Its files are in the Files view.", names.join(", "));
                        for n in notes {
                            text.push(' ');
                            text.push_str(&n);
                        }
                        self.dialog = Dialog::Message("Imported".into(), text);
                    }
                    Err(e) => self.toast(ctx, e, true),
                },
                Action::Home => self.view = View::Home,
                Action::Tab(t) => {
                    self.tab = t;
                    self.view = View::Home;
                }
            }
        }
    }

    fn open_picker(&mut self, slug: String, part: Part) {
        let cat_name = match part {
            Part::Item => "Combat",
            Part::Block => "Building block",
            Part::Entity => "Custom mobs",
            Part::Recipe => "Recipe",
        };
        let cat = catalog().iter().position(|c| c.name == cat_name).unwrap_or(0);
        let extra_categories = self.ws.as_ref().map(|ws| user_template_categories(&ws.root)).unwrap_or_default();
        self.selected = Some(slug.clone());
        self.tab = Tab::Creator;
        self.view = View::Picker(PickerState { slug, search: String::new(), tier: "iron".into(), cat, jump: Some(cat), extra_categories });
    }

    /// The picture of a Select item tile, made once and kept. The bool says it's a block (drawn in 3D).
    fn picker_tex(&mut self, ctx: &egui::Context, make: &crate::picker::Make, tier: &str) -> (TextureId, bool) {
        let tier = if crate::picker::has_tiers(make) { tier } else { "" };
        // The game's pictures are found a moment after the app opens, so they're part of the name.
        let game = crate::gameart::store().game.as_ref().map(|g| g.root.display().to_string()).unwrap_or_default();
        let name = format!("pick/{make:?}/{tier}/{game}");
        let block = matches!(make, crate::picker::Make::Block(_));
        if let Some(t) = self.template_tex.get(&name) {
            return (t.id(), block);
        }
        let px = match crate::picker::picture(make, tier) {
            crate::picker::Pic::Flat(p) | crate::picker::Pic::Block(p) => p,
        };
        let t = load(ctx, &name, &px);
        let id = t.id();
        self.template_tex.insert(name, t);
        (id, block)
    }

    fn picker(&mut self, ui: &mut Ui, ctx: &egui::Context, st: &mut PickerState, actions: &mut Vec<Action>) {
        let mut cats = catalog().to_vec();
        cats.extend(st.extra_categories.iter().cloned());
        let template_root = self.ws.as_ref().map(|ws| ws.root.clone());
        let q = st.search.trim().to_lowercase();
        let matches = |e: &crate::picker::Entry| q.is_empty() || e.name.to_lowercase().contains(&q) || e.about.to_lowercase().contains(&q);
        let tex: Vec<Vec<(TextureId, bool)>> = cats.iter().map(|c| c.entries.iter().map(|e| self.picker_tex(ctx, &e.make, &st.tier)).collect()).collect();
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            actions.push(Action::Home);
        }
        ui.add_space(10.0);
        // Search bar
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
        ui.painter().rect_filled(rect, 14.0, Color32::from_gray(58));
        paint_icon(ui.painter(), Icon::Search, Rect::from_center_size(pos2(rect.left() + 26.0, rect.center().y), vec2(20.0, 20.0)), Color32::from_gray(210));
        let edit = Rect::from_min_max(pos2(rect.left() + 50.0, rect.top() + 12.0), pos2(rect.right() - 14.0, rect.bottom() - 10.0));
        let r = ui.put(edit, TextEdit::singleline(&mut st.search).frame(Frame::NONE).hint_text("Search").font(FontId::proportional(17.0)));
        if ui.memory(|m| m.focused().is_none()) {
            r.request_focus();
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if button(ui, Look::Outline, Some(Icon::Import), "Add my model template", 0.0, 34.0)
                .on_hover_text("Import a Bedrock .geo.json model and optionally its PNG texture. It will be saved for reuse.")
                .clicked()
            {
                if let Some(root) = &template_root {
                    if let Some(geometry) = rfd::FileDialog::new().add_filter("Blockbench Bedrock geometry", &["json"]).pick_file() {
                        let texture = rfd::FileDialog::new().add_filter("PNG texture (optional)", &["png"]).pick_file();
                        match crate::model_templates::save_user_template(root, &geometry, texture.as_deref()) {
                            Ok(path) => {
                                st.extra_categories = template_root.as_deref().map(user_template_categories).unwrap_or_default();
                                self.toast(ctx, format!("Saved model template: {}", path.file_name().unwrap_or_default().to_string_lossy()), false);
                                ctx.request_repaint();
                            }
                            Err(e) => self.toast(ctx, e, true),
                        }
                    }
                }
            }
            ui.label(RichText::new("Keep your favourite models here and reuse them in any add-on.").size(12.5).color(MUTED));
        });
        ui.add_space(6.0);
        // Ayub asked for no material choice here: tools, weapons and armor start as iron, and the
        // editor changes their stats and texture.
        ui.add_space(4.0);
        let h = ui.available_height();
        ui.horizontal_top(|ui| {
            // Categories on the left
            ui.allocate_ui_with_layout(vec2(190.0, h), Layout::top_down(Align::Min), |ui| {
                ScrollArea::vertical().id_salt("pick_cats").auto_shrink([false, false]).show(ui, |ui| {
                    for (i, c) in cats.iter().enumerate() {
                        if !c.entries.iter().any(matches) {
                            continue;
                        }
                        let (r, resp) = ui.allocate_exact_size(vec2(176.0, 52.0), Sense::click());
                        let on = st.cat == i;
                        if on {
                            ui.painter().rect_filled(r, 14.0, Color32::from_rgb(34, 37, 46));
                            let tip = [pos2(r.right(), r.center().y - 7.0), pos2(r.right() + 8.0, r.center().y), pos2(r.right(), r.center().y + 7.0)];
                            ui.painter().add(egui::Shape::convex_polygon(tip.to_vec(), Color32::from_rgb(34, 37, 46), Stroke::NONE));
                        } else if resp.hovered() {
                            ui.painter().rect_filled(r, 14.0, Color32::from_white_alpha(8));
                        }
                        let font = if on { FontId::proportional(16.0) } else { FontId::proportional(15.0) };
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, c.name, font, if on { TEXT } else { MUTED });
                        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            st.cat = i;
                            st.jump = Some(i);
                        }
                    }
                });
            });
            ui.add_space(12.0);
            // Tiles on the right
            ui.allocate_ui_with_layout(vec2(ui.available_width(), h), Layout::top_down(Align::Min), |ui| {
                ScrollArea::vertical().id_salt("pick_tiles").auto_shrink([false, false]).show(ui, |ui| {
                    let top = ui.clip_rect().top();
                    let mut current = None;
                    for (i, c) in cats.iter().enumerate() {
                        let shown: Vec<usize> = (0..c.entries.len()).filter(|&j| matches(&c.entries[j])).collect();
                        if shown.is_empty() {
                            continue;
                        }
                        let head =
                            ui.label(RichText::new(format!("{} ({})", c.name.to_uppercase(), shown.len())).font(FontId::monospace(17.0)).color(TEXT).strong());
                        if st.jump == Some(i) {
                            head.scroll_to_me(Some(Align::TOP));
                            st.jump = None;
                        }
                        if head.rect.top() <= top + 60.0 || current.is_none() {
                            current = Some(i);
                        }
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
                            for j in shown {
                                let en = &c.entries[j];
                                let (t, block) = tex[i][j];
                                let name = en.name.to_string();
                                if pick_tile(ui, &name, t, block).on_hover_text(en.about).clicked() {
                                    actions.push(Action::Make(st.slug.clone(), en.make.clone(), st.tier.clone()));
                                }
                            }
                        });
                        ui.add_space(22.0);
                    }
                    if current.is_none() {
                        ui.label(RichText::new(format!("Nothing matches \"{}\".", st.search.trim())).color(MUTED));
                    }
                    if st.jump.is_none() {
                        if let Some(c) = current {
                            st.cat = c;
                        }
                    }
                    ui.add_space(60.0);
                });
            });
        });
    }

    fn sidebar_is_wide(&self, ctx: &egui::Context) -> bool {
        self.sidebar_wide.unwrap_or_else(|| ctx.content_rect().width() >= 1180.0)
    }

    #[allow(dead_code)]
    fn new_addon_dialog(&self) -> Dialog {
        Dialog::NewAddon(NewAddon { author: self.config.author.clone(), folder: self.folder.clone(), ..Default::default() })
    }

    // ---------------------------------------------------------------- sidebar

    fn sidebar(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let wide = self.sidebar_is_wide(ui.ctx());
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
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                    ui.painter().image(self.tex.logo.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    if wide {
                        ui.vertical(|ui| {
                            ui.add_space(2.0);
                            ui.label(RichText::new("Fire Maker").font(FontId::monospace(16.0)).color(TEXT).strong());
                            ui.label(RichText::new("for Minecraft Bedrock").size(11.5).color(MUTED));
                        });
                    }
                });
                ui.add_space(22.0);
                let ctx = ui.ctx();
                let tabs = [
                    (Tab::Creator, crate::gameart::ui_icon(ctx, "diamond_pickaxe").or(Some(self.tex.pickaxe.id()))),
                    (Tab::Manage, crate::gameart::ui_icon(ctx, "chest").or(Some(self.tex.chest.id()))),
                    (Tab::Addons, crate::gameart::ui_icon(ctx, "bundle").or(Some(self.tex.block.id()))),
                    (Tab::Showcase, crate::gameart::ui_icon(ctx, "book_writable").or(Some(self.tex.showcase.id()))),
                ];
                for (tab, tex) in tabs {
                    if nav_item(ui, tab, tex, self.tab == tab, wide) {
                        actions.push(Action::Tab(tab));
                    }
                    ui.add_space(4.0);
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    if nav_item(ui, Tab::Settings, None, self.tab == Tab::Settings, wide) {
                        actions.push(Action::Tab(Tab::Settings));
                    }
                    if wide {
                        if let Some(ws) = &self.ws {
                            ui.add(egui::Label::new(RichText::new(ws.root.to_string_lossy()).size(11.0).color(MUTED)).truncate());
                            ui.label(RichText::new("Workspace").size(11.5).color(MUTED).strong());
                        }
                    }
                });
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
        let icon = self.image(ui.ctx(), &addon.pack_icon());
        let n_issues = self.issues(ui.ctx(), &slug);
        egui::Panel::right("details")
            .exact_size(330.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(SURFACE).inner_margin(Margin::same(18)).stroke(Stroke::new(1.0, Color32::from_gray(40))))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if addon.meta.imported { "Imported add-on" } else { "Add-on" }).size(12.5).color(MUTED).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Back, 30.0, false, false, "Close").clicked() {
                            actions.push(Action::HideDetails);
                        }
                        if icon_button(ui, Icon::Open, 30.0, false, false, "Open the add-on's folder").clicked() {
                            actions.push(Action::Reveal(addon.dir.clone()));
                        }
                    });
                });
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(60.0, 60.0), Sense::hover());
                    match &icon {
                        Some(t) => {
                            ui.painter().image(t.id(), r.shrink(4.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        None => paint_block(ui.painter(), self.tex.block.id(), r.center() + vec2(0.0, 2.0), 44.0),
                    }
                    ui.vertical(|ui| {
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(RichText::new(&addon.meta.name).size(18.0).color(TEXT).strong()).truncate());
                        ui.label(RichText::new(format!("v{}  ·  {}:", addon.version_string(), addon.meta.namespace)).color(MUTED));
                    });
                });
                if !addon.meta.description.is_empty() {
                    ui.add(egui::Label::new(RichText::new(&addon.meta.description).color(Color32::from_gray(200))).wrap());
                }
                ui.add_space(6.0);
                let full = ui.available_width();
                let half = (full - 10.0) / 2.0;
                if button(ui, Look::Filled, Some(Icon::Export), "Export .mcaddon", full, 40.0).clicked() {
                    actions.push(Action::Export(slug.clone()));
                }
                ui.horizontal(|ui| {
                    if button(ui, Look::Outline, Some(Icon::Download), "Test in game", half, 36.0)
                        .on_hover_text("Copies both packs into Minecraft's development pack folders")
                        .clicked()
                    {
                        actions.push(Action::Install(slug.clone()));
                    }
                    let label = if n_issues == 0 { "No problems".to_string() } else { format!("{n_issues} problem{}", if n_issues == 1 { "" } else { "s" }) };
                    if button(ui, if n_issues == 0 { Look::Ghost } else { Look::Danger }, Some(Icon::Check), &label, half, 36.0).clicked() {
                        actions.push(Action::Check(slug.clone()));
                    }
                });
                ui.add_space(2.0);
                for pair in Part::ALL.chunks(2) {
                    ui.horizontal(|ui| {
                        for part in pair {
                            if button(ui, Look::Outline, Some(Icon::Plus), part.name(), half, 34.0).clicked() {
                                actions.push(Action::AddTo(slug.clone(), *part));
                            }
                        }
                    });
                }
                ui.horizontal(|ui| {
                    if button(ui, Look::Ghost, Some(Icon::Code), "Files", half, 34.0).on_hover_text("Every file, with a code editor").clicked() {
                        actions.push(Action::Files(slug.clone()));
                    }
                    if button(ui, Look::Ghost, Some(Icon::Settings), "Pack settings", half, 34.0).clicked() {
                        actions.push(Action::Pack(slug.clone()));
                    }
                });
                ui.horizontal(|ui| {
                    if button(ui, Look::Ghost, Some(Icon::Clock), "Tick Json", half, 34.0).clicked() {
                        actions.push(Action::Dialog(Dialog::Tick(slug.clone(), String::new())));
                    }
                    let cur = addon.meta.folder.clone();
                    egui::ComboBox::from_id_salt("folder_pick")
                        .selected_text(cur.clone().map(|f| format!("Folder: {f}")).unwrap_or_else(|| "No folder".into()))
                        .width(half - 4.0)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(cur.is_none(), "No folder").clicked() && cur.is_some() {
                                actions.push(Action::MoveTo(slug.clone(), None));
                            }
                            for f in &folders {
                                if ui.selectable_label(cur.as_deref() == Some(f), f).clicked() && cur.as_deref() != Some(f) {
                                    actions.push(Action::MoveTo(slug.clone(), Some(f.clone())));
                                }
                            }
                        });
                });

                ui.add_space(8.0);
                let ns = addon.meta.namespace.clone();
                ScrollArea::vertical().auto_shrink([false, true]).max_height(ui.available_height() - 48.0).show(ui, |ui| {
                    if addon.meta.part_count() == 0 {
                        ui.label(
                            RichText::new(if addon.meta.imported {
                                "This add-on's own files are in the Files view. Parts you add here get a form."
                            } else {
                                "Nothing added yet. Press Item, Block, Entity or Recipe."
                            })
                            .color(MUTED),
                        );
                    }
                    for part in Part::ALL {
                        let defs = addon.meta.parts(part);
                        if defs.is_empty() {
                            continue;
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new(format!("{} ({})", part.plural(), defs.len())).size(12.5).color(MUTED).strong());
                        for def in defs {
                            let tex = addon.first_picture(&def).and_then(|p| self.image(ui.ctx(), &p));
                            if part_row(ui, &def, tex.as_ref().map(|t| t.id()), &ns) {
                                actions.push(Action::Edit(slug.clone(), part, def.id().to_string()));
                            }
                        }
                    }
                    let ticks = addon.tick_functions();
                    if !ticks.is_empty() {
                        ui.add_space(6.0);
                        ui.label(RichText::new(format!("Runs every tick ({})", ticks.len())).size(12.5).color(MUTED).strong());
                        for t in ticks {
                            ui.label(RichText::new(format!("functions/{t}.mcfunction")).font(FontId::monospace(12.5)).color(TEXT));
                        }
                    }
                });
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    if button(ui, Look::Danger, Some(Icon::Trash), "Delete add-on", ui.available_width(), 36.0).clicked() {
                        actions.push(Action::Dialog(Dialog::ConfirmDelete(slug.clone())));
                    }
                });
            });
    }

    // ---------------------------------------------------------------- top bar

    fn top_bar(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let crumb: Option<(String, String)> = match &self.view {
            View::Home => None,
            View::Part(e) => {
                let addon = self.ws.as_ref().and_then(|w| w.get(&e.slug)).map(|a| a.meta.name.clone()).unwrap_or_default();
                let name = e.draft.display_name();
                let label = if e.is_new() {
                    format!("New {}", e.draft.part().name().to_lowercase())
                } else if e.draft.part() == Part::Recipe {
                    format!("Recipe {}", e.saved.id())
                } else if name.is_empty() {
                    e.saved.id().to_string()
                } else {
                    name
                };
                Some((addon, label))
            }
            View::Pack(p) => Some((p.saved.name.clone(), "Pack settings".into())),
            View::Files(f) => Some((self.ws.as_ref().and_then(|w| w.get(&f.slug)).map(|a| a.meta.name.clone()).unwrap_or_default(), "Files".into())),
            View::Picker(p) => Some((self.ws.as_ref().and_then(|w| w.get(&p.slug)).map(|a| a.meta.name.clone()).unwrap_or_default(), "Select item".into())),
            View::Blockbench(e) => Some((self.ws.as_ref().and_then(|w| w.get(&e.slug)).map(|a| a.meta.name.clone()).unwrap_or_default(), "Blockbench".into())),
        };
        ui.horizontal(|ui| {
            ui.set_height(46.0);
            if icon_button(ui, Icon::Menu, 40.0, false, false, "Show or hide the menu").clicked() {
                self.sidebar_wide = Some(!self.sidebar_is_wide(ui.ctx()));
            }
            if let Some((addon, label)) = &crumb {
                if icon_button(ui, Icon::Back, 34.0, false, false, "Back to all add-ons").clicked() {
                    actions.push(Action::Home);
                }
                ui.label(RichText::new(format!("{addon}  /")).font(FontId::monospace(20.0)).color(MUTED));
                heading(ui, label, 20.0);
            } else if self.tab == Tab::Creator && self.folder.is_some() {
                let f = self.folder.clone().unwrap();
                if icon_button(ui, Icon::Back, 34.0, false, false, "Back to all add-ons").clicked() {
                    actions.push(Action::OpenFolder(None));
                }
                ui.label(RichText::new("Creator  /").font(FontId::monospace(22.0)).color(MUTED));
                heading(ui, &f, 22.0);
            } else {
                ui.add_space(8.0);
                heading(ui, self.tab.title(), 22.0);
            }
            if crumb.is_none() && matches!(self.tab, Tab::Creator | Tab::Manage) {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.tab == Tab::Creator && button(ui, Look::Filled, Some(Icon::Export), "Export", 112.0, 40.0).clicked() {
                        match self.target() {
                            Some(s) => actions.push(Action::Export(s)),
                            None if self.ws.as_ref().is_some_and(|w| w.addons.is_empty()) => self.toasts.push(Toast {
                                text: "Nothing to export yet. Create an add-on first.".into(),
                                error: true,
                                until: ui.input(|i| i.time) + 4.0,
                            }),
                            None => actions.push(Action::Dialog(Dialog::PickExport)),
                        }
                    }
                    if button(ui, Look::Ghost, Some(Icon::Import), "Import", 0.0, 40.0)
                        .on_hover_text("Open a .mcaddon or .mcpack. You can also drop one on the window.")
                        .clicked()
                    {
                        actions.push(Action::Import);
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

    // ---------------------------------------------------------------- creator (main menu)

    /// Getting started: the three steps from an empty add-on to one in the game and shared,
    /// with a button for the next one. It goes away once all are done, or when hidden.
    fn guide(&mut self, ui: &mut Ui, addon: &Addon, actions: &mut Vec<Action>) {
        if self.config.hide_guide {
            return;
        }
        let exported = self.ws.as_ref().is_some_and(|w| !w.exported_files().is_empty());
        let steps = [
            (addon.meta.part_count() > 0, "Add something", "Pick an item, block or mob from the pictures."),
            (self.config.tested_once, "Try it in Minecraft", "Test in game puts the add-on in Minecraft on this PC."),
            (exported, "Share it", "Export makes a .mcaddon file you can send or open on any device."),
        ];
        if steps.iter().all(|s| s.0) {
            return;
        }
        let next = steps.iter().position(|s| !s.0).unwrap_or(0);
        Frame::NONE.fill(SURFACE).stroke(Stroke::new(1.0, BORDER)).corner_radius(14).inner_margin(Margin::same(14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("GETTING STARTED").font(FontId::monospace(14.0)).color(TEXT).strong());
                ui.label(RichText::new(format!("{} of 3 done", steps.iter().filter(|s| s.0).count())).color(MUTED).size(12.5));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(RichText::new("Hide").size(12.5).color(MUTED)).frame(false))
                        .on_hover_text("You can show it again in Settings")
                        .clicked()
                    {
                        self.config.hide_guide = true;
                        self.config.save();
                    }
                });
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for (i, (done, title, text)) in steps.iter().enumerate() {
                    let color = if *done {
                        Color32::from_rgb(90, 200, 120)
                    } else if i == next {
                        accent()
                    } else {
                        MUTED
                    };
                    ui.vertical(|ui| {
                        ui.set_width(250.0);
                        ui.label(RichText::new(format!("{} {title}", if *done { "✔" } else { "○" })).color(color).strong());
                        ui.add(egui::Label::new(RichText::new(*text).color(MUTED).size(12.5)).wrap());
                        if i == next {
                            let (label, action) = match i {
                                0 => ("Add an item", Action::AddTo(addon.slug.clone(), Part::Item)),
                                1 => ("Test in game", Action::Install(addon.slug.clone())),
                                _ => ("Export", Action::Export(addon.slug.clone())),
                            };
                            if button(ui, Look::Filled, None, label, 0.0, 32.0).clicked() {
                                actions.push(action);
                            }
                        }
                    });
                }
            });
        });
        ui.add_space(12.0);
    }

    /// The add-on the Creator screen shows: the selected one, or the newest.
    fn current_slug(&self) -> Option<String> {
        let ws = self.ws.as_ref()?;
        self.selected.clone().filter(|s| ws.get(s).is_some()).or_else(|| ws.addons.first().map(|a| a.slug.clone()))
    }

    /// The Creator screen: the items, blocks, mobs and recipes of the current add-on.
    fn creator(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        if let Some(ws) = &self.ws {
            if !ws.broken.is_empty() {
                ui.add_space(8.0);
                broken_banner(ui, ws, actions);
            }
        }
        let Some(slug) = self.current_slug() else {
            ui.add_space(14.0);
            self.empty_state(ui, actions);
            return;
        };
        self.selected = Some(slug.clone());
        let Some(addon) = self.ws.as_ref().and_then(|w| w.get(&slug)).cloned() else { return };
        let addons: Vec<(String, String)> =
            self.ws.as_ref().map(|w| w.addons.iter().map(|a| (a.slug.clone(), a.meta.name.clone())).collect()).unwrap_or_default();
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Add-on").size(16.0).color(MUTED));
            // A big add-on picker, the same height as the buttons beside it.
            ui.scope(|ui| {
                ui.spacing_mut().interact_size.y = 40.0;
                ui.spacing_mut().button_padding = vec2(14.0, 10.0);
                egui::ComboBox::from_id_salt("creator_addon")
                    .selected_text(RichText::new(&addon.meta.name).size(17.0).color(TEXT))
                    .width(300.0)
                    .height(420.0)
                    .show_ui(ui, |ui| {
                        ui.spacing_mut().button_padding = vec2(12.0, 9.0);
                        for (s, n) in &addons {
                            if ui.add_sized([300.0, 38.0], egui::Button::selectable(*s == slug, RichText::new(n).size(16.0))).clicked() {
                                actions.push(Action::Select(Some(s.clone())));
                            }
                        }
                    });
            });
            if button(ui, Look::Ghost, Some(Icon::Plus), "New addon", 0.0, 40.0).on_hover_text("Start another add-on. You name it when you export.").clicked() {
                actions.push(Action::NewAddonNow);
            }
            let w = ui.available_width() - 54.0;
            let (rect, _) = ui.allocate_exact_size(vec2(w.max(120.0), 40.0), Sense::hover());
            ui.painter().rect_filled(rect, 12.0, SURFACE2);
            ui.painter().rect_stroke(rect, 12.0, Stroke::new(1.0, Color32::from_gray(70)), StrokeKind::Inside);
            paint_icon(
                ui.painter(),
                Icon::Search,
                Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), vec2(17.0, 17.0)),
                Color32::from_gray(190),
            );
            let edit_rect = Rect::from_min_max(pos2(rect.left() + 40.0, rect.top() + 10.0), pos2(rect.right() - 12.0, rect.bottom() - 8.0));
            ui.put(edit_rect, TextEdit::singleline(&mut self.search).frame(Frame::NONE).hint_text("Search this add-on").font(FontId::proportional(15.0)));
            if icon_button(ui, Icon::Settings, 40.0, true, self.show_details, "Add-on details and actions").clicked() {
                self.show_details = !self.show_details;
            }
        });
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            if button(ui, Look::Filled, Some(Icon::Plus), "New item", 120.0, 38.0).on_hover_text("Open Select item to add an item").clicked() {
                actions.push(Action::AddTo(slug.clone(), Part::Item));
            }
            if button(ui, Look::Outline, Some(Icon::Sparkle), "Make with AI", 0.0, 38.0).on_hover_text("Describe what you want and Claude makes it").clicked() {
                actions.push(Action::Dialog(Dialog::Ai(String::new())));
            }
            for (part, icon) in [(Part::Block, Icon::Grid), (Part::Entity, Icon::Pencil), (Part::Recipe, Icon::List)] {
                if button(ui, Look::Outline, Some(icon), part.name(), 96.0, 38.0).clicked() {
                    actions.push(Action::AddTo(slug.clone(), part));
                }
            }
            if button(ui, Look::Ghost, Some(Icon::Clock), "Tick Json", 116.0, 38.0).on_hover_text("Functions that run every game tick").clicked() {
                actions.push(Action::Tick);
            }
            if button(ui, Look::Ghost, Some(Icon::Download), "Test in game", 0.0, 38.0).clicked() {
                actions.push(Action::Install(slug.clone()));
            }
        });
        ui.add_space(14.0);
        self.guide(ui, &addon, actions);

        if addon.meta.part_count() == 0 {
            self.empty_addon(ui, &slug, actions);
            return;
        }
        let q = self.search.trim().to_lowercase();
        let ns = addon.meta.namespace.clone();
        let sections: Vec<(&str, Vec<PartDef>)> = [(Part::Item, "ITEMS"), (Part::Block, "BLOCKS"), (Part::Entity, "MOBS"), (Part::Recipe, "RECIPES")]
            .iter()
            .map(|(p, name)| {
                let v: Vec<PartDef> =
                    addon.meta.parts(*p).into_iter().filter(|d| q.is_empty() || d.display_name().to_lowercase().contains(&q) || d.id().contains(&q)).collect();
                (*name, v)
            })
            .filter(|(_, v)| !v.is_empty())
            .collect();
        // Pictures: the part's own texture where it has one.
        let recipe_pic = self.picker_tex(ui.ctx(), &crate::picker::Make::Recipe(RecipeKind::Shaped), "").0;
        let pics: Vec<Vec<(Option<TextureId>, Rect)>> = sections
            .iter()
            .map(|(_, v)| {
                v.iter()
                    .map(|d| {
                        let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                        match d {
                            PartDef::Recipe(_) => (Some(recipe_pic), full),
                            PartDef::Entity(_) => {
                                let t = addon.first_picture(d).and_then(|p| self.image(ui.ctx(), &p)).map(|t| t.id());
                                // The face of the built-in model's skin.
                                (t, Rect::from_min_max(pos2(8.0 / 64.0, 32.0 / 64.0), pos2(16.0 / 64.0, 40.0 / 64.0)))
                            }
                            _ => (addon.first_picture(d).and_then(|p| self.image(ui.ctx(), &p)).map(|t| t.id()), full),
                        }
                    })
                    .collect()
            })
            .collect();
        if sections.is_empty() {
            ui.label(RichText::new(format!("Nothing matches \"{}\".", self.search.trim())).color(MUTED));
            return;
        }
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for ((name, defs), pics) in sections.iter().zip(&pics) {
                ui.label(RichText::new(format!("{name} ({})", defs.len())).font(FontId::monospace(17.0)).color(TEXT).strong());
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
                    for (d, (tex, uv)) in defs.iter().zip(pics) {
                        let label = if d.display_name().is_empty() { d.id().to_string() } else { d.display_name() };
                        let r = part_tile(ui, &label, *tex, *uv).on_hover_text(format!("{ns}:{}  (click to edit)", d.id()));
                        if r.clicked() {
                            actions.push(Action::Edit(slug.clone(), d.part(), d.id().to_string()));
                        }
                        r.context_menu(|ui| {
                            if ui.button("Edit").clicked() {
                                actions.push(Action::Edit(slug.clone(), d.part(), d.id().to_string()));
                                ui.close();
                            }
                            if ui.button("Delete").clicked() {
                                actions.push(Action::Dialog(Dialog::ConfirmDeletePart(slug.clone(), d.part(), d.id().to_string())));
                                ui.close();
                            }
                        });
                    }
                });
                ui.add_space(22.0);
            }
            ui.add_space(90.0);
        });
    }

    /// An add-on with nothing in it yet.
    fn empty_addon(&mut self, ui: &mut Ui, slug: &str, actions: &mut Vec<Action>) {
        let avail = ui.available_rect_before_wrap();
        let top = ((avail.height() - 330.0) / 2.0 - 20.0).max(10.0);
        ui.add_space(top);
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(170.0, 160.0), Sense::hover());
            paint_block(ui.painter(), self.tex.block.id(), r.center() + vec2(0.0, -4.0), 132.0);
            ui.add_space(18.0);
            ui.label(RichText::new("Start building your addon...").font(FontId::monospace(17.0)).color(Color32::from_gray(215)));
            ui.add_space(22.0);
            if button(ui, Look::Filled, Some(Icon::Plus), "Add new item", 232.0, 44.0).clicked() {
                actions.push(Action::AddTo(slug.to_string(), Part::Item));
            }
            ui.add_space(10.0);
            ui.label(RichText::new("You name the add-on when you export it.").size(12.5).color(MUTED));
        });
    }

    /// Every add-on and folder, as cards (on the Manage screen).
    fn addon_grid(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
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
        let all_folders = ws.folders.clone();

        if addons.is_empty() && folders.is_empty() {
            if !q.is_empty() {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(format!("Nothing matches \"{}\".", self.search.trim())).font(FontId::monospace(15.0)).color(MUTED));
                });
            } else {
                ui.label(RichText::new(if self.folder.is_some() { "This folder is empty." } else { "No add-ons yet." }).color(MUTED));
            }
            return;
        }
        let icons: Vec<Option<TextureId>> = addons.iter().map(|a| self.image(ui.ctx(), &a.pack_icon()).map(|t| t.id())).collect();
        let selected = self.selected.clone();
        let block = self.tex.block.id();
        {
            if self.grid {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(16.0, 16.0);
                    for (f, n) in &folders {
                        folder_card(ui, f, *n, actions);
                    }
                    for (a, icon) in addons.iter().zip(&icons) {
                        addon_card(ui, a, selected.as_deref() == Some(&a.slug), *icon, block, &all_folders, actions);
                    }
                });
            } else {
                for (f, n) in &folders {
                    folder_row(ui, f, *n, actions);
                }
                for (a, icon) in addons.iter().zip(&icons) {
                    addon_row(ui, a, selected.as_deref() == Some(&a.slug), *icon, block, &all_folders, actions);
                }
            }
            ui.add_space(90.0);
        }
    }

    fn empty_state(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let avail = ui.available_rect_before_wrap();
        let content_h = 150.0 + 30.0 + 40.0 + 44.0 + 12.0 + 40.0 + 40.0;
        let top = ((avail.height() - content_h) / 2.0 - 30.0).max(10.0);
        ui.add_space(top);
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(170.0, 160.0), Sense::hover());
            paint_block(ui.painter(), self.tex.block.id(), r.center() + vec2(0.0, -4.0), 132.0);
            ui.add_space(18.0);
            let msg = if self.folder.is_some() { "This folder is empty..." } else { "Start building your addons..." };
            ui.label(RichText::new(msg).font(FontId::monospace(17.0)).color(Color32::from_gray(215)));
            ui.add_space(22.0);
            if button(ui, Look::Filled, Some(Icon::Gear), "Create new addon", 232.0, 44.0).on_hover_text("You name it when you export").clicked() {
                actions.push(Action::NewAddonNow);
            }
            ui.add_space(10.0);
            if button(ui, Look::Outline, Some(Icon::Sparkle), "Make with AI", 232.0, 42.0).on_hover_text("Describe an add-on and Claude makes it").clicked() {
                actions.push(Action::Dialog(Dialog::Ai(String::new())));
            }
            ui.add_space(10.0);
            if self.folder.is_none() && button(ui, Look::Ghost, Some(Icon::FolderPlus), "Create new folder", 232.0, 42.0).clicked() {
                actions.push(Action::Dialog(Dialog::NewFolder(String::new())));
            }
            ui.add_space(10.0);
            ui.label(RichText::new("or drop a .mcaddon or .mcpack here to open it").size(12.5).color(MUTED));
        });
    }

    // ---------------------------------------------------------------- other tabs

    fn manage(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let Some(ws) = &self.ws else { return };
        broken_banner(ui, ws, actions);
        if ws.addons.is_empty() {
            self.empty_state(ui, actions);
            return;
        }
        let addons = ws.addons.clone();
        let slug = self.selected.clone().filter(|s| addons.iter().any(|a| &a.slug == s)).unwrap_or_else(|| addons[0].slug.clone());
        let addon = addons.iter().find(|a| a.slug == slug).cloned().unwrap();
        let problems = self.issues(ui.ctx(), &slug);
        let icon = self.image(ui.ctx(), &addon.pack_icon()).map(|t| t.id());
        use crate::picker::Make;
        let pics: Vec<(TextureId, bool)> = [
            Make::Item("sword"),
            Make::Block("ore"),
            Make::Recipe(RecipeKind::Shaped),
            Make::Block("block"),
            Make::Entity("animal"),
            Make::Scripts,
            Make::Tick,
            Make::Recipe(RecipeKind::Furnace),
        ]
        .iter()
        .map(|m| self.picker_tex(ui.ctx(), m, "diamond"))
        .collect();
        let chest = self.tex.chest.id();
        let showcase = self.tex.showcase.id();
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("PROJECT").font(FontId::monospace(17.0)).color(TEXT).strong());
                ui.add_space(12.0);
                egui::ComboBox::from_id_salt("manage_addon").selected_text(&addon.meta.name).width(260.0).show_ui(ui, |ui| {
                    for a in &addons {
                        if ui.selectable_label(a.slug == slug, &a.meta.name).clicked() {
                            actions.push(Action::Select(Some(a.slug.clone())));
                        }
                    }
                });
                ui.label(RichText::new(format!("v{}  ·  {} parts", addon.version_string(), addon.meta.part_count())).color(MUTED));
            });
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
                if manage_tile(ui, "Project", Tile::Image(icon.unwrap_or(self.tex.block.id()), icon.is_none()))
                    .on_hover_text("Name, version, namespace, pack icon and scripts")
                    .clicked()
                {
                    actions.push(Action::Pack(slug.clone()));
                }
                if manage_tile(ui, "Download", Tile::Icon(Icon::Export)).on_hover_text("Export a .mcaddon file").clicked() {
                    actions.push(Action::Export(slug.clone()));
                }
                if manage_tile(ui, "Test in game", Tile::Icon(Icon::Download)).on_hover_text("Copy the packs into Minecraft's development packs").clicked() {
                    actions.push(Action::Install(slug.clone()));
                }
                let label = if problems == 0 { "No problems".to_string() } else { format!("{problems} problems") };
                if manage_tile(ui, &label, Tile::Icon(Icon::Check)).on_hover_text("Check for broken files, missing textures and wrong ids").clicked() {
                    actions.push(Action::Check(slug.clone()));
                }
                if manage_tile(ui, "New version", Tile::Icon(Icon::Up)).on_hover_text("Raise the version (1.0.0 to 1.0.1) before you share an update").clicked()
                {
                    actions.push(Action::Bump(slug.clone()));
                }
                if manage_tile(ui, "Open folder", Tile::Icon(Icon::Open)).clicked() {
                    actions.push(Action::Reveal(addon.dir.clone()));
                }
                if manage_tile(ui, "Backups", Tile::Icon(Icon::Clock)).on_hover_text("Bring back an older copy of this add-on").clicked() {
                    actions.push(Action::Dialog(Dialog::Backups(slug.clone())));
                }
                if manage_tile(ui, "Recently deleted", Tile::Icon(Icon::Trash)).on_hover_text("Bring back an add-on you deleted in the last 30 days").clicked()
                {
                    actions.push(Action::Dialog(Dialog::Deleted));
                }
            });
            ui.add_space(22.0);
            ui.label(RichText::new("EDITORS").font(FontId::monospace(17.0)).color(TEXT).strong());
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
                let tiles: [(&str, &str, Tile, Action); 10] = [
                    (
                        "Items manager",
                        "Every item in this add-on",
                        Tile::Image(pics[0].0, pics[0].1),
                        Action::Dialog(Dialog::Manager(slug.clone(), Some(Part::Item))),
                    ),
                    ("Drop item manager", "What blocks and mobs drop", Tile::Image(chest, false), Action::Dialog(Dialog::Manager(slug.clone(), None))),
                    (
                        "Recipe manager",
                        "Crafting and furnace recipes",
                        Tile::Image(pics[2].0, pics[2].1),
                        Action::Dialog(Dialog::Manager(slug.clone(), Some(Part::Recipe))),
                    ),
                    (
                        "Block manager",
                        "Every block in this add-on",
                        Tile::Image(pics[3].0, pics[3].1),
                        Action::Dialog(Dialog::Manager(slug.clone(), Some(Part::Block))),
                    ),
                    (
                        "Mob manager",
                        "Every mob in this add-on",
                        Tile::Image(pics[4].0, pics[4].1),
                        Action::Dialog(Dialog::Manager(slug.clone(), Some(Part::Entity))),
                    ),
                    ("Select item", "Add something new", Tile::Image(pics[1].0, pics[1].1), Action::AddTo(slug.clone(), Part::Item)),
                    (
                        "Scripts",
                        "Turn on the Script API and edit main.js",
                        Tile::Image(pics[5].0, pics[5].1),
                        Action::Make(slug.clone(), Make::Scripts, String::new()),
                    ),
                    (
                        "Tick functions",
                        "Commands that run every tick",
                        Tile::Image(pics[6].0, pics[6].1),
                        Action::Make(slug.clone(), Make::Tick, String::new()),
                    ),
                    ("Files", "Every file, with a code editor", Tile::Icon(Icon::Code), Action::Files(slug.clone())),
                    ("Showcase", "A description to share", Tile::Image(showcase, false), Action::Tab(Tab::Showcase)),
                ];
                for (name, tip, tile, action) in tiles {
                    if manage_tile(ui, name, tile).on_hover_text(tip).clicked() {
                        actions.push(action);
                    }
                }
            });
            ui.add_space(22.0);
            ui.label(RichText::new("ALL ADD-ONS").font(FontId::monospace(17.0)).color(TEXT).strong());
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if button(ui, Look::Outline, Some(Icon::Plus), "New addon", 0.0, 36.0).clicked() {
                    actions.push(Action::NewAddonNow);
                }
                if button(ui, Look::Ghost, Some(Icon::FolderPlus), "New folder", 0.0, 36.0).clicked() {
                    actions.push(Action::Dialog(Dialog::NewFolder(String::new())));
                }
                if let Some(f) = self.folder.clone() {
                    if button(ui, Look::Ghost, Some(Icon::Back), &format!("Back from {f}"), 0.0, 36.0).clicked() {
                        actions.push(Action::OpenFolder(None));
                    }
                }
            });
            ui.add_space(10.0);
            self.addon_grid(ui, actions);
        });
    }

    fn exports(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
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
        ui.add_space(6.0);
        ui.label(RichText::new("Make a page for sharing an add-on, for CurseForge, MCPEDL or a video description.").color(MUTED));
        ui.add_space(10.0);
        let Some(ws) = &self.ws else { return };
        if ws.addons.is_empty() {
            self.empty_state(ui, actions);
            return;
        }
        let addons = ws.addons.clone();
        if self.showcase_pick.as_ref().is_none_or(|s| ws.get(s).is_none()) {
            let a = &addons[0];
            self.showcase_pick = Some(a.slug.clone());
            self.showcase_text = if a.meta.showcase.is_empty() { describe(a) } else { a.meta.showcase.clone() };
        }
        let pick = self.showcase_pick.clone().unwrap();
        let addon = addons.iter().find(|a| a.slug == pick).cloned().unwrap();
        let height = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(240.0, height), Layout::top_down(Align::Min), |ui| {
                ScrollArea::vertical().id_salt("sc_list").show(ui, |ui| {
                    for a in &addons {
                        let sel = a.slug == pick;
                        if button(ui, if sel { Look::Outline } else { Look::Ghost }, None, &a.meta.name, 232.0, 36.0).clicked() && !sel {
                            self.showcase_pick = Some(a.slug.clone());
                            self.showcase_text = if a.meta.showcase.is_empty() { describe(a) } else { a.meta.showcase.clone() };
                        }
                    }
                });
            });
            ui.add_space(14.0);
            ui.allocate_ui_with_layout(vec2(ui.available_width(), height), Layout::top_down(Align::Min), |ui| {
                let icon = self.image(ui.ctx(), &addon.pack_icon());
                row_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
                        if let Some(t) = &icon {
                            ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        ui.vertical(|ui| {
                            heading(ui, &addon.meta.name, 20.0);
                            ui.label(
                                RichText::new(format!(
                                    "Version {}  ·  needs Minecraft {}.{}.{}",
                                    addon.version_string(),
                                    addon.meta.min_engine[0],
                                    addon.meta.min_engine[1],
                                    addon.meta.min_engine[2]
                                ))
                                .color(MUTED),
                            );
                            ui.label(RichText::new(&addon.meta.description).color(Color32::from_gray(210)));
                        });
                    });
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if button(ui, Look::Filled, None, "Copy text", 0.0, 34.0).clicked() {
                        ui.ctx().copy_text(self.showcase_text.clone());
                        self.toasts.push(Toast { text: "Copied".into(), error: false, until: ui.input(|i| i.time) + 2.0 });
                    }
                    if button(ui, Look::Ghost, Some(Icon::Save), "Save as showcase.md", 0.0, 34.0).clicked() {
                        let _ = crate::safety::write_atomic(addon.dir.join("showcase.md"), &self.showcase_text);
                        if let Some(ws) = self.ws.as_mut() {
                            let r = ws.save_showcase(&pick, &self.showcase_text);
                            let ok = r.is_ok();
                            self.toasts.push(Toast {
                                text: if ok { format!("Saved in {}", addon.dir.join("showcase.md").display()) } else { r.unwrap_err() },
                                error: !ok,
                                until: ui.input(|i| i.time) + 4.0,
                            });
                        }
                    }
                    if button(ui, Look::Ghost, None, "Write it again from the add-on", 0.0, 34.0).clicked() {
                        self.showcase_text = describe(&addon);
                    }
                });
                ui.add_space(6.0);
                ScrollArea::vertical().id_salt("sc_text").auto_shrink([false, false]).show(ui, |ui| {
                    ui.add(TextEdit::multiline(&mut self.showcase_text).desired_width(f32::INFINITY).desired_rows(24).font(FontId::monospace(13.5)));
                });
            });
        });
    }

    fn settings(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        ui.add_space(6.0);
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(720.0);
            section(ui, "Help");
            ui.label(RichText::new("New to Fire Maker? The welcome screen and the Getting started steps walk you through your first add-on.").color(MUTED));
            ui.horizontal(|ui| {
                if button(ui, Look::Outline, None, "Show the welcome again", 0.0, 34.0).clicked() {
                    self.dialog = Dialog::Welcome;
                }
                if self.config.hide_guide && button(ui, Look::Outline, None, "Show Getting started", 0.0, 34.0).clicked() {
                    self.config.hide_guide = false;
                    self.config.save();
                    self.toast(ctx, "Getting started is back on the Creator screen", false);
                }
            });
            ui.add_space(10.0);
            section(ui, "Workspace");
            ui.label(RichText::new("Where your add-ons are kept.").color(MUTED));
            let root = self.ws.as_ref().map(|w| w.root.clone()).unwrap_or_default();
            ui.label(RichText::new(root.display().to_string()).font(FontId::monospace(13.0)).color(TEXT));
            ui.horizontal(|ui| {
                if button(ui, Look::Ghost, Some(Icon::Open), "Open", 0.0, 34.0).clicked() {
                    open_folder(&root);
                }
                if button(ui, Look::Outline, Some(Icon::Folder), "Use another folder", 0.0, 34.0).clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        match Workspace::open(&dir) {
                            Ok(w) => {
                                crate::gameart::store().library = w.root.join("library");
                                crate::gameart::store().library_gen += 1;
                                self.ws = Some(w);
                                self.ws_error = None;
                                self.selected = None;
                                self.view = View::Home;
                                self.config.workspace = Some(dir);
                                self.config.save();
                                self.toast(ctx, "Workspace changed", false);
                            }
                            Err(e) => self.toast(ctx, e, true),
                        }
                    }
                }
            });
            section(ui, "Minecraft");
            ui.label(RichText::new("Test in game copies packs into this com.mojang folder.").color(MUTED));
            match crate::install::find_com_mojang(self.config.minecraft.as_deref()) {
                Some(p) => ui.label(RichText::new(p.display().to_string()).font(FontId::monospace(13.0)).color(TEXT)),
                None => ui.label(RichText::new("Not found on this PC yet. Open Minecraft Bedrock once, or pick the folder.").color(accent())),
            };
            ui.horizontal(|ui| {
                if button(ui, Look::Outline, Some(Icon::Folder), "Pick com.mojang folder", 0.0, 34.0).clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.config.minecraft = Some(dir);
                        self.config.save();
                    }
                }
                if self.config.minecraft.is_some() && button(ui, Look::Ghost, None, "Find it by itself", 0.0, 34.0).clicked() {
                    self.config.minecraft = None;
                    self.config.save();
                }
            });
            section(ui, "Minecraft pictures");
            ui.label(RichText::new("These same Minecraft item textures are used for the icons inside Fire Maker. The Fire Maker application icon is unchanged.").size(12.5).color(MUTED));
            let (found, count, searching, report) = {
                let st = crate::gameart::store();
                (st.game.as_ref().map(|g| g.root.clone()), st.game.as_ref().map(|g| g.item_count()).unwrap_or(0), st.searching, st.report.clone())
            };
            if searching {
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().color(accent()));
                    ui.label(RichText::new("Looking for Minecraft on this PC...").color(MUTED));
                });
            } else if let Some(p) = &found {
                ui.label(RichText::new(format!("Using Minecraft's own item pictures from this PC ({count} found):")).color(MUTED));
                ui.label(RichText::new(p.display().to_string()).font(FontId::monospace(13.0)).color(TEXT));
            } else {
                ui.label(RichText::new("Minecraft's own pictures weren't found, so the app shows its drawn icons.").color(accent()));
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "To use the real pictures, press Pick a folder and choose one of these:\n\
                             1. The folder Minecraft is installed in, often C:\\XboxGames\\Minecraft for Windows\\Content.\n\
                             2. Or Mojang's official sample resource pack: search for \"Mojang bedrock-samples\" on GitHub, download it as a zip, unzip it, and pick the unzipped folder. The app finds the resource_pack folder inside.",
                        )
                        .color(TEXT),
                    )
                    .wrap(),
                );
            }
            if !report.is_empty() && !searching {
                egui::CollapsingHeader::new(RichText::new("Places the app looked").color(MUTED)).id_salt("game_report").show(ui, |ui| {
                    for line in &report {
                        ui.add(egui::Label::new(RichText::new(line).font(FontId::monospace(12.5)).color(MUTED)).wrap());
                    }
                });
            }
            ui.horizontal(|ui| {
                if button(ui, Look::Outline, Some(Icon::Folder), "Pick a folder", 0.0, 34.0)
                    .on_hover_text("Minecraft's install folder, or the resource_pack folder inside an extracted Mojang bedrock-samples checkout.")
                    .clicked()
                {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        match crate::gameart::GameArt::open(&dir) {
                            Some(g) => {
                                let n = g.item_count();
                                {
                                    let mut st = crate::gameart::store();
                                    st.report = vec![format!("{}: found {n} item pictures", g.root.display())];
                                    st.game = Some(g);
                                }
                                crate::gameart::forget_icons();
                                self.config.game_art = Some(dir);
                                self.config.save();
                                self.toast(ctx, format!("Found {n} Minecraft item pictures"), false);
                            }
                            None => self.toast(ctx, "No item pictures in that folder. Pick the folder Minecraft is installed in, or an unzipped resource pack.", true),
                        }
                    }
                }
                if button(ui, Look::Ghost, None, "Look again", 0.0, 34.0).clicked() {
                    self.config.game_art = None;
                    self.config.save();
                    crate::gameart::start_search(None);
                }
            });
            ui.label(RichText::new("The pictures are only read from your own game, for the item pickers and the texture library. They aren't part of the app.").size(12.5).color(MUTED));
            section(ui, "You");
            ui.horizontal(|ui| {
                ui.label(RichText::new("Author name").color(MUTED));
                if ui.add(TextEdit::singleline(&mut self.config.author).desired_width(240.0)).lost_focus() {
                    self.config.save();
                }
            });
            ui.label(RichText::new("Used for new add-ons and their namespace.").size(12.5).color(MUTED));
            section(ui, "Theme");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let now = theme().key;
                for t in THEMES.iter() {
                    let (r, resp) = ui.allocate_exact_size(vec2(92.0, 64.0), Sense::click());
                    let p = ui.painter();
                    p.rect_filled(r, 12.0, SURFACE2);
                    p.circle_filled(pos2(r.center().x, r.top() + 24.0), 13.0, t.color());
                    p.text(pos2(r.center().x, r.bottom() - 13.0), Align2::CENTER_CENTER, t.name, FontId::proportional(13.5), TEXT);
                    let picked = t.key == now;
                    if picked || resp.hovered() {
                        p.rect_stroke(r, 12.0, Stroke::new(if picked { 2.0 } else { 1.0 }, t.color()), StrokeKind::Inside);
                    }
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !picked {
                        set_theme(t.key);
                        self.config.theme = t.key.to_string();
                        self.config.save();
                        style(ctx);
                    }
                }
            });
            section(ui, "Text and button size");
            ui.horizontal(|ui| {
                // While dragging, the size changes only when let go, so the slider doesn't move away.
                let held = egui::Id::unique("ui-scale-held");
                let mut pct = ctx.data(|d| d.get_temp::<f32>(held)).unwrap_or((self.config.ui_scale * 100.0).round());
                let r = ui.add(egui::Slider::new(&mut pct, 75.0..=175.0).step_by(5.0).suffix("%").text("size"));
                if r.dragged() {
                    ctx.data_mut(|d| d.insert_temp(held, pct));
                } else if r.changed() || r.drag_stopped() {
                    ctx.data_mut(|d| d.remove::<f32>(held));
                    ctx.set_zoom_factor(pct / 100.0);
                }
                if button(ui, Look::Ghost, None, "Normal size", 0.0, 32.0).clicked() {
                    ctx.set_zoom_factor(1.0);
                }
            });
            ui.label(RichText::new("Makes all text, buttons and pictures bigger or smaller. Ctrl + and Ctrl - do the same anywhere, and Ctrl 0 goes back to normal.").size(12.5).color(MUTED));
            section(ui, "AI helper");
            self.ai_settings(ui, ctx);
            section(ui, "AI apps (MCP)");
            ui.label(RichText::new("Other AI apps, like Claude Desktop, can use this app as an MCP server. Add this to their MCP settings:").color(MUTED));
            let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "fire-maker.exe".into());
            let mut cfg = serde_json::to_string_pretty(&serde_json::json!({ "mcpServers": { "fire-maker": { "command": exe, "args": ["--mcp"] } } })).unwrap_or_default();
            ui.add(TextEdit::multiline(&mut cfg).font(FontId::monospace(12.5)).desired_width(f32::INFINITY).desired_rows(7));
            if button(ui, Look::Ghost, Some(Icon::Code), "Copy", 0.0, 32.0).clicked() {
                ui.ctx().copy_text(cfg.clone());
                self.toast(ctx, "Copied", false);
            }
            section(ui, "Updates");
            ui.label(RichText::new(format!("You have Fire Maker {}.", env!("CARGO_PKG_VERSION"))).color(TEXT));
            let status = match &self.updater {
                Updater::Idle => String::new(),
                Updater::Checking(..) => "Checking...".into(),
                Updater::UpToDate => "This is the newest version.".into(),
                Updater::Found(r) => format!("Version {} is ready to install.", r.version.trim_start_matches('v')),
                Updater::Installing(_, v) => format!("Downloading {}...", v.trim_start_matches('v')),
                Updater::Failed(e) => e.clone(),
            };
            if !status.is_empty() {
                let col = if matches!(self.updater, Updater::Failed(_)) { DANGER } else { MUTED };
                ui.add(egui::Label::new(RichText::new(status).color(col)).wrap());
            }
            ui.horizontal(|ui| {
                let busy = matches!(self.updater, Updater::Checking(..) | Updater::Installing(..));
                if matches!(self.updater, Updater::Found(_)) {
                    if button(ui, Look::Filled, Some(Icon::Download), "Update and restart", 0.0, 34.0).clicked() {
                        self.install_update(ctx);
                    }
                } else if ui.add_enabled_ui(!busy, |ui| button(ui, Look::Outline, Some(Icon::Download), "Check for updates", 0.0, 34.0)).inner.clicked() {
                    self.updater = Updater::Checking(crate::update::start_check(self.config.github_token.clone()), true);
                    self.update_later = false;
                }
            });
            let mut auto = !self.config.no_update_check;
            if ui.checkbox(&mut auto, "Check for updates when the app starts").changed() {
                self.config.no_update_check = !auto;
                self.config.save();
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new("GitHub token (optional)").color(MUTED));
                let r = ui.add(TextEdit::singleline(&mut self.config.github_token).password(true).hint_text("github_pat_...").desired_width(320.0));
                if r.changed() {
                    self.config.save();
                }
            });
            ui.label(
                RichText::new(format!(
                    "Updates come from the newest release of github.com/{}. A token is only needed while that repo is private (a fine-grained token with Contents: read only). It is kept as plain text in the settings file.",
                    crate::update::REPO
                ))
                .size(12.5)
                .color(MUTED),
            );
            section(ui, "About");
            ui.label(RichText::new(format!("Fire Maker for Minecraft Bedrock {}", env!("CARGO_PKG_VERSION"))).color(TEXT));
            ui.label(RichText::new("Not an official Minecraft product. Not approved by or connected to Mojang or Microsoft.").size(12.5).color(MUTED));
        });
    }

    // ---------------------------------------------------------------- editors

    fn editor_view(&mut self, ui: &mut Ui, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let view = std::mem::replace(&mut self.view, View::Home);
        let view = match view {
            View::Blockbench(mut editor) => {
                ui.add_space(8.0);
                let mut back_to_editor = false;
                let mut import_updated = false;
                ui.horizontal_wrapped(|ui| {
                    if button(ui, Look::Outline, Some(Icon::Back), "Back to model editor", 0.0, 36.0).clicked() {
                        back_to_editor = true;
                    }
                    if button(ui, Look::Ghost, Some(Icon::Up), "Reload Blockbench", 0.0, 36.0).clicked() {
                        if let Some(webview) = self.blockbench.as_mut() {
                            webview.reload();
                        }
                    }
                    if button(ui, Look::Outline, Some(Icon::Import), "Import updated model", 0.0, 36.0)
                        .on_hover_text("After exporting a Bedrock .geo.json file from Blockbench, import it here to update this entity.")
                        .clicked()
                    {
                        import_updated = true;
                    }
                    ui.label(RichText::new("Blockbench is running inside Fire Maker.").size(12.5).color(MUTED));
                });
                if back_to_editor {
                    self.view = View::Part(editor);
                    return;
                }
                if import_updated {
                    if let Some(path) = rfd::FileDialog::new().add_filter("Blockbench Bedrock model", &["json"]).pick_file() {
                        let texture_path = rfd::FileDialog::new().add_filter("Model texture (optional)", &["png"]).pick_file();
                        if let (Some(addon), PartDef::Entity(entity)) = (self.ws.as_ref().and_then(|ws| ws.get(&editor.slug)).cloned(), &mut editor.draft) {
                            match crate::editor::replace_model_from_file(&addon, entity, &path, texture_path.as_deref()) {
                                Ok((bones, size)) => {
                                    editor.geo_bones = bones;
                                    editor.geo_size = size;
                                    if let Some((_, painter)) = editor.painters.first_mut() {
                                        if let Some(texture) = texture_path.as_ref() {
                                            if let Ok(bytes) = std::fs::read(texture) {
                                                if let Some(px) = art::Pixels::from_png(&bytes) {
                                                    painter.replace_with(px);
                                                }
                                            }
                                        } else {
                                            painter.resize(size[0] as usize, size[1] as usize);
                                        }
                                    }
                                    editor.error = None;
                                    self.toast(ctx, "Updated the model in this add-on.", false);
                                }
                                Err(error) => {
                                    editor.error = Some(error.clone());
                                    self.toast(ctx, error, true);
                                }
                            }
                        } else {
                            self.toast(ctx, "The active editor is not an entity model.", true);
                        }
                    }
                }
                ui.add_space(8.0);
                if let Some(webview) = self.blockbench.as_mut() {
                    let size = ui.available_size();
                    let _response = webview.ui(ui, size);
                    if self.blockbench_script.is_some() {
                        match webview.status() {
                            egui_webview::PageStatus::Loading { .. } => self.blockbench_script_seen_loading = true,
                            egui_webview::PageStatus::Loaded { url } if self.blockbench_script_seen_loading && url.host_str() == Some("web.blockbench.net") => {
                                if let Some(script) = self.blockbench_script.take() {
                                    webview.evaluate_script(egui_webview::JavaScript(script));
                                }
                            }
                            _ => {}
                        }
                        ctx.request_repaint_after(std::time::Duration::from_millis(200));
                    }
                } else {
                    Frame::NONE.fill(SURFACE).stroke(Stroke::new(1.0, BORDER)).corner_radius(12).inner_margin(Margin::same(18)).show(ui, |ui| {
                        ui.label(RichText::new("Embedded Blockbench is unavailable in this build.").strong().color(TEXT));
                        ui.add_space(6.0);
                        ui.label(RichText::new(self.blockbench_error.as_deref().unwrap_or("The browser engine could not be started.")).color(MUTED));
                        ui.add_space(10.0);
                        if button(ui, Look::Outline, Some(Icon::Back), "Return to model editor", 0.0, 34.0).clicked() {
                            back_to_editor = true;
                        }
                    });
                    if back_to_editor {
                        self.view = View::Part(editor);
                        return;
                    }
                }
                self.view = View::Blockbench(editor);
                return;
            }
            other => other,
        };
        let slug = match &view {
            View::Part(e) => e.slug.clone(),
            View::Pack(p) => p.slug.clone(),
            View::Files(f) => f.slug.clone(),
            View::Picker(p) => p.slug.clone(),
            View::Blockbench(e) => e.slug.clone(),
            View::Home => return,
        };
        let Some(addon) = self.ws.as_ref().and_then(|w| w.get(&slug)).cloned() else { return };
        // The item pickers show this add-on's own textures.
        {
            let own: HashMap<String, PathBuf> = addon
                .meta
                .parts(Part::Item)
                .into_iter()
                .chain(addon.meta.parts(Part::Block))
                .filter_map(|d| addon.first_picture(&d).map(|p| (format!("{}:{}", addon.meta.namespace, d.id()), p)))
                .collect();
            let mut st = crate::gameart::store();
            if st.own != own {
                st.own = own;
            }
        }
        ui.add_space(10.0);
        let mut view = view;
        let mut open_blockbench: Option<PathBuf> = None;
        match &mut view {
            View::Part(ed) => match ed.ui(ui, &addon) {
                EditorAction::None => {}
                EditorAction::Close => actions.push(Action::Home),
                EditorAction::Delete => {
                    if let Some(id) = ed.old_id.clone() {
                        actions.push(Action::Dialog(Dialog::ConfirmDeletePart(slug.clone(), ed.draft.part(), id)));
                    }
                }
                EditorAction::Detach => {
                    if let Some(id) = ed.old_id.clone() {
                        actions.push(Action::Dialog(Dialog::ConfirmDetach(slug.clone(), ed.draft.part(), id)));
                    }
                }
                EditorAction::OpenBlockbench(path) => {
                    open_blockbench = Some(path);
                }
                EditorAction::Save => {
                    let Some(ws) = self.ws.as_mut() else { return };
                    let had_scripts = addon.meta.scripts;
                    // A texture painted on gets a picture of its own, instead of pointing at the game's.
                    for (label, painter) in &ed.painters {
                        if painter.dirty {
                            crate::project::clear_game_ref(&mut ed.draft, label);
                        }
                    }
                    match ws.save_part(&slug, ed.old_id.as_deref(), ed.draft.clone()) {
                        Ok(new_id) => {
                            let saved = ws.get(&slug).cloned();
                            if let Some(a) = saved {
                                let def = a.meta.get_part(ed.draft.part(), &new_id).unwrap_or_else(|| ed.draft.clone());
                                // Write painted textures where the saved part keeps them.
                                let paths = a.textures_of(&def);
                                let mut tex_error = None;
                                for (label, painter) in &mut ed.painters {
                                    if let Some((_, path)) = paths.iter().find(|(l, _)| l == label) {
                                        // New parts: write what the painter shows, painted or not,
                                        // unless it still points at the game's own picture.
                                        let game = crate::project::game_ref(&def, label).is_some();
                                        if painter.dirty || (ed.old_id.is_none() && !game) {
                                            let _ = std::fs::create_dir_all(path.parent().unwrap());
                                            if let Err(e) = crate::safety::write_atomic(path, painter.px.png()) {
                                                tex_error = Some(e.to_string());
                                            }
                                        }
                                        painter.mark_saved();
                                    }
                                }
                                ed.old_id = Some(new_id);
                                crate::gameart::forget_icons();
                                ed.draft = def.clone();
                                ed.saved = def;
                                ed.id_edited = true;
                                ed.error = tex_error.map(|e| format!("Saved, but a texture couldn't be written: {e}"));
                                self.issue_counts.remove(&slug);
                                if !had_scripts && a.meta.scripts {
                                    self.toast(ctx, "Saved. Scripts are now on for this add-on, for the item's ability.", false);
                                } else {
                                    self.toast(ctx, "Saved", false);
                                }
                            }
                        }
                        Err(e) => ed.error = Some(e),
                    }
                }
            },
            View::Pack(pe) => {
                let icon = self.image(ctx, &addon.pack_icon()).map(|t| t.id());
                match pe.ui(ui, icon) {
                    PackAction::None => {}
                    PackAction::Close => actions.push(Action::Home),
                    PackAction::ImportIcon => {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg"]).pick_file() {
                            match std::fs::read(&p) {
                                Ok(bytes) => {
                                    if let Some(ws) = self.ws.as_mut() {
                                        let r = ws.set_pack_icon(&slug, &bytes);
                                        self.report(ctx, r, "Pack icon changed");
                                    }
                                }
                                Err(e) => self.toast(ctx, e.to_string(), true),
                            }
                        }
                    }
                    PackAction::Save => {
                        if let Some(ws) = self.ws.as_mut() {
                            let r = ws.save_settings(&slug, &pe.draft);
                            if let Some(a) = ws.get(&slug) {
                                if r.is_ok() {
                                    *pe = PackEditor::new(a);
                                }
                            }
                            self.report(ctx, r, "Saved");
                        }
                    }
                }
            }
            View::Files(fv) => match fv.ui(ui, &addon) {
                FilesAction::None => {}
                FilesAction::Changed(msg) => {
                    if let Some(ws) = self.ws.as_mut() {
                        let _ = ws.reload();
                    }
                    self.issue_counts.remove(&slug);
                    self.toast(ctx, msg, false);
                }
                FilesAction::Error(e) => self.toast(ctx, e, true),
            },
            View::Picker(st) => self.picker(ui, ctx, st, actions),
            View::Blockbench(_) | View::Home => {}
        }
        // Move the current entity editor into the Blockbench workspace without losing its state.
        match (open_blockbench, view) {
            (Some(path), View::Part(editor)) => {
                let skin = editor.painters.first().map(|(_, p)| p.px.png());
                self.load_blockbench_model(&path, skin, ctx);
                self.view = View::Blockbench(editor);
            }
            (_, other) => {
                if matches!(self.view, View::Home) {
                    self.view = other;
                }
            }
        }
    }

    // ---------------------------------------------------------------- dialogs

    fn dialogs(&mut self, ctx: &egui::Context) {
        let mut dialog = std::mem::replace(&mut self.dialog, Dialog::None);
        let mut keep = true;
        let mut next: Option<Dialog> = None;
        let mut actions = vec![];
        let folders = self.ws.as_ref().map(|w| w.folders.clone()).unwrap_or_default();
        let addons: Vec<(String, String)> =
            self.ws.as_ref().map(|w| w.addons.iter().map(|a| (a.slug.clone(), a.meta.name.clone())).collect()).unwrap_or_default();
        let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter));
        let name_of = |slug: &str| addons.iter().find(|a| a.0 == slug).map(|a| a.1.clone()).unwrap_or_default();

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
                let resp = if resp.is_none() && enter && !form.name.trim().is_empty() { Some(true) } else { resp };
                match resp {
                    Some(true) => {
                        let form = form.clone();
                        if let Some(ws) = self.ws.as_mut() {
                            match ws.create_addon(&form) {
                                Ok(slug) => {
                                    if !form.author.trim().is_empty() && form.author.trim() != self.config.author {
                                        self.config.author = form.author.trim().to_string();
                                        self.config.save();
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
            Dialog::Tick(slug, new_fn) => {
                let addon = self.ws.as_ref().and_then(|w| w.get(slug)).cloned();
                let ticks = addon.as_ref().map(|a| a.tick_functions()).unwrap_or_default();
                let title = format!("Tick Json: {}", addon.as_ref().map(|a| a.meta.name.clone()).unwrap_or_default());
                let mut add = false;
                let resp = modal(ctx, "tick", &title, |ui| {
                    ui.label(
                        RichText::new("These functions run every game tick (20 times a second). They live in BP/functions. Edit them in the Files view.")
                            .size(12.5)
                            .color(MUTED),
                    );
                    ui.add_space(6.0);
                    if ticks.is_empty() {
                        ui.label(RichText::new("None yet.").color(MUTED));
                    }
                    for t in &ticks {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{t}.mcfunction")).font(FontId::monospace(13.5)).color(TEXT));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(ui, Icon::Trash, 26.0, false, false, "Stop running it every tick").clicked() {
                                    if let Some(ws) = self.ws.as_mut() {
                                        let _ = ws.remove_tick_function(slug, t);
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
                    ui.horizontal(|ui| {
                        let files = button(ui, Look::Ghost, Some(Icon::Code), "Open in Files", 0.0, 36.0).clicked();
                        let done = button(ui, Look::Ghost, None, "Done", 90.0, 36.0).clicked();
                        if files {
                            Some(true)
                        } else if done {
                            Some(false)
                        } else {
                            None
                        }
                    })
                    .inner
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
                match resp {
                    Some(true) => {
                        actions.push(Action::Files(slug.clone()));
                        keep = false;
                    }
                    Some(false) => keep = false,
                    None => {}
                }
            }
            Dialog::ConfirmDelete(slug) => {
                let resp = confirm(
                    ctx,
                    "confirm_delete",
                    &format!("Delete {}?", name_of(slug)),
                    "The add-on moves to Recently deleted in Manage, where you can bring it back for 30 days. Files you already exported stay.",
                    "Delete",
                );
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
                let resp = confirm(
                    ctx,
                    "confirm_delete_folder",
                    &format!("Remove folder {name}?"),
                    "The add-ons inside are kept and go back to the main screen.",
                    "Remove",
                );
                match resp {
                    Some(true) => {
                        actions.push(Action::DeleteFolderNow(name.clone()));
                        keep = false;
                    }
                    Some(false) => keep = false,
                    None => {}
                }
            }
            Dialog::ConfirmDeletePart(slug, part, id) => {
                let resp = confirm(
                    ctx,
                    "confirm_delete_part",
                    &format!("Delete {} {id}?", part.name().to_lowercase()),
                    "Its files are removed from the add-on. Its textures stay in the resource pack. You can't undo this.",
                    "Delete",
                );
                match resp {
                    Some(true) => {
                        actions.push(Action::Force(Box::new(Action::DeletePartNow(slug.clone(), *part, id.clone()))));
                        keep = false;
                    }
                    Some(false) => keep = false,
                    None => {}
                }
            }
            Dialog::ConfirmDetach(slug, part, id) => {
                let resp = confirm(
                    ctx,
                    "confirm_detach",
                    &format!("Edit {id} as files?"),
                    "The form for this part goes away and its files stay as they are. From then on you change them by hand in the Files view. Do this when you need something the form can't do.",
                    "Edit as files",
                );
                match resp {
                    Some(true) => {
                        actions.push(Action::Force(Box::new(Action::DetachNow(slug.clone(), *part, id.clone()))));
                        keep = false;
                    }
                    Some(false) => keep = false,
                    None => {}
                }
            }
            Dialog::ExportName(slug, name, description) => {
                let resp = modal(ctx, "export_name", "Export add-on", |ui| {
                    field(ui, "Name of your add-on", name, "My Ruby Mod", true);
                    field(ui, "Description (optional)", description, "What does it add?", false);
                    ui.label(RichText::new("Makes a .mcaddon file you can open in Minecraft or share.").size(12.5).color(MUTED));
                    dialog_buttons(ui, "Export")
                });
                let resp = if resp.is_none() && enter && !name.trim().is_empty() { Some(true) } else { resp };
                match resp {
                    Some(true) if name.trim().is_empty() => self.toast(ctx, "Type a name for the add-on first.", true),
                    Some(true) => {
                        if let Some(ws) = self.ws.as_mut() {
                            if let Some(mut m) = ws.get(slug).map(|a| a.meta.clone()) {
                                m.name = name.trim().to_string();
                                m.description = description.trim().to_string();
                                match ws.save_settings(slug, &m) {
                                    Ok(()) => {
                                        actions.push(Action::ExportNow(slug.clone()));
                                        keep = false;
                                    }
                                    Err(e) => self.toast(ctx, e, true),
                                }
                            }
                        }
                    }
                    Some(false) => keep = false,
                    None => {}
                }
            }
            Dialog::Manager(slug, which) => {
                let addon = self.ws.as_ref().and_then(|w| w.get(slug)).cloned();
                let Some(addon) = addon else {
                    self.dialog = Dialog::None;
                    return;
                };
                let ns = addon.meta.namespace.clone();
                let defs: Vec<PartDef> = match which {
                    Some(p) => addon.meta.parts(*p),
                    None => addon.meta.parts(Part::Block).into_iter().chain(addon.meta.parts(Part::Entity)).collect(),
                };
                let texs: Vec<Option<TextureId>> = defs.iter().map(|d| addon.first_picture(d).and_then(|p| self.image(ctx, &p)).map(|t| t.id())).collect();
                let title = match which {
                    Some(Part::Item) => "Items manager",
                    Some(Part::Block) => "Block manager",
                    Some(Part::Entity) => "Mob manager",
                    Some(Part::Recipe) => "Recipe manager",
                    None => "Drop item manager",
                };
                let resp = modal_w(ctx, "manager", title, 520.0, |ui| {
                    if defs.is_empty() {
                        ui.label(RichText::new("Nothing here yet.").color(MUTED));
                    }
                    ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        for (d, t) in defs.iter().zip(&texs) {
                            if which.is_none() {
                                let drops = match d {
                                    PartDef::Block(b) => match b.drops.as_str() {
                                        "item" => format!("drops {} to {} {}", b.drop_min, b.drop_max, b.drop_item),
                                        "nothing" => "drops nothing".into(),
                                        _ => "drops itself".into(),
                                    },
                                    PartDef::Entity(x) => {
                                        let n = x.drops.iter().filter(|d| !d.item.trim().is_empty()).count();
                                        if n == 0 {
                                            "drops nothing".into()
                                        } else {
                                            format!("drops {n} kinds of item")
                                        }
                                    }
                                    _ => String::new(),
                                };
                                ui.label(RichText::new(drops).size(12.5).color(MUTED));
                            }
                            if part_row(ui, d, *t, &ns) {
                                actions.push(Action::Edit(slug.clone(), d.part(), d.id().to_string()));
                                keep = false;
                            }
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if button(ui, Look::Filled, Some(Icon::Plus), "Add new", 0.0, 36.0).clicked() {
                            return Some(true);
                        }
                        if button(ui, Look::Ghost, None, "Close", 90.0, 36.0).clicked() {
                            return Some(false);
                        }
                        None
                    })
                    .inner
                });
                match resp {
                    Some(true) => {
                        actions.push(Action::AddTo(slug.clone(), which.unwrap_or(Part::Block)));
                        keep = false;
                    }
                    Some(false) => keep = false,
                    None => {}
                }
            }
            Dialog::PickExport | Dialog::PickFor(_) => {
                let title = match &dialog {
                    Dialog::PickExport => "Which add-on do you want to export?".to_string(),
                    Dialog::PickFor(Some(part)) => format!("Add the {} to which add-on?", part.name().to_lowercase()),
                    _ => "Edit Tick Json for which add-on?".to_string(),
                };
                let mut picked = None;
                let resp = modal(ctx, "pick", &title, |ui| {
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
                    match &dialog {
                        Dialog::PickExport => actions.push(Action::Export(slug)),
                        Dialog::PickFor(Some(part)) => actions.push(Action::AddTo(slug, *part)),
                        _ => next = Some(Dialog::Tick(slug, String::new())),
                    }
                } else if resp == Some(false) {
                    keep = false;
                }
            }
            Dialog::Exported(path) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                let resp = modal(ctx, "exported", "Exported!", |ui| {
                    ui.label(RichText::new(&name).font(FontId::monospace(14.0)).color(accent()));
                    ui.label(
                        RichText::new("Open it and Minecraft imports both packs. Then turn on the behavior pack in your world's settings.")
                            .color(Color32::from_gray(210)),
                    );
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
            Dialog::Issues(slug, list) => {
                let title = if list.is_empty() { "No problems found".to_string() } else { format!("{} needs a look", name_of(slug)) };
                let resp = modal(ctx, "issues", &title, |ui| {
                    if list.is_empty() {
                        ui.label("Every file reads fine and nothing is missing that the checks look for.");
                    } else {
                        ui.label(
                            RichText::new("The .mcaddon was still made, but fix these first or Minecraft may not load the add-on.").size(12.5).color(MUTED),
                        );
                    }
                    ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                        for i in list.iter() {
                            ui.horizontal_top(|ui| {
                                ui.label(RichText::new(if i.error { "●" } else { "○" }).color(if i.error { DANGER } else { accent() }));
                                ui.add(egui::Label::new(RichText::new(&i.text).color(TEXT)).wrap());
                            });
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if !list.is_empty() && button(ui, Look::Ghost, Some(Icon::Code), "Open Files", 0.0, 34.0).clicked() {
                            return Some(true);
                        }
                        if button(ui, Look::Ghost, None, "Close", 80.0, 34.0).clicked() {
                            return Some(false);
                        }
                        None
                    })
                    .inner
                });
                match resp {
                    Some(true) => {
                        actions.push(Action::Files(slug.clone()));
                        keep = false;
                    }
                    Some(false) => keep = false,
                    None => {}
                }
            }
            Dialog::Backups(slug) => {
                let list = self.ws.as_ref().map(|w| w.backups(slug)).unwrap_or_default();
                let resp = modal(ctx, "backups", &format!("Backups of {}", name_of(slug)), |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new("Fire Maker keeps a copy of this add-on before you delete a part, replace a model, restore, or let the AI change it, and now and then while you save. The newest 15 are kept.")
                                .color(MUTED),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    let mut out = None;
                    if list.is_empty() {
                        ui.label(RichText::new("No backups yet.").color(TEXT));
                    }
                    ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for b in &list {
                            ui.horizontal(|ui| {
                                let reason = if b.reason.is_empty() { "backup".to_string() } else { b.reason.clone() };
                                ui.label(RichText::new(crate::safety::ago(b.when)).color(TEXT).strong());
                                ui.label(RichText::new(format!("{reason} · {} KB", b.size.div_ceil(1024))).color(MUTED));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if button(ui, Look::Outline, Some(Icon::Undo), "Restore", 0.0, 30.0)
                                        .on_hover_text("Bring the add-on back to this copy")
                                        .clicked()
                                    {
                                        out = Some(Action::Dialog(Dialog::ConfirmRestore(slug.clone(), b.path.clone(), crate::safety::ago(b.when))));
                                    }
                                });
                            });
                            ui.separator();
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if button(ui, Look::Filled, Some(Icon::Save), "Back up now", 0.0, 34.0).clicked() {
                            out = Some(Action::BackupNow(slug.clone()));
                        }
                        if button(ui, Look::Ghost, None, "Close", 90.0, 34.0).clicked() {
                            out = Some(Action::Dialog(Dialog::None));
                        }
                    });
                    out
                });
                if let Some(a) = resp {
                    actions.push(a);
                }
            }
            Dialog::ConfirmRestore(slug, zip, when) => {
                let resp = confirm(
                    ctx,
                    "confirm_restore",
                    &format!("Restore {} to the copy from {when}?", name_of(slug)),
                    "Its files go back to how they were then. The add-on as it is now is backed up first, so you can change your mind.",
                    "Restore",
                );
                match resp {
                    Some(true) => {
                        actions.push(Action::RestoreBackup(slug.clone(), zip.clone()));
                        keep = false;
                    }
                    Some(false) => keep = false,
                    None => {}
                }
            }
            Dialog::Crashed(details) => {
                let mut copy = false;
                let resp = modal_w(ctx, "crashed", "Fire Maker closed unexpectedly", 520.0, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Something went wrong last time and the app closed. Your add-ons are saved as you work, and Manage > Backups has earlier copies if anything looks wrong. A part you were editing but hadn't saved may need to be made again.",
                            )
                            .color(TEXT),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    ui.label(RichText::new("What was written down when it happened:").size(12.5).color(MUTED));
                    ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(details.as_str()).monospace().size(12.0).color(MUTED)).wrap());
                    });
                    ui.add_space(8.0);
                    let mut done = None;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, Look::Filled, None, "OK", 90.0, 36.0).clicked() {
                            done = Some(true);
                        }
                        if button(ui, Look::Ghost, None, "Copy details", 0.0, 36.0).on_hover_text("To paste into a bug report").clicked() {
                            copy = true;
                        }
                    });
                    done
                });
                if copy {
                    ctx.copy_text(details.clone());
                }
                if resp.is_some() {
                    keep = false;
                }
            }
            Dialog::Welcome => {
                let resp = modal_w(ctx, "welcome", "Welcome to Fire Maker", 520.0, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new("Make your own Minecraft Bedrock add-ons: new items, weapons, armor, blocks, mobs and recipes. You pick things from pictures and change them with switches, so you don't need to write any code.")
                                .color(TEXT),
                        )
                        .wrap(),
                    );
                    ui.add_space(10.0);
                    for (n, title, text) in [
                        ("1", "Add things", "Choose an item, block or mob from the pictures, then change its name, look and powers."),
                        ("2", "Test in game", "One button puts your add-on in Minecraft on this PC so you can try it in a world."),
                        ("3", "Share it", "Export makes a .mcaddon file. Opening it on any device adds it to Minecraft."),
                    ] {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 14.0, accent());
                            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, n, FontId::proportional(15.0), Color32::BLACK);
                            ui.vertical(|ui| {
                                ui.label(RichText::new(title).color(TEXT).strong());
                                ui.add(egui::Label::new(RichText::new(text).color(MUTED).size(13.0)).wrap());
                            });
                        });
                        ui.add_space(6.0);
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Fire Maker keeps a backup before big changes, and deleted add-ons can be brought back for 30 days.")
                            .color(MUTED)
                            .size(12.5),
                    );
                    ui.add_space(12.0);
                    let mut out = None;
                    ui.horizontal(|ui| {
                        if button(ui, Look::Filled, Some(Icon::Plus), "Make my first item", 0.0, 40.0).clicked() {
                            out = Some(1);
                        }
                        if button(ui, Look::Outline, Some(Icon::Sparkle), "Make with AI", 0.0, 40.0).clicked() {
                            out = Some(2);
                        }
                        if button(ui, Look::Ghost, None, "Look around first", 0.0, 40.0).clicked() {
                            out = Some(3);
                        }
                    });
                    out
                });
                if let Some(choice) = resp {
                    self.config.welcomed = true;
                    self.config.save();
                    keep = false;
                    match choice {
                        1 => actions.push(Action::NewAddonNow),
                        2 => next = Some(Dialog::Ai(String::new())),
                        _ => {}
                    }
                }
            }
            Dialog::MaterialSet(slug, form) => {
                let resp = modal(ctx, "material_set", "Make a material set", |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new("One new material and everything made from it, with textures in its colour and crafting recipes.").color(MUTED),
                        )
                        .wrap(),
                    );
                    ui.add_space(6.0);
                    field(ui, "Material name", &mut form.name, "Ruby", true);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Colour").color(MUTED));
                        let c = crate::art::parse_hex(&form.color);
                        let mut rgb = [c[0], c[1], c[2]];
                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                            form.color = format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
                        }
                        ui.add_space(16.0);
                        ui.label(RichText::new("Strong as").color(MUTED));
                        egui::ComboBox::from_id_salt("set_strength")
                            .selected_text(match form.strength.as_str() {
                                "iron" => "Iron",
                                "netherite" => "Netherite",
                                _ => "Diamond",
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut form.strength, "iron".to_string(), "Iron");
                                ui.selectable_value(&mut form.strength, "diamond".to_string(), "Diamond");
                                ui.selectable_value(&mut form.strength, "netherite".to_string(), "Netherite");
                            });
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("The material is a").color(MUTED));
                        ui.radio_value(&mut form.material, "gem".to_string(), "gem");
                        ui.radio_value(&mut form.material, "ingot".to_string(), "ingot");
                    });
                    ui.add_space(4.0);
                    ui.checkbox(&mut form.tools, "Tools: pickaxe, axe, shovel and hoe");
                    ui.checkbox(&mut form.sword, "Sword");
                    ui.checkbox(&mut form.armor, "Armor: helmet, chestplate, leggings and boots");
                    ui.checkbox(&mut form.ore, "Ore block that drops the material");
                    dialog_buttons(ui, "Make it")
                });
                match resp {
                    Some(true) => {
                        actions.push(Action::MakeSet(slug.clone(), form.clone()));
                        keep = false;
                    }
                    Some(false) => keep = false,
                    None => {}
                }
            }
            Dialog::Deleted => {
                let list = self.ws.as_ref().map(|w| w.deleted()).unwrap_or_default();
                let resp = modal(ctx, "deleted", "Recently deleted", |ui| {
                    ui.add(egui::Label::new(RichText::new("Deleted add-ons stay here for 30 days, then they're removed for good.").color(MUTED)).wrap());
                    ui.add_space(8.0);
                    let mut out = None;
                    if list.is_empty() {
                        ui.label(RichText::new("Nothing has been deleted.").color(TEXT));
                    }
                    ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for d in &list {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&d.name).color(TEXT).strong());
                                ui.label(RichText::new(format!("deleted {}", crate::safety::ago(d.when))).color(MUTED));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if button(ui, Look::Outline, Some(Icon::Undo), "Bring back", 0.0, 30.0).clicked() {
                                        out = Some(Action::RestoreDeleted(d.path.clone()));
                                    }
                                });
                            });
                            ui.separator();
                        }
                    });
                    ui.add_space(8.0);
                    if button(ui, Look::Ghost, None, "Close", 90.0, 34.0).clicked() {
                        out = Some(Action::Dialog(Dialog::None));
                    }
                    out
                });
                if let Some(a) = resp {
                    actions.push(a);
                }
            }
            Dialog::Message(title, text) => {
                let resp = modal(ctx, "message", title, |ui| {
                    ui.add(egui::Label::new(RichText::new(text.as_str()).color(Color32::from_gray(220))).wrap());
                    ui.add_space(8.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| button(ui, Look::Filled, None, "OK", 80.0, 34.0).clicked()).inner.then_some(false)
                });
                if resp.is_some() || enter {
                    keep = false;
                }
            }
            Dialog::Ai(prompt) => {
                let target = self.current_slug().map(|s| name_of(&s));
                let has_key = self.config.ai_ready();
                let setup = self.config.ai_setup();
                let using = format!("{} · {}", self.config.provider().name, if setup.model.is_empty() { "no model picked" } else { &setup.model });
                let mut to_settings = false;
                let mut start = false;
                let mut reset = false;
                let mut close = false;
                let mut undo = false;
                let mut arm = false;
                let run = self.ai.as_ref();
                let busy = run.is_some_and(|r| r.end.is_none());
                modal_w(ctx, "ai", "Make with AI", 560.0, |ui| {
                    match run {
                        None => {
                            ui.label(RichText::new("Describe what you want, in your own words. The AI makes it with this app's tools.").color(MUTED));
                            ui.add_space(6.0);
                            let r = ui.add(
                                TextEdit::multiline(prompt)
                                    .hint_text("Like: a fire sword that sets mobs on fire, made from blaze rods and diamonds")
                                    .desired_rows(4)
                                    .desired_width(f32::INFINITY)
                                    .margin(vec2(10.0, 8.0)),
                            );
                            if ui.memory(|m| m.focused().is_none()) {
                                r.request_focus();
                            }
                            ui.add_space(4.0);
                            let where_to = match &target {
                                Some(n) => format!("It goes into {n}."),
                                None => "It makes a new add-on.".to_string(),
                            };
                            ui.label(RichText::new(where_to).size(12.5).color(MUTED));
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("Using {using}")).size(12.5).color(MUTED));
                                if ui.link(RichText::new("Change").size(12.5)).clicked() {
                                    to_settings = true;
                                }
                            });
                            if !has_key {
                                ui.label(
                                    RichText::new(
                                        "Add an API key and pick a model in Settings, under AI helper, first. Each request costs a little on that account.",
                                    )
                                    .size(12.5)
                                    .color(accent()),
                                );
                            }
                            ui.add_space(8.0);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let ready = !prompt.trim().is_empty() && has_key;
                                if ui.add_enabled_ui(ready, |ui| button(ui, Look::Filled, Some(Icon::Sparkle), "Make it", 120.0, 36.0)).inner.clicked() {
                                    start = true;
                                }
                                if button(ui, Look::Ghost, None, "Cancel", 90.0, 36.0).clicked() {
                                    close = true;
                                }
                            });
                        }
                        Some(r) => {
                            if r.steps.is_empty() && busy {
                                ui.label(RichText::new("Reading the templates...").color(MUTED));
                            }
                            ScrollArea::vertical().max_height(260.0).auto_shrink([false, true]).show(ui, |ui| {
                                for (st, ok) in &r.steps {
                                    ui.horizontal(|ui| {
                                        let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                                        if *ok {
                                            paint_icon(ui.painter(), Icon::Check, rect, accent());
                                        } else {
                                            ui.painter().text(rect.center(), Align2::CENTER_CENTER, "!", egui::FontId::proportional(14.0), DANGER);
                                        }
                                        ui.label(RichText::new(st).color(if *ok { TEXT } else { DANGER }));
                                    });
                                }
                            });
                            ui.add_space(6.0);
                            match &r.end {
                                None => {
                                    ui.horizontal(|ui| {
                                        ui.add(egui::Spinner::new().color(accent()));
                                        ui.label(RichText::new("Working. You can hide this and keep going.").color(MUTED));
                                    });
                                }
                                Some(Ok(t)) => {
                                    ui.add(egui::Label::new(RichText::new(t.trim()).color(Color32::from_gray(225))).wrap());
                                }
                                Some(Err(e)) => {
                                    ui.add(egui::Label::new(RichText::new(e.as_str()).color(DANGER)).wrap());
                                }
                            }
                            if let Some((text, ok)) = &r.checked {
                                ui.add_space(4.0);
                                ui.add(egui::Label::new(RichText::new(text).size(12.5).color(if *ok { MUTED } else { DANGER })).wrap());
                            }
                            ui.add_space(8.0);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if busy {
                                    if button(ui, Look::Filled, None, "Hide", 90.0, 36.0).clicked() {
                                        close = true;
                                    }
                                    let stopping = r.stop.load(std::sync::atomic::Ordering::Relaxed);
                                    if ui
                                        .add_enabled_ui(!stopping, |ui| {
                                            button(ui, Look::Ghost, None, if stopping { "Stopping..." } else { "Stop" }, 110.0, 36.0)
                                        })
                                        .inner
                                        .on_hover_text("Stops before its next step. What it made so far stays.")
                                        .clicked()
                                    {
                                        r.stop.store(true, std::sync::atomic::Ordering::Relaxed);
                                    }
                                } else {
                                    if button(ui, Look::Filled, None, "Done", 90.0, 36.0).clicked() {
                                        reset = true;
                                        close = true;
                                    }
                                    if button(ui, Look::Ghost, Some(Icon::Sparkle), "Make something else", 0.0, 36.0).clicked() {
                                        reset = true;
                                    }
                                    if r.undo.is_some() {
                                        let label = if r.undo_armed { "Click again to undo" } else { "Undo these changes" };
                                        let hint = match &r.undo {
                                            Some(AiUndo::Restore(..)) => {
                                                "Puts the add-on back as it was before the AI helper started. A backup of the current state is kept."
                                            }
                                            _ => "Moves the add-on the AI helper made to Recently deleted.",
                                        };
                                        if button(ui, Look::Ghost, Some(Icon::Undo), label, 0.0, 36.0).on_hover_text(hint).clicked() {
                                            if r.undo_armed {
                                                undo = true;
                                            } else {
                                                arm = true;
                                            }
                                        }
                                    }
                                }
                            });
                        }
                    }
                    None::<bool>
                });
                if start {
                    let text = std::mem::take(prompt);
                    self.start_ai(text);
                }
                if to_settings {
                    self.tab = Tab::Settings;
                    self.view = View::Home;
                    close = true;
                }
                if arm {
                    if let Some(r) = self.ai.as_mut() {
                        r.undo_armed = true;
                    }
                }
                if undo {
                    self.undo_ai(ctx);
                }
                if reset {
                    self.ai = None;
                }
                if close {
                    keep = false;
                }
            }
            Dialog::Leave(_) => {
                let resp = confirm(ctx, "leave", "Leave without saving?", "You have changes that aren't saved yet.", "Leave");
                match resp {
                    Some(true) => {
                        if let Dialog::Leave(a) = std::mem::replace(&mut dialog, Dialog::None) {
                            actions.push(Action::Force(a));
                        }
                        keep = false;
                    }
                    Some(false) => keep = false,
                    None => {}
                }
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !matches!(dialog, Dialog::None) {
            if matches!(dialog, Dialog::Welcome) {
                self.config.welcomed = true;
                self.config.save();
            }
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

/// A full description of an add-on for sharing, written from its parts.
pub fn describe(a: &Addon) -> String {
    let m = &a.meta;
    let mut s = format!("# {}\n\n", m.name);
    if !m.description.is_empty() {
        s.push_str(&format!("{}\n\n", m.description));
    }
    let mut lines = vec![];
    if !m.items.is_empty() {
        let list: Vec<String> = m
            .items
            .iter()
            .map(|i| {
                let mut extra = vec![];
                if i.damage > 0 {
                    extra.push(format!("{} damage", i.damage));
                }
                if i.durability > 0 {
                    extra.push(format!("{} uses", i.durability));
                }
                if i.food {
                    extra.push("food".into());
                }
                if extra.is_empty() {
                    i.display_name.clone()
                } else {
                    format!("{} ({})", i.display_name, extra.join(", "))
                }
            })
            .collect();
        lines.push(format!("- **Items:** {}", list.join(", ")));
    }
    if !m.blocks.is_empty() {
        let list: Vec<String> = m.blocks.iter().map(|b| if b.light > 0 { format!("{} (glows)", b.display_name) } else { b.display_name.clone() }).collect();
        lines.push(format!("- **Blocks:** {}", list.join(", ")));
    }
    if !m.entities.is_empty() {
        let list: Vec<String> = m
            .entities
            .iter()
            .map(|e| {
                let mut extra = vec![format!("{} health", e.health)];
                if e.hostile {
                    extra.push("hostile".into());
                }
                if e.spawn.enabled {
                    extra.push(format!(
                        "spawns in {}",
                        if e.spawn.biomes.is_empty() { "the world".into() } else { e.spawn.biomes.join(", ").replace('_', " ") }
                    ));
                }
                format!("{} ({})", e.display_name, extra.join(", "))
            })
            .collect();
        lines.push(format!("- **Mobs:** {}", list.join(", ")));
    }
    if !m.recipes.is_empty() {
        let crafting = m.recipes.iter().filter(|r| r.kind != RecipeKind::Furnace).count();
        let furnace = m.recipes.len() - crafting;
        let mut parts = vec![];
        if crafting > 0 {
            parts.push(format!("{crafting} crafting"));
        }
        if furnace > 0 {
            parts.push(format!("{furnace} furnace"));
        }
        lines.push(format!("- **Recipes:** {}", parts.join(" and ")));
    }
    if !lines.is_empty() {
        s.push_str("## What's inside\n\n");
        s.push_str(&lines.join("\n"));
        s.push_str("\n\n");
    }
    s.push_str("## How to install\n\nOpen the .mcaddon file and Minecraft imports it. Then edit your world and turn the add-on on under Behavior Packs.\n\n");
    s.push_str(&format!(
        "Version {} · Needs Minecraft {}.{}.{} or newer{}\n",
        m.version_string(),
        m.min_engine[0],
        m.min_engine[1],
        m.min_engine[2],
        if m.author.is_empty() { String::new() } else { format!(" · Made by {}", m.author) }
    ));
    s
}

fn nav_item(ui: &mut Ui, tab: Tab, tex: Option<TextureId>, active: bool, wide: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tab.title()));
    let p = ui.painter();
    if active {
        p.rect_filled(rect, 10.0, accent_a(26));
        p.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 10.0), vec2(3.0, 26.0)), 2.0, accent());
    } else if resp.hovered() {
        p.rect_filled(rect, 10.0, Color32::from_white_alpha(10));
    }
    let icon_c = if wide { pos2(rect.left() + 28.0, rect.center().y) } else { rect.center() };
    match (tab, tex) {
        (_, Some(t)) => {
            let img = Rect::from_center_size(icon_c, vec2(24.0, 24.0));
            p.image(t, img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), if active { Color32::WHITE } else { Color32::from_gray(170) });
        }
        (_, None) => paint_icon(p, Icon::Settings, Rect::from_center_size(icon_c, vec2(20.0, 20.0)), if active { accent() } else { MUTED }),
    }
    if wide {
        p.text(pos2(rect.left() + 52.0, rect.center().y), Align2::LEFT_CENTER, tab.title(), FontId::proportional(15.0), if active { TEXT } else { MUTED });
    }
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let resp = if wide { resp } else { resp.on_hover_text(tab.title()) };
    resp.clicked()
}

fn part_row(ui: &mut Ui, def: &PartDef, tex: Option<TextureId>, ns: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, def.display_name()));
    let p = ui.painter();
    p.rect_filled(rect, 10.0, if resp.hovered() { Color32::from_rgb(44, 44, 47) } else { Color32::from_rgb(36, 36, 38) });
    let icon = Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(28.0, 28.0));
    match tex {
        Some(t) if def.part() != Part::Entity => {
            p.image(t, icon, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        _ => paint_icon(
            p,
            match def.part() {
                Part::Entity => Icon::Pencil,
                Part::Recipe => Icon::List,
                _ => Icon::Grid,
            },
            icon.shrink(4.0),
            accent(),
        ),
    }
    let name = def.display_name();
    fit_text(
        p,
        pos2(rect.left() + 46.0, rect.center().y - 1.0),
        Align2::LEFT_BOTTOM,
        if name.is_empty() { def.id() } else { &name },
        FontId::proportional(14.0),
        TEXT,
        rect.width() - 70.0,
    );
    fit_text(
        p,
        pos2(rect.left() + 46.0, rect.center().y + 1.0),
        Align2::LEFT_TOP,
        &format!("{ns}:{}", def.id()),
        FontId::proportional(11.5),
        MUTED,
        rect.width() - 70.0,
    );
    paint_icon(
        p,
        Icon::Pencil,
        Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(14.0, 14.0)),
        if resp.hovered() { accent() } else { MUTED },
    );
    ui.add_space(2.0);
    resp.on_hover_text("Edit").on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn row_frame() -> Frame {
    Frame::NONE
        .fill(Color32::from_rgba_unmultiplied(36, 36, 38, 235))
        .corner_radius(12)
        .inner_margin(Margin::symmetric(12, 10))
        .stroke(Stroke::new(1.0, Color32::from_gray(52)))
}

/// Shows a dialog box. The closure returns Some(true) to confirm, Some(false) to cancel.
fn modal<T>(ctx: &egui::Context, id: &str, title: &str, body: impl FnOnce(&mut Ui) -> Option<T>) -> Option<T> {
    modal_w(ctx, id, title, 460.0, body)
}

fn modal_w<T>(ctx: &egui::Context, id: &str, title: &str, width: f32, body: impl FnOnce(&mut Ui) -> Option<T>) -> Option<T> {
    egui::Modal::new(Id::unique(id))
        .frame(Frame::NONE.fill(SURFACE).corner_radius(16).inner_margin(Margin::same(22)).stroke(Stroke::new(1.0, BORDER)))
        .show(ctx, |ui| {
            ui.set_width(width);
            heading(ui, title, 18.0);
            ui.add_space(10.0);
            body(ui)
        })
        .inner
}

/// Says which add-on folders couldn't be read, instead of hiding them, and how to fix them.
fn broken_banner(ui: &mut Ui, ws: &Workspace, actions: &mut Vec<Action>) {
    for (slug, why) in &ws.broken {
        Frame::NONE.fill(Color32::from_rgb(60, 32, 30)).corner_radius(10).inner_margin(Margin::same(12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(format!("The add-on in the folder \"{slug}\" couldn't be opened.")).color(TEXT).strong());
            ui.label(RichText::new(why).color(MUTED).size(12.5));
            ui.horizontal(|ui| {
                if !ws.backups(slug).is_empty() && button(ui, Look::Outline, Some(Icon::Undo), "Restore a backup", 0.0, 30.0).clicked() {
                    actions.push(Action::Dialog(Dialog::Backups(slug.clone())));
                }
                if button(ui, Look::Ghost, Some(Icon::Open), "Open its folder", 0.0, 30.0).clicked() {
                    actions.push(Action::Reveal(ws.root.join("addons").join(slug)));
                }
            });
        });
        ui.add_space(8.0);
    }
}

/// A Creator tile for one part of the add-on: its texture and name.
fn part_tile(ui: &mut Ui, name: &str, tex: Option<TextureId>, uv: Rect) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(160.0, 172.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let p = ui.painter();
    p.rect_filled(rect, 14.0, Color32::from_rgb(34, 37, 46));
    if resp.hovered() {
        p.rect_stroke(rect, 14.0, Stroke::new(2.0, accent()), StrokeKind::Inside);
    }
    let pic = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(rect.width() - 16.0, 124.0));
    p.rect_filled(pic, 10.0, Color32::from_rgb(12, 12, 14));
    match tex {
        Some(t) => {
            p.image(t, Rect::from_center_size(pic.center(), vec2(88.0, 88.0)), uv, Color32::WHITE);
        }
        None => paint_icon(p, Icon::Grid, Rect::from_center_size(pic.center(), vec2(40.0, 40.0)), MUTED),
    }
    fit_text(p, pos2(rect.center().x, rect.bottom() - 20.0), egui::Align2::CENTER_CENTER, name, FontId::proportional(15.5), TEXT, rect.width() - 12.0);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

enum Tile {
    /// A picture; true draws it as a 3D block.
    Image(TextureId, bool),
    Icon(Icon),
}

/// A Manage tile: a picture over its name, like the phone app's Manage screen.
fn manage_tile(ui: &mut Ui, name: &str, tile: Tile) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(210.0, 118.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let p = ui.painter();
    p.rect_filled(rect, 14.0, Color32::from_rgb(34, 37, 46));
    if resp.hovered() {
        p.rect_stroke(rect, 14.0, Stroke::new(2.0, accent()), StrokeKind::Inside);
    }
    let c = pos2(rect.center().x, rect.top() + 46.0);
    match tile {
        Tile::Image(t, true) => paint_block(p, t, c + vec2(0.0, 6.0), 44.0),
        Tile::Image(t, false) => {
            p.image(t, Rect::from_center_size(c, vec2(52.0, 52.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        Tile::Icon(i) => paint_icon(p, i, Rect::from_center_size(c, vec2(40.0, 40.0)), accent()),
    }
    fit_text(p, pos2(rect.center().x, rect.bottom() - 22.0), egui::Align2::CENTER_CENTER, name, FontId::proportional(15.5), TEXT, rect.width() - 14.0);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A Select item tile: a big picture and its name, like the phone app.
fn pick_tile(ui: &mut Ui, name: &str, tex: TextureId, block: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(160.0, 172.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let p = ui.painter();
    p.rect_filled(rect, 14.0, Color32::from_rgb(34, 37, 46));
    if resp.hovered() {
        p.rect_stroke(rect, 14.0, Stroke::new(2.0, accent()), StrokeKind::Inside);
    }
    let pic = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(rect.width() - 16.0, 124.0));
    p.rect_filled(pic, 10.0, Color32::from_rgb(12, 12, 14));
    if block {
        paint_block(p, tex, pic.center() + vec2(0.0, 12.0), 80.0);
    } else {
        p.image(tex, Rect::from_center_size(pic.center(), vec2(88.0, 88.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    fit_text(p, pos2(rect.center().x, rect.bottom() - 20.0), egui::Align2::CENTER_CENTER, name, FontId::proportional(15.5), TEXT, rect.width() - 12.0);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A free id from a name: iron_sword, then iron_sword_2 and so on.
fn free_id(a: &Addon, part: Part, name: &str) -> String {
    let base = identifier(name);
    let mut id = base.clone();
    let mut n = 2;
    while !base.is_empty() && a.meta.id_taken(part, &id, None) {
        id = format!("{base}_{n}");
        n += 1;
    }
    id
}

fn confirm(ctx: &egui::Context, id: &str, title: &str, text: &str, ok: &str) -> Option<bool> {
    modal(ctx, id, title, |ui| {
        ui.add(egui::Label::new(text).wrap());
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if button(ui, Look::Danger, None, ok, 110.0, 36.0).clicked() {
                return Some(true);
            }
            if button(ui, Look::Ghost, None, "Cancel", 100.0, 36.0).clicked() {
                return Some(false);
            }
            None
        })
        .inner
    })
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
    if ui.button("Test in game").clicked() {
        actions.push(Action::Install(a.slug.clone()));
    }
    for part in Part::ALL {
        if ui.button(format!("Add {}", part.name().to_lowercase())).clicked() {
            actions.push(Action::AddTo(a.slug.clone(), part));
        }
    }
    if ui.button("Files").clicked() {
        actions.push(Action::Files(a.slug.clone()));
    }
    if ui.button("Pack settings").clicked() {
        actions.push(Action::Pack(a.slug.clone()));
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
    if ui.button("Backups").clicked() {
        actions.push(Action::Dialog(Dialog::Backups(a.slug.clone())));
    }
    ui.separator();
    if ui.button(RichText::new("Delete").color(DANGER)).clicked() {
        actions.push(Action::Dialog(Dialog::ConfirmDelete(a.slug.clone())));
    }
}

fn addon_card(ui: &mut Ui, a: &Addon, selected: bool, icon: Option<TextureId>, block: TextureId, folders: &[String], actions: &mut Vec<Action>) {
    let (rect, resp) = ui.allocate_exact_size(CARD, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, a.meta.name.as_str()));
    let p = ui.painter();
    let hov = resp.hovered();
    p.rect_filled(rect, 16.0, Color32::from_rgba_unmultiplied(34, 34, 36, 240));
    let art = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(rect.width() - 16.0, 112.0));
    p.rect_filled(art, 12.0, Color32::from_rgba_unmultiplied(20, 20, 21, 255));
    match icon {
        Some(t) => {
            p.image(t, Rect::from_center_size(art.center(), vec2(84.0, 84.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        None => paint_block(p, block, art.center() + vec2(0.0, 4.0), 64.0),
    }
    let n = a.meta.part_count();
    if n > 0 {
        let badge = Rect::from_min_size(art.right_top() + vec2(-66.0, 8.0), vec2(58.0, 22.0));
        p.rect_filled(badge, 11.0, accent_a(40));
        p.text(badge.center(), Align2::CENTER_CENTER, format!("{n} part{}", if n == 1 { "" } else { "s" }), FontId::proportional(11.5), accent());
    }
    if a.meta.imported {
        let badge = Rect::from_min_size(art.left_top() + vec2(8.0, 8.0), vec2(70.0, 22.0));
        p.rect_filled(badge, 11.0, Color32::from_white_alpha(20));
        p.text(badge.center(), Align2::CENTER_CENTER, "imported", FontId::proportional(11.5), Color32::from_gray(200));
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
        Stroke::new(2.0, accent())
    } else if hov {
        Stroke::new(1.0, accent_a(150))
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
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let p = ui.painter();
    p.rect_filled(rect, 16.0, Color32::from_rgba_unmultiplied(34, 34, 36, 240));
    let art = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(rect.width() - 16.0, 112.0));
    p.rect_filled(art, 12.0, accent_a(16));
    paint_icon(p, Icon::Folder, Rect::from_center_size(art.center(), vec2(62.0, 62.0)), accent());
    fit_text(p, pos2(rect.left() + 16.0, art.bottom() + 14.0), Align2::LEFT_TOP, name, FontId::proportional(16.0), TEXT, rect.width() - 32.0);
    p.text(
        pos2(rect.left() + 16.0, art.bottom() + 38.0),
        Align2::LEFT_TOP,
        format!("Folder  ·  {count} add-on{}", if count == 1 { "" } else { "s" }),
        FontId::proportional(12.5),
        MUTED,
    );
    p.rect_stroke(rect, 16.0, Stroke::new(1.0, if resp.hovered() { accent_a(150) } else { Color32::from_gray(54) }), StrokeKind::Inside);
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

fn addon_row(ui: &mut Ui, a: &Addon, selected: bool, icon: Option<TextureId>, block: TextureId, folders: &[String], actions: &mut Vec<Action>) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, a.meta.name.as_str()));
    let p = ui.painter();
    p.rect_filled(rect, 12.0, Color32::from_rgba_unmultiplied(34, 34, 36, 240));
    match icon {
        Some(t) => {
            p.image(
                t,
                Rect::from_center_size(pos2(rect.left() + 34.0, rect.center().y), vec2(40.0, 40.0)),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        None => paint_block(p, block, pos2(rect.left() + 34.0, rect.center().y + 2.0), 32.0),
    }
    fit_text(p, pos2(rect.left() + 66.0, rect.center().y - 2.0), Align2::LEFT_BOTTOM, &a.meta.name, FontId::proportional(15.5), TEXT, rect.width() - 260.0);
    p.text(
        pos2(rect.left() + 66.0, rect.center().y + 2.0),
        Align2::LEFT_TOP,
        format!("v{}  ·  {}:", a.version_string(), a.meta.namespace),
        FontId::proportional(12.5),
        MUTED,
    );
    p.text(pos2(rect.right() - 18.0, rect.center().y), Align2::RIGHT_CENTER, format!("{} parts", a.meta.part_count()), FontId::proportional(13.0), MUTED);
    let stroke = if selected {
        Stroke::new(2.0, accent())
    } else if resp.hovered() {
        Stroke::new(1.0, accent_a(150))
    } else {
        Stroke::new(1.0, Color32::from_gray(54))
    };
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
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let p = ui.painter();
    p.rect_filled(rect, 12.0, Color32::from_rgba_unmultiplied(34, 34, 36, 240));
    paint_icon(p, Icon::Folder, Rect::from_center_size(pos2(rect.left() + 34.0, rect.center().y), vec2(30.0, 30.0)), accent());
    p.text(pos2(rect.left() + 66.0, rect.center().y - 2.0), Align2::LEFT_BOTTOM, name, FontId::proportional(15.5), TEXT);
    p.text(pos2(rect.left() + 66.0, rect.center().y + 2.0), Align2::LEFT_TOP, format!("Folder  ·  {count} add-ons"), FontId::proportional(12.5), MUTED);
    p.rect_stroke(rect, 12.0, Stroke::new(1.0, if resp.hovered() { accent_a(150) } else { Color32::from_gray(54) }), StrokeKind::Inside);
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
    #[cfg(not(windows))]
    {
        open_folder(if p.is_file() { p.parent().unwrap_or(p) } else { p });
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
        self.poll_ai(&ctx);
        self.watch_disk(&ctx);
        self.updates(&ctx);

        // Files dropped on the window: a png goes into the open painter, packs are imported.
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        for p in dropped {
            let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
            if ext == "png" {
                if let View::Part(ed) = &mut self.view {
                    let i = ed.right_tab;
                    let bytes = std::fs::read(&p).unwrap_or_default();
                    if let (Some((_, painter)), Some(px)) = (ed.painters.get_mut(i), art::Pixels::from_png(&bytes)) {
                        painter.replace_with(px);
                        let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        crate::editor::library_add(&name, &bytes);
                        continue;
                    }
                }
                // Not in an editor: keep it in the library for later.
                let bytes = std::fs::read(&p).unwrap_or_default();
                if art::Pixels::from_png(&bytes).is_some() {
                    let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    crate::editor::library_add(&name, &bytes);
                    self.toast(&ctx, "Added to your texture library", false);
                } else {
                    self.toast(&ctx, "That picture can't be read.", true);
                }
            } else if ["mcaddon", "mcpack", "zip"].contains(&ext.as_str()) || p.is_dir() {
                actions.push(Action::ImportPath(p));
            }
        }

        if !self.config.welcomed && matches!(self.dialog, Dialog::None) && self.ws.is_some() {
            self.dialog = Dialog::Welcome;
        }
        // Ctrl + and Ctrl - change the size; keep it for next time.
        let zoom = ctx.zoom_factor();
        if (zoom - self.config.ui_scale).abs() > 0.001 {
            self.config.ui_scale = zoom;
            self.config.save();
        }
        self.keyboard_focus_ring(&ctx);
        self.sidebar(ui, &mut actions);
        if self.tab == Tab::Creator && matches!(self.view, View::Home) && self.show_details {
            self.details(ui, &mut actions);
        }
        egui::CentralPanel::default().frame(Frame::NONE.fill(BG).inner_margin(Margin { left: 26, right: 26, top: 16, bottom: 12 })).show(ui, |ui| {
            let full = ui.max_rect().expand2(vec2(26.0, 16.0));
            paint_pattern(ui.painter(), full);
            if let Some(e) = &self.ws_error {
                ui.label(RichText::new(format!("Couldn't open the workspace folder: {e}")).color(DANGER));
                return;
            }
            self.top_bar(ui, &mut actions);
            if !matches!(self.view, View::Home) {
                self.editor_view(ui, &ctx, &mut actions);
                return;
            }
            match self.tab {
                Tab::Creator => {
                    self.creator(ui, &mut actions);
                    let has_any = self.ws.as_ref().is_some_and(|w| !w.addons.is_empty() || !w.folders.is_empty());
                    if has_any {
                        let pos = full.right_bottom() - vec2(90.0, 90.0);
                        egui::Area::new(Id::unique("fab")).fixed_pos(pos).order(egui::Order::Foreground).show(&ctx, |ui| {
                            if fab(ui, Icon::Plus, 60.0).clicked() {
                                if let Some(s) = self.current_slug() {
                                    actions.push(Action::AddTo(s, Part::Item));
                                }
                            }
                        });
                    }
                }
                Tab::Manage => self.manage(ui, &mut actions),
                Tab::Addons => self.exports(ui, &mut actions),
                Tab::Showcase => self.showcase(ui, &mut actions),
                Tab::Settings => self.settings(ui, &ctx),
            }
        });
        self.apply(&ctx, actions);
        self.dialogs(&ctx);

        // Toasts
        let now = ctx.input(|i| i.time);
        self.toasts.retain(|t| t.until > now);
        if !self.toasts.is_empty() {
            let screen = ctx.content_rect();
            egui::Area::new(Id::unique("toasts")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -24.0)).order(egui::Order::Tooltip).interactable(false).show(
                &ctx,
                |ui| {
                    ui.set_max_width(screen.width() * 0.6);
                    for t in &self.toasts {
                        Frame::NONE
                            .fill(if t.error { Color32::from_rgb(70, 28, 28) } else { Color32::from_rgb(40, 40, 42) })
                            .stroke(Stroke::new(1.0, if t.error { DANGER } else { accent_a(160) }))
                            .corner_radius(10)
                            .inner_margin(Margin::symmetric(16, 10))
                            .show(ui, |ui| {
                                ui.label(RichText::new(&t.text).color(TEXT));
                            });
                        ui.add_space(6.0);
                    }
                },
            );
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        if let Some(webview) = self.blockbench.as_mut() {
            webview.place(ctx, &output.platform_output.embedded_views);
        }
    }
}

#[cfg(test)]
mod tests {
    /// Settings saved by older versions still load, with the new settings at their defaults.
    #[test]
    fn old_settings_files_still_load() {
        let old = r#"{"workspace":null,"minecraft":null,"author":"Ayub","ai_provider":"","ai_models":{},"ai_urls":{},"theme":"blue"}"#;
        let c: super::Config = serde_json::from_str(old).unwrap();
        assert_eq!(c.author, "Ayub");
        assert_eq!(c.ui_scale, 1.0);
        assert!(!c.welcomed && !c.hide_guide);
    }

    use super::*;
    use crate::content::EntityDef;
    use crate::project::tests::{item, new, ws};

    #[test]
    fn describes_an_addon() {
        let (_t, mut w) = ws();
        let slug = w.create_addon(&new("Ruby Tools")).unwrap();
        w.save_part(&slug, None, item("Ruby")).unwrap();
        w.save_part(&slug, None, PartDef::Entity(EntityDef { display_name: "Golem".into(), hostile: true, ..Default::default() })).unwrap();
        let text = describe(w.get(&slug).unwrap());
        assert!(text.starts_with("# Ruby Tools"));
        assert!(text.contains("**Items:** Ruby"));
        assert!(text.contains("Golem (20 health, hostile)"));
        assert!(text.contains("Made by Ayub"));
    }
}
