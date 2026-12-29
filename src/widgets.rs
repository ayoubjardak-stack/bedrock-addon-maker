//! Look and feel: colours, painted icons, buttons and the background pattern.

use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, TextureId, Ui, Vec2,
};

pub const BG: Color32 = Color32::from_rgb(17, 17, 17);
pub const SIDEBAR: Color32 = Color32::from_rgb(22, 22, 23);
pub const SURFACE: Color32 = Color32::from_rgb(30, 30, 31);
pub const SURFACE2: Color32 = Color32::from_rgb(44, 44, 46);
pub const BORDER: Color32 = Color32::from_rgb(64, 64, 66);
pub const TEXT: Color32 = Color32::from_rgb(236, 236, 236);
pub const MUTED: Color32 = Color32::from_rgb(140, 140, 144);
pub const DANGER: Color32 = Color32::from_rgb(235, 87, 87);

/// A colour theme: the accent colour on buttons, switches and headers.
pub struct Theme {
    pub key: &'static str,
    pub name: &'static str,
    accent: [u8; 3],
    hover: [u8; 3],
    on_accent: [u8; 3],
    card_head: [u8; 3],
}

/// The themes in Settings. The first is the default.
pub const THEMES: [Theme; 5] = [
    Theme { key: "blue", name: "Blue", accent: [56, 152, 255], hover: [104, 178, 255], on_accent: [6, 18, 38], card_head: [16, 38, 70] },
    Theme { key: "orange", name: "Orange", accent: [255, 166, 26], hover: [255, 186, 74], on_accent: [28, 20, 6], card_head: [60, 42, 14] },
    Theme { key: "red", name: "Red", accent: [240, 72, 60], hover: [250, 110, 98], on_accent: [36, 6, 4], card_head: [66, 20, 18] },
    Theme { key: "green", name: "Green", accent: [74, 200, 96], hover: [112, 220, 130], on_accent: [6, 30, 10], card_head: [20, 54, 26] },
    Theme { key: "purple", name: "Purple", accent: [168, 110, 255], hover: [192, 150, 255], on_accent: [22, 10, 40], card_head: [44, 28, 74] },
];

static THEME: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Picks the theme by its key. Unknown keys get the default (blue).
pub fn set_theme(key: &str) {
    let i = THEMES.iter().position(|t| t.key == key).unwrap_or(0);
    THEME.store(i, std::sync::atomic::Ordering::Relaxed);
}

pub fn theme() -> &'static Theme {
    &THEMES[THEME.load(std::sync::atomic::Ordering::Relaxed).min(THEMES.len() - 1)]
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// The accent colour of the theme.
pub fn accent() -> Color32 {
    rgb(theme().accent)
}

pub fn accent_hover() -> Color32 {
    rgb(theme().hover)
}

/// Text on a filled accent button.
pub fn on_accent() -> Color32 {
    rgb(theme().on_accent)
}

pub fn accent_a(a: u8) -> Color32 {
    let c = theme().accent;
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], a)
}

impl Theme {
    pub fn color(&self) -> Color32 {
        rgb(self.accent)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[allow(dead_code)]
pub enum Icon {
    Menu,
    Export,
    Search,
    Filter,
    Grid,
    List,
    Plus,
    Gear,
    Folder,
    FolderPlus,
    FilePlus,
    Trash,
    Open,
    Back,
    Pencil,
    Clock,
    Up,
    Eraser,
    Bucket,
    Dropper,
    Undo,
    Redo,
    Mirror,
    Check,
    Download,
    Code,
    Settings,
    Import,
    Save,
    /// A four-point star, for the AI helper.
    Sparkle,
}

fn minecraft_ui_texture(icon: Icon) -> Option<&'static str> {
    Some(match icon {
        Icon::Menu | Icon::Search | Icon::Open => "spyglass",
        Icon::Export | Icon::Folder | Icon::FolderPlus => "bundle",
        Icon::Filter | Icon::List => "hopper",
        Icon::Grid | Icon::Plus => "emerald",
        Icon::Gear | Icon::Clock => "clock_item",
        Icon::Settings => "compass_item",
        Icon::FilePlus | Icon::Import | Icon::Save => "book_writable",
        Icon::Trash => "sponge",
        Icon::Back | Icon::Up => "arrow",
        Icon::Bucket => "bucket_empty",
        Icon::Download | Icon::Code => "paper",
        Icon::Sparkle => "amethyst_shard",
        // The painter's tools and the check mark keep their own drawings: the game has no
        // picture for each of them, and sharing one made pencil and colour picker, or undo,
        // redo and mirror, look the same.
        Icon::Pencil | Icon::Dropper | Icon::Eraser | Icon::Undo | Icon::Redo | Icon::Mirror | Icon::Check => return None,
    })
}

pub fn paint_icon(p: &Painter, icon: Icon, r: Rect, color: Color32) {
    if let Some(key) = minecraft_ui_texture(icon) {
        if let Some(texture) = crate::gameart::ui_icon(p.ctx(), key) {
            p.image(texture, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            return;
        }
    }
    let s = Stroke::new(1.8, color);
    let c = r.center();
    let w = r.width();
    let at = |x: f32, y: f32| pos2(r.left() + x * w, r.top() + y * r.height());
    match icon {
        Icon::Menu => {
            p.line_segment([at(0.1, 0.25), at(0.9, 0.25)], s);
            p.line_segment([at(0.42, 0.5), at(0.9, 0.5)], s);
            p.line_segment([at(0.1, 0.75), at(0.9, 0.75)], s);
            p.line_segment([at(0.3, 0.38), at(0.12, 0.5)], s);
            p.line_segment([at(0.12, 0.5), at(0.3, 0.62)], s);
        }
        Icon::Export => {
            p.add(Shape::line(vec![at(0.55, 0.15), at(0.15, 0.15), at(0.15, 0.85), at(0.55, 0.85)], s));
            p.line_segment([at(0.4, 0.5), at(0.92, 0.5)], s);
            p.line_segment([at(0.72, 0.3), at(0.92, 0.5)], s);
            p.line_segment([at(0.72, 0.7), at(0.92, 0.5)], s);
        }
        Icon::Search => {
            p.circle_stroke(at(0.42, 0.42), w * 0.28, s);
            p.line_segment([at(0.63, 0.63), at(0.9, 0.9)], Stroke::new(2.2, color));
        }
        Icon::Filter => {
            p.add(Shape::closed_line(vec![at(0.1, 0.15), at(0.9, 0.15), at(0.58, 0.52), at(0.58, 0.88), at(0.42, 0.78), at(0.42, 0.52)], s));
        }
        Icon::Grid => {
            for (x, y) in [(0.12, 0.12), (0.55, 0.12), (0.12, 0.55), (0.55, 0.55)] {
                p.rect_stroke(Rect::from_min_size(at(x, y), vec2(w * 0.33, w * 0.33)), 2.0, s, StrokeKind::Inside);
            }
        }
        Icon::List => {
            for y in [0.22, 0.5, 0.78] {
                p.circle_filled(at(0.15, y), 1.6, color);
                p.line_segment([at(0.32, y), at(0.9, y)], s);
            }
        }
        Icon::Plus => {
            p.line_segment([at(0.5, 0.15), at(0.5, 0.85)], s);
            p.line_segment([at(0.15, 0.5), at(0.85, 0.5)], s);
        }
        Icon::Gear => {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let d = vec2(a.cos(), a.sin());
                p.line_segment([c + d * w * 0.3, c + d * w * 0.46], Stroke::new(2.6, color));
            }
            p.circle_filled(c, w * 0.33, color);
            p.circle_filled(c, w * 0.13, Color32::from_black_alpha(160));
        }
        Icon::Folder | Icon::FolderPlus => {
            p.add(Shape::closed_line(vec![at(0.08, 0.2), at(0.38, 0.2), at(0.48, 0.32), at(0.92, 0.32), at(0.92, 0.85), at(0.08, 0.85)], s));
            if icon == Icon::FolderPlus {
                p.line_segment([at(0.5, 0.45), at(0.5, 0.75)], s);
                p.line_segment([at(0.35, 0.6), at(0.65, 0.6)], s);
            }
        }
        Icon::FilePlus => {
            p.add(Shape::closed_line(vec![at(0.2, 0.08), at(0.6, 0.08), at(0.82, 0.3), at(0.82, 0.92), at(0.2, 0.92)], s));
            p.add(Shape::line(vec![at(0.6, 0.08), at(0.6, 0.3), at(0.82, 0.3)], s));
            p.line_segment([at(0.51, 0.45), at(0.51, 0.78)], s);
            p.line_segment([at(0.35, 0.615), at(0.67, 0.615)], s);
        }
        Icon::Trash => {
            p.line_segment([at(0.12, 0.25), at(0.88, 0.25)], s);
            p.line_segment([at(0.38, 0.12), at(0.62, 0.12)], s);
            p.add(Shape::line(vec![at(0.22, 0.25), at(0.28, 0.9), at(0.72, 0.9), at(0.78, 0.25)], s));
        }
        Icon::Open => {
            p.add(Shape::line(vec![at(0.45, 0.15), at(0.15, 0.15), at(0.15, 0.85), at(0.85, 0.85), at(0.85, 0.55)], s));
            p.line_segment([at(0.5, 0.5), at(0.88, 0.12)], s);
            p.add(Shape::line(vec![at(0.6, 0.12), at(0.88, 0.12), at(0.88, 0.4)], s));
        }
        Icon::Back => {
            p.add(Shape::line(vec![at(0.62, 0.15), at(0.28, 0.5), at(0.62, 0.85)], Stroke::new(2.2, color)));
        }
        Icon::Pencil => {
            p.line_segment([at(0.2, 0.8), at(0.75, 0.25)], Stroke::new(3.0, color));
            p.line_segment([at(0.1, 0.9), at(0.2, 0.8)], s);
        }
        Icon::Clock => {
            p.circle_stroke(c, w * 0.4, s);
            p.add(Shape::line(vec![at(0.5, 0.25), at(0.5, 0.5), at(0.7, 0.62)], s));
        }
        Icon::Up => {
            p.add(Shape::line(vec![at(0.2, 0.62), at(0.5, 0.3), at(0.8, 0.62)], Stroke::new(2.2, color)));
        }
        Icon::Eraser => {
            p.add(Shape::closed_line(vec![at(0.15, 0.62), at(0.5, 0.2), at(0.85, 0.48), at(0.5, 0.9), at(0.35, 0.9)], s));
            p.line_segment([at(0.32, 0.42), at(0.68, 0.72)], s);
        }
        Icon::Bucket => {
            p.add(Shape::closed_line(vec![at(0.2, 0.45), at(0.48, 0.15), at(0.78, 0.45), at(0.48, 0.78)], s));
            p.circle_filled(at(0.85, 0.75), w * 0.09, color);
        }
        Icon::Dropper => {
            p.line_segment([at(0.18, 0.82), at(0.62, 0.38)], Stroke::new(2.4, color));
            p.circle_filled(at(0.72, 0.28), w * 0.16, color);
        }
        Icon::Undo | Icon::Redo => {
            let flip = |x: f32| if icon == Icon::Redo { 1.0 - x } else { x };
            let pts: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let a = std::f32::consts::PI * (1.1 - i as f32 * 0.12);
                    let q = vec2(a.cos() * 0.32, -a.sin() * 0.32);
                    at(flip(0.55 + q.x), 0.58 + q.y)
                })
                .collect();
            p.add(Shape::line(pts, s));
            p.add(Shape::line(vec![at(flip(0.1), 0.38), at(flip(0.22), 0.62), at(flip(0.42), 0.5)], s));
        }
        Icon::Mirror => {
            p.line_segment([at(0.5, 0.08), at(0.5, 0.92)], Stroke::new(1.2, color));
            p.add(Shape::closed_line(vec![at(0.4, 0.25), at(0.4, 0.75), at(0.1, 0.75)], s));
            p.add(Shape::closed_line(vec![at(0.6, 0.25), at(0.6, 0.75), at(0.9, 0.75)], s));
        }
        Icon::Check => {
            p.add(Shape::line(vec![at(0.15, 0.52), at(0.4, 0.78), at(0.88, 0.24)], Stroke::new(2.4, color)));
        }
        Icon::Download | Icon::Import => {
            p.line_segment([at(0.5, 0.12), at(0.5, 0.64)], s);
            p.add(Shape::line(vec![at(0.28, 0.42), at(0.5, 0.64), at(0.72, 0.42)], s));
            p.add(Shape::line(vec![at(0.12, 0.66), at(0.12, 0.88), at(0.88, 0.88), at(0.88, 0.66)], s));
        }
        Icon::Code => {
            p.add(Shape::line(vec![at(0.32, 0.25), at(0.1, 0.5), at(0.32, 0.75)], s));
            p.add(Shape::line(vec![at(0.68, 0.25), at(0.9, 0.5), at(0.68, 0.75)], s));
            p.line_segment([at(0.57, 0.18), at(0.43, 0.82)], s);
        }
        Icon::Settings => {
            for i in 0..6 {
                let a = i as f32 * std::f32::consts::TAU / 6.0;
                let d = vec2(a.cos(), a.sin());
                p.line_segment([c + d * w * 0.28, c + d * w * 0.44], Stroke::new(3.0, color));
            }
            p.circle_stroke(c, w * 0.27, Stroke::new(2.4, color));
        }
        Icon::Sparkle => {
            let star = |cx: f32, cy: f32, rr: f32| {
                let k = rr * 0.28;
                vec![
                    at(cx, cy - rr),
                    at(cx + k, cy - k),
                    at(cx + rr, cy),
                    at(cx + k, cy + k),
                    at(cx, cy + rr),
                    at(cx - k, cy + k),
                    at(cx - rr, cy),
                    at(cx - k, cy - k),
                ]
            };
            // The star isn't convex, so it is filled as triangles from its middle.
            for (cx, cy, rr) in [(0.42, 0.55, 0.4), (0.8, 0.2, 0.17)] {
                let pts = star(cx, cy, rr);
                for i in 0..pts.len() {
                    let tri = vec![at(cx, cy), pts[i], pts[(i + 1) % pts.len()]];
                    p.add(Shape::convex_polygon(tri, color, Stroke::NONE));
                }
            }
        }
        Icon::Save => {
            p.add(Shape::closed_line(vec![at(0.12, 0.12), at(0.72, 0.12), at(0.88, 0.28), at(0.88, 0.88), at(0.12, 0.88)], s));
            p.rect_stroke(Rect::from_min_max(at(0.3, 0.55), at(0.7, 0.88)), 1.0, s, StrokeKind::Inside);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    /// Solid orange, like "Create new addon".
    Filled,
    /// Orange outline on a faint orange fill, like "Item" and "Folder".
    Outline,
    /// Light outline, like "Tick Json" and "Create new folder".
    Ghost,
    /// Red outline for deleting.
    Danger,
}

pub fn button(ui: &mut Ui, look: Look, icon: Option<Icon>, label: &str, min_w: f32, h: f32) -> Response {
    let font = FontId::proportional(14.5);
    let text_color = match look {
        Look::Filled => on_accent(),
        Look::Outline => accent(),
        Look::Ghost => TEXT,
        Look::Danger => DANGER,
    };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, text_color);
    let icon_w = if icon.is_some() { 26.0 } else { 0.0 };
    let w = (galley.size().x + icon_w + 30.0).max(min_w);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    if ui.is_rect_visible(rect) {
        let hov = resp.hovered();
        let p = ui.painter();
        let radius = CornerRadius::same(10);
        match look {
            Look::Filled => {
                p.rect_filled(rect, radius, if hov { accent_hover() } else { accent() });
            }
            Look::Outline => {
                p.rect_filled(rect, radius, accent_a(if hov { 46 } else { 24 }));
                p.rect_stroke(rect, radius, Stroke::new(1.2, accent_a(200)), StrokeKind::Inside);
            }
            Look::Ghost => {
                p.rect_filled(rect, radius, Color32::from_white_alpha(if hov { 18 } else { 4 }));
                p.rect_stroke(rect, radius, Stroke::new(1.2, Color32::from_gray(150)), StrokeKind::Inside);
            }
            Look::Danger => {
                p.rect_filled(rect, radius, Color32::from_rgba_unmultiplied(235, 87, 87, if hov { 40 } else { 10 }));
                p.rect_stroke(rect, radius, Stroke::new(1.2, DANGER), StrokeKind::Inside);
            }
        }
        let total = icon_w + galley.size().x;
        let mut x = rect.center().x - total / 2.0;
        if let Some(icon) = icon {
            let ir = Rect::from_center_size(pos2(x + 9.0, rect.center().y), vec2(17.0, 17.0));
            paint_icon(p, icon, ir, text_color);
            x += icon_w;
        }
        p.galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, text_color);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Square button with only an icon, like the filter and grid buttons.
pub fn icon_button(ui: &mut Ui, icon: Icon, size: f32, framed: bool, active: bool, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hov = resp.hovered();
        if framed {
            p.rect_filled(rect, 10.0, if hov || active { Color32::from_gray(64) } else { SURFACE2 });
            p.rect_stroke(rect, 10.0, Stroke::new(1.0, Color32::from_gray(90)), StrokeKind::Inside);
        } else if hov {
            p.rect_filled(rect, 10.0, Color32::from_white_alpha(14));
        }
        let col = if active { accent() } else { TEXT };
        paint_icon(p, icon, rect.shrink(size * 0.27), col);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tip));
    resp.on_hover_text(tip).on_hover_cursor(CursorIcon::PointingHand)
}

/// Round orange floating button (bottom right of the Creator screen).
pub fn fab(ui: &mut Ui, icon: Icon, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let p = ui.painter();
    p.circle_filled(rect.center() + vec2(0.0, 3.0), size / 2.0, Color32::from_black_alpha(90));
    p.circle_filled(rect.center(), size / 2.0, if resp.hovered() { accent_hover() } else { accent() });
    paint_icon(p, icon, Rect::from_center_size(rect.center(), Vec2::splat(size * 0.42)), on_accent());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "New add-on"));
    resp.on_hover_text("New add-on").on_hover_cursor(CursorIcon::PointingHand)
}

fn hash2(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0xC2B2_AE3D);
    h ^ (h >> 13)
}

/// Faint tiled pattern of blocky shapes behind the content.
pub fn paint_pattern(p: &Painter, rect: Rect) {
    let cell = 86.0;
    let col = Color32::from_rgba_unmultiplied(255, 160, 40, 13);
    let s = Stroke::new(1.4, col);
    let p = p.with_clip_rect(rect);
    let x0 = (rect.left() / cell).floor() as i32;
    let y0 = (rect.top() / cell).floor() as i32;
    let x1 = (rect.right() / cell).ceil() as i32;
    let y1 = (rect.bottom() / cell).ceil() as i32;
    for gy in y0..y1 {
        for gx in x0..x1 {
            let h = hash2(gx, gy);
            let jx = (h % 30) as f32 - 15.0;
            let jy = ((h >> 5) % 30) as f32 - 15.0;
            let c = pos2(gx as f32 * cell + cell / 2.0 + jx, gy as f32 * cell + cell / 2.0 + jy);
            let r = 13.0 + ((h >> 10) % 6) as f32;
            match (h >> 16) % 6 {
                0 => {
                    // cube
                    let t = c + vec2(0.0, -r);
                    let rr = c + vec2(r * 0.87, -r * 0.5);
                    let rb = c + vec2(r * 0.87, r * 0.5);
                    let b = c + vec2(0.0, r);
                    let lb = c + vec2(-r * 0.87, r * 0.5);
                    let lt = c + vec2(-r * 0.87, -r * 0.5);
                    p.add(Shape::closed_line(vec![t, rr, rb, b, lb, lt], s));
                    p.add(Shape::line(vec![lt, c, rr], s));
                    p.line_segment([c, b], s);
                }
                1 => {
                    // pickaxe
                    p.line_segment([c + vec2(-r * 0.8, r * 0.8), c + vec2(r * 0.4, -r * 0.4)], s);
                    let pts: Vec<Pos2> = (0..=8)
                        .map(|i| {
                            let a = -2.6 + i as f32 * 0.25;
                            c + vec2(r * 0.3, -r * 0.3) + vec2(a.cos(), a.sin()) * r * 0.9
                        })
                        .map(|q| pos2(q.x + r * 0.2, q.y + r * 0.2))
                        .collect();
                    p.add(Shape::line(pts, s));
                }
                2 => {
                    // sword
                    p.line_segment([c + vec2(-r * 0.6, r * 0.6), c + vec2(r * 0.8, -r * 0.8)], s);
                    p.line_segment([c + vec2(-r * 0.55, r * 0.05), c + vec2(-r * 0.05, r * 0.55)], s);
                }
                3 => {
                    // block
                    let b = Rect::from_center_size(c, Vec2::splat(r * 1.5));
                    p.rect_stroke(b, 2.0, s, StrokeKind::Inside);
                    p.rect_stroke(b.shrink(r * 0.35), 1.0, s, StrokeKind::Inside);
                }
                4 => {
                    // gem
                    p.add(Shape::closed_line(vec![c + vec2(0.0, -r), c + vec2(r * 0.8, 0.0), c + vec2(0.0, r), c + vec2(-r * 0.8, 0.0)], s));
                }
                _ => {}
            }
        }
    }
}

/// Paints an isometric block from a 32x16 texture (left half top face, right half side).
pub fn paint_block(p: &Painter, tex: TextureId, center: Pos2, size: f32) {
    let w = size;
    let h = size;
    let top = pos2(center.x, center.y - h / 2.0);
    let r = pos2(center.x + w / 2.0, center.y - h / 4.0);
    let b = pos2(center.x, center.y);
    let l = pos2(center.x - w / 2.0, center.y - h / 4.0);
    let down = vec2(0.0, h / 2.0);
    p.add(Shape::ellipse_filled(pos2(center.x, center.y + h / 2.0 + 6.0), vec2(w * 0.42, h * 0.07), Color32::from_black_alpha(110)));
    let mut mesh = Mesh::with_texture(tex);
    let mut quad = |pts: [Pos2; 4], uv: [Pos2; 4], shade: u8| {
        let i = mesh.vertices.len() as u32;
        for k in 0..4 {
            mesh.vertices.push(egui::epaint::Vertex { pos: pts[k], uv: uv[k], color: Color32::from_gray(shade) });
        }
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    };
    // top: texture left half
    quad([top, r, b, l], [pos2(0.0, 0.0), pos2(0.5, 0.0), pos2(0.5, 1.0), pos2(0.0, 1.0)], 255);
    // left face
    quad([l, b, b + down, l + down], [pos2(0.5, 0.0), pos2(1.0, 0.0), pos2(1.0, 1.0), pos2(0.5, 1.0)], 205);
    // right face
    quad([b, r, r + down, b + down], [pos2(0.5, 0.0), pos2(1.0, 0.0), pos2(1.0, 1.0), pos2(0.5, 1.0)], 160);
    p.add(Shape::mesh(mesh));
}

pub fn heading(ui: &mut Ui, text: &str, size: f32) {
    ui.label(egui::RichText::new(text).font(FontId::monospace(size)).color(TEXT).strong());
}

/// Text placed at `pos`, cut with "…" if wider than `max_w`.
pub fn fit_text(p: &Painter, pos: Pos2, anchor: Align2, text: &str, font: FontId, color: Color32, max_w: f32) {
    let chars: Vec<char> = text.chars().collect();
    let mut n = chars.len();
    loop {
        let t = if n == chars.len() { text.to_string() } else { chars[..n].iter().collect::<String>().trim_end().to_string() + "…" };
        let g = p.layout_no_wrap(t, font.clone(), color);
        if g.size().x <= max_w || n <= 1 {
            let rect = anchor.anchor_size(pos, g.size());
            p.galley(rect.min, g, color);
            return;
        }
        n -= 1;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Json,
    Js,
    Function,
    Plain,
}

impl Lang {
    pub fn from_path(p: &std::path::Path) -> Lang {
        match p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase().as_str() {
            "json" | "material" => Lang::Json,
            "js" | "ts" | "mjs" => Lang::Js,
            "mcfunction" => Lang::Function,
            _ => Lang::Plain,
        }
    }
}

const JS_WORDS: [&str; 24] = [
    "import",
    "from",
    "export",
    "const",
    "let",
    "var",
    "function",
    "return",
    "if",
    "else",
    "for",
    "while",
    "of",
    "in",
    "new",
    "class",
    "async",
    "await",
    "true",
    "false",
    "null",
    "undefined",
    "this",
    "break",
];

/// Colours JSON, JavaScript and .mcfunction text for the code editors.
pub fn code_layout(text: &str, lang: Lang, wrap: f32) -> egui::text::LayoutJob {
    use egui::text::{LayoutJob, TextFormat};
    let font = FontId::monospace(13.0);
    let fmt = |c: Color32| TextFormat { font_id: font.clone(), color: c, ..Default::default() };
    let plain = Color32::from_gray(225);
    let key = Color32::from_rgb(255, 186, 74);
    let string = Color32::from_rgb(140, 210, 120);
    let number = Color32::from_rgb(120, 180, 255);
    let comment = Color32::from_gray(120);
    let word = Color32::from_rgb(220, 140, 255);
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let push = |job: &mut LayoutJob, s: &[char], c: Color32| job.append(&s.iter().collect::<String>(), 0.0, fmt(c));
    if lang == Lang::Plain {
        job.append(text, 0.0, fmt(plain));
        return job;
    }
    while i < chars.len() {
        let c = chars[i];
        let start = i;
        if (lang == Lang::Function && c == '#' && (i == 0 || chars[i - 1] == '\n')) || (lang != Lang::Function && c == '/' && chars.get(i + 1) == Some(&'/')) {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            push(&mut job, &chars[start..i], comment);
        } else if lang != Lang::Function && c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            push(&mut job, &chars[start..i], comment);
        } else if c == '"' || (lang == Lang::Js && (c == '\'' || c == '`')) {
            i += 1;
            while i < chars.len() && chars[i] != c {
                if chars[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(chars.len());
            let mut j = i;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            let is_key = lang == Lang::Json && chars.get(j) == Some(&':');
            push(&mut job, &chars[start..i], if is_key { key } else { string });
        } else if c.is_ascii_digit() || (c == '-' && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '.') {
                i += 1;
            }
            push(&mut job, &chars[start..i], number);
        } else if c.is_alphabetic() || c == '_' || c == '@' {
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '@') {
                i += 1;
            }
            let w: String = chars[start..i].iter().collect();
            let col = match lang {
                Lang::Json if ["true", "false", "null"].contains(&w.as_str()) => number,
                Lang::Js if JS_WORDS.contains(&w.as_str()) => word,
                Lang::Function if start == 0 || chars[start - 1] == '\n' => word,
                Lang::Function if w.starts_with('@') => key,
                _ => plain,
            };
            push(&mut job, &chars[start..i], col);
        } else {
            i += 1;
            push(&mut job, &chars[start..i], plain);
        }
    }
    job
}

/// A multi-line code box with colours. Returns true when the text changed.
pub fn code_editor(ui: &mut Ui, text: &mut String, lang: Lang, editable: bool, min_rows: usize) -> bool {
    let mut layouter = |ui: &Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
        let job = code_layout(buf.as_str(), lang, wrap);
        ui.fonts_mut(|f| f.layout_job(job))
    };
    let resp = ui.add(
        egui::TextEdit::multiline(text)
            .code_editor()
            .interactive(editable)
            .desired_rows(min_rows)
            .desired_width(f32::INFINITY)
            .lock_focus(true)
            .layouter(&mut layouter),
    );
    resp.changed()
}

// ------------------------------------------------------------------ phone-style cards

/// The card headers: a dark shade of the theme's colour.
pub fn card_head() -> Color32 {
    rgb(theme().card_head)
}
/// Blue-grey of the card bodies.
pub const CARD_BODY: Color32 = Color32::from_rgb(31, 34, 42);

/// An on/off switch. Returns true when it was flipped.
pub fn switch(ui: &mut Ui, on: &mut bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(52.0, 28.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let p = ui.painter();
    let track = if *on { accent() } else { Color32::from_gray(110) };
    p.rect_filled(rect, 14.0, track);
    let x = egui::lerp(rect.left() + 14.0..=rect.right() - 14.0, t);
    p.circle_filled(pos2(x, rect.center().y), 10.5, Color32::from_rgb(28, 28, 30));
    let state = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, state, "Switch"));
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn small_square(ui: &mut Ui, minus: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 7.0, accent_a(if resp.hovered() { 50 } else { 20 }));
    p.rect_stroke(rect, 7.0, Stroke::new(1.2, accent()), StrokeKind::Inside);
    let c = rect.center();
    let s = Stroke::new(1.8, accent());
    p.line_segment([c - vec2(7.0, 0.0), c + vec2(7.0, 0.0)], s);
    if !minus {
        p.line_segment([c - vec2(0.0, 7.0), c + vec2(0.0, 7.0)], s);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, if minus { "Less" } else { "More" }));
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// A number with minus and plus buttons on each side.
pub fn stepper<N: egui::emath::Numeric>(ui: &mut Ui, value: &mut N, step: f64, min: f64, max: f64) -> bool {
    let mut v = value.to_f64();
    let before = v;
    ui.spacing_mut().item_spacing.x = 8.0;
    if small_square(ui, true) {
        v -= step;
    }
    let decimals = if N::INTEGRAL {
        0
    } else if step < 0.1 {
        2
    } else {
        1
    };
    ui.add_sized([64.0, 30.0], egui::DragValue::new(&mut v).speed(step / 4.0).range(min..=max).max_decimals(decimals));
    if small_square(ui, false) {
        v += step;
    }
    v = v.clamp(min, max);
    if !N::INTEGRAL {
        v = (v * 100.0).round() / 100.0;
    }
    *value = N::from_f64(v);
    v != before
}

/// A phone-style card: a brown header with a title (and an optional switch),
/// and a body below it that shows while the switch is on, or always without one.
pub fn card(ui: &mut Ui, title: &str, tip: &str, toggle: Option<&mut bool>, body: impl FnOnce(&mut Ui)) -> bool {
    let mut flipped = false;
    let w = ui.available_width();
    let open = toggle.as_ref().map(|t| **t).unwrap_or(true);
    ui.spacing_mut().item_spacing.y = 0.0;
    // The backgrounds are painted once both parts are laid out, at the wider of the two widths,
    // so a long row inside can't leave the header narrower than the card under it.
    let head_bg = ui.painter().add(Shape::Noop);
    let head = egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(w - 32.0);
            ui.horizontal(|ui| {
                let r = ui.label(egui::RichText::new(title).font(FontId::monospace(15.5)).color(TEXT).strong());
                if !tip.is_empty() {
                    r.on_hover_text(tip);
                    ui.label(egui::RichText::new("ⓘ").size(13.0).color(MUTED)).on_hover_text(tip);
                }
                if let Some(t) = toggle {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        flipped = switch(ui, t);
                    });
                }
            });
        })
        .response
        .rect;
    let mut right = head.right();
    let mut body_rect = None;
    if open {
        let body_bg = ui.painter().add(Shape::Noop);
        let r = egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_width(w - 32.0);
                ui.spacing_mut().item_spacing.y = 10.0;
                body(ui);
            })
            .response
            .rect;
        right = right.max(r.right());
        body_rect = Some((body_bg, r));
    }
    let head_radius = CornerRadius { nw: 14, ne: 14, sw: if open { 0 } else { 14 }, se: if open { 0 } else { 14 } };
    let head_full = Rect::from_min_max(head.min, pos2(right, head.max.y));
    ui.painter().set(head_bg, egui::epaint::RectShape::filled(head_full, head_radius, card_head()));
    if let Some((idx, r)) = body_rect {
        let full = Rect::from_min_max(pos2(head.left(), r.top()), pos2(right, r.bottom()));
        ui.painter().set(idx, egui::epaint::RectShape::filled(full, CornerRadius { nw: 0, ne: 0, sw: 14, se: 14 }, CARD_BODY));
    }
    ui.spacing_mut().item_spacing.y = 8.0;
    ui.add_space(10.0);
    flipped
}

/// One row inside a card: the label on the left, the controls on the right.
pub fn card_row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(32.0);
        let w = (ui.available_width() * 0.4).clamp(120.0, 210.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
        fit_text(ui.painter(), r.left_center(), Align2::LEFT_CENTER, label, FontId::proportional(15.0), TEXT, w - 8.0);
        add(ui);
    });
}
