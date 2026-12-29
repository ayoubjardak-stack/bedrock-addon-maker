//! A small pixel painter for textures: pencil, eraser, fill, colour picker,
//! mirror, undo and redo, png import.

use crate::art::{Pixels, Rgba};
use crate::widgets::*;
use egui::{pos2, vec2, Color32, CursorIcon, Key, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Pencil,
    Eraser,
    Fill,
    Picker,
}

impl Tool {
    fn label(self) -> &'static str {
        match self {
            Tool::Pencil => "Pencil (B)",
            Tool::Eraser => "Eraser (E)",
            Tool::Fill => "Fill (G)",
            Tool::Picker => "Pick colour (I)",
        }
    }
}

pub struct PixelPainter {
    pub px: Pixels,
    undo: Vec<Vec<Rgba>>,
    redo: Vec<Vec<Rgba>>,
    pub tool: Tool,
    pub color: Color32,
    pub mirror: bool,
    pub grid: bool,
    pub dirty: bool,
    /// The pixels as they were last opened or saved, so undoing back to them isn't a change.
    clean: Vec<Rgba>,
    stroking: bool,
    stroking_here: bool,
    last: Option<(usize, usize)>,
    recent: Vec<Color32>,
}

const PALETTE: [[u8; 3]; 18] = [
    [0, 0, 0],
    [64, 64, 64],
    [128, 128, 128],
    [200, 200, 200],
    [255, 255, 255],
    [120, 72, 40],
    [160, 110, 60],
    [215, 50, 50],
    [255, 140, 30],
    [255, 210, 60],
    [100, 180, 60],
    [40, 120, 50],
    [60, 200, 200],
    [50, 110, 220],
    [30, 50, 140],
    [150, 80, 200],
    [235, 100, 170],
    [250, 200, 160],
];

impl PixelPainter {
    pub fn new(px: Pixels) -> Self {
        Self {
            clean: px.data.clone(),
            px,
            undo: vec![],
            redo: vec![],
            tool: Tool::Pencil,
            color: Color32::from_rgb(215, 50, 50),
            mirror: false,
            grid: true,
            dirty: false,
            stroking: false,
            stroking_here: false,
            last: None,
            recent: vec![],
        }
    }

    pub fn from_png(bytes: &[u8]) -> Option<Self> {
        Pixels::from_png(bytes).map(Self::new)
    }

    fn snapshot(&mut self) {
        self.undo.push(self.px.data.clone());
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.px.data, prev));
            self.dirty = self.px.data != self.clean;
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.px.data, next));
            self.dirty = self.px.data != self.clean;
        }
    }

    /// Call after the picture was written to disk.
    pub fn mark_saved(&mut self) {
        self.clean = self.px.data.clone();
        self.dirty = false;
    }

    /// Replaces the picture (e.g. an imported png), scaled to the current size.
    pub fn replace_with(&mut self, other: Pixels) {
        self.snapshot();
        let (w, h) = (self.px.w, self.px.h);
        let mut out = Pixels::new(w, h);
        for y in 0..h {
            for x in 0..w {
                out.set(x, y, other.get(x * other.w / w, y * other.h / h));
            }
        }
        self.px = out;
        self.dirty = true;
    }

    pub fn resize(&mut self, w: usize, h: usize) {
        if (w, h) == (self.px.w, self.px.h) {
            return;
        }
        let old = std::mem::replace(&mut self.px, Pixels::new(w, h));
        self.undo.clear();
        self.redo.clear();
        for y in 0..h {
            for x in 0..w {
                self.px.set(x, y, old.get(x * old.w / w, y * old.h / h));
            }
        }
        self.dirty = true;
    }

    fn rgba(&self) -> Rgba {
        self.color.to_srgba_unmultiplied()
    }

    fn paint_at(&mut self, x: usize, y: usize, c: Rgba) {
        self.px.set(x, y, c);
        if self.mirror {
            self.px.set(self.px.w - 1 - x, y, c);
        }
    }

    fn line(&mut self, from: (usize, usize), to: (usize, usize), c: Rgba) {
        let (mut x0, mut y0) = (from.0 as i32, from.1 as i32);
        let (x1, y1) = (to.0 as i32, to.1 as i32);
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.paint_at(x0 as usize, y0 as usize, c);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    pub fn fill(&mut self, x: usize, y: usize, c: Rgba) {
        let target = self.px.get(x, y);
        if target == c {
            return;
        }
        let mut stack = vec![(x, y)];
        while let Some((x, y)) = stack.pop() {
            if self.px.get(x, y) != target {
                continue;
            }
            self.px.set(x, y, c);
            if x > 0 {
                stack.push((x - 1, y));
            }
            if y > 0 {
                stack.push((x, y - 1));
            }
            if x + 1 < self.px.w {
                stack.push((x + 1, y));
            }
            if y + 1 < self.px.h {
                stack.push((x, y + 1));
            }
        }
    }

    fn remember_color(&mut self) {
        let c = self.color;
        self.recent.retain(|x| *x != c);
        self.recent.insert(0, c);
        self.recent.truncate(9);
    }

    /// Toolbar and canvas. `guides` are labelled areas drawn over the canvas (uv layout).
    pub fn ui(&mut self, ui: &mut Ui, guides: &[(Rect, &str)]) {
        let typing = ui.memory(|m| m.focused().is_some());
        if !typing {
            let (z, y, shift) = ui.input(|i| (i.key_pressed(Key::Z), i.key_pressed(Key::Y), i.modifiers.shift));
            let cmd = ui.input(|i| i.modifiers.command);
            if cmd && z && shift || cmd && y {
                self.redo();
            } else if cmd && z {
                self.undo();
            } else if !cmd {
                ui.input(|i| {
                    if i.key_pressed(Key::B) {
                        self.tool = Tool::Pencil;
                    }
                    if i.key_pressed(Key::E) {
                        self.tool = Tool::Eraser;
                    }
                    if i.key_pressed(Key::G) {
                        self.tool = Tool::Fill;
                    }
                    if i.key_pressed(Key::I) {
                        self.tool = Tool::Picker;
                    }
                });
            }
        }

        ui.horizontal_wrapped(|ui| {
            for (tool, icon) in [(Tool::Pencil, Icon::Pencil), (Tool::Eraser, Icon::Eraser), (Tool::Fill, Icon::Bucket), (Tool::Picker, Icon::Dropper)] {
                if icon_button(ui, icon, 34.0, true, self.tool == tool, tool.label()).clicked() {
                    self.tool = tool;
                }
            }
            ui.add_space(6.0);
            if icon_button(ui, Icon::Undo, 34.0, true, false, "Undo (Ctrl+Z)").clicked() {
                self.undo();
            }
            if icon_button(ui, Icon::Redo, 34.0, true, false, "Redo (Ctrl+Y)").clicked() {
                self.redo();
            }
            if icon_button(ui, Icon::Mirror, 34.0, true, self.mirror, "Mirror left and right").clicked() {
                self.mirror = !self.mirror;
            }
            if icon_button(ui, Icon::Grid, 34.0, true, self.grid, "Show pixel grid").clicked() {
                self.grid = !self.grid;
            }
            ui.add_space(6.0);
            let before = self.color;
            ui.color_edit_button_srgba(&mut self.color).on_hover_text("Colour");
            if before != self.color {
                self.tool = if self.tool == Tool::Eraser || self.tool == Tool::Picker { Tool::Pencil } else { self.tool };
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            let swatches: Vec<Color32> = PALETTE.iter().map(|c| Color32::from_rgb(c[0], c[1], c[2])).chain(self.recent.iter().copied()).collect();
            for c in swatches {
                let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                checker(ui.painter(), r, 4.5);
                ui.painter().rect_filled(r, 3.0, c);
                let sel = c == self.color;
                ui.painter().rect_stroke(
                    r,
                    3.0,
                    Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { accent() } else { Color32::from_gray(80) }),
                    StrokeKind::Inside,
                );
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.color = c;
                    if self.tool != Tool::Fill {
                        self.tool = Tool::Pencil;
                    }
                }
            }
        });
        ui.add_space(6.0);

        let (w, h) = (self.px.w, self.px.h);
        let avail = ui.available_size();
        let side = (avail.x.min(avail.y - 34.0)).clamp(160.0, 560.0);
        let cell = (side / w.max(h) as f32).floor().max(1.0);
        let size = vec2(cell * w as f32, cell * h as f32);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let p = ui.painter_at(rect.expand(2.0));
        checker(&p, rect, (cell * 2.0).max(6.0));
        for y in 0..h {
            for x in 0..w {
                let c = self.px.get(x, y);
                if c[3] == 0 {
                    continue;
                }
                let r = Rect::from_min_size(rect.min + vec2(x as f32 * cell, y as f32 * cell), vec2(cell, cell));
                p.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]));
            }
        }
        if self.grid && cell >= 6.0 {
            let gc = Color32::from_white_alpha(18);
            for x in 0..=w {
                let fx = rect.left() + x as f32 * cell;
                p.line_segment([pos2(fx, rect.top()), pos2(fx, rect.bottom())], Stroke::new(1.0, gc));
            }
            for y in 0..=h {
                let fy = rect.top() + y as f32 * cell;
                p.line_segment([pos2(rect.left(), fy), pos2(rect.right(), fy)], Stroke::new(1.0, gc));
            }
        }
        for (g, label) in guides {
            let r = Rect::from_min_max(rect.min + g.min.to_vec2() * cell, rect.min + g.max.to_vec2() * cell);
            p.rect_stroke(r, 0.0, Stroke::new(1.0, accent_a(170)), StrokeKind::Inside);
            p.text(r.left_top() + vec2(3.0, 2.0), egui::Align2::LEFT_TOP, *label, egui::FontId::proportional(11.0), accent_a(220));
        }
        p.rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::from_gray(90)), StrokeKind::Outside);

        let to_px = |pos: egui::Pos2| -> Option<(usize, usize)> {
            let local = pos - rect.min;
            let (x, y) = ((local.x / cell).floor(), (local.y / cell).floor());
            (x >= 0.0 && y >= 0.0 && (x as usize) < w && (y as usize) < h).then_some((x as usize, y as usize))
        };
        if let Some(pos) = resp.hover_pos() {
            if let Some((x, y)) = to_px(pos) {
                let r = Rect::from_min_size(rect.min + vec2(x as f32 * cell, y as f32 * cell), vec2(cell, cell));
                p.rect_stroke(r, 0.0, Stroke::new(1.5, Color32::WHITE), StrokeKind::Inside);
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            }
        }
        let primary = ui.input(|i| i.pointer.primary_down());
        let secondary = ui.input(|i| i.pointer.secondary_down());
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let starts_here = pointer.is_some_and(|p| rect.contains(p)) && ui.input(|i| i.pointer.any_pressed());
        if starts_here {
            self.stroking_here = true;
        }
        if !(primary || secondary) {
            self.stroking_here = false;
        }
        let pressed = self.stroking_here && (primary || secondary);
        let _ = &resp;
        if pressed {
            if let Some((x, y)) = pointer.and_then(to_px) {
                let erase = secondary || self.tool == Tool::Eraser;
                match self.tool {
                    Tool::Picker if !erase => {
                        let c = self.px.get(x, y);
                        self.color = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3].max(1));
                        self.tool = Tool::Pencil;
                    }
                    Tool::Fill if !erase => {
                        if !self.stroking {
                            self.snapshot();
                            let c = self.rgba();
                            self.fill(x, y, c);
                            self.remember_color();
                            self.dirty = true;
                        }
                        self.stroking = true;
                    }
                    _ => {
                        if !self.stroking {
                            self.snapshot();
                            self.stroking = true;
                            self.last = None;
                            if !erase {
                                self.remember_color();
                            }
                        }
                        let c = if erase { [0, 0, 0, 0] } else { self.rgba() };
                        let from = self.last.unwrap_or((x, y));
                        self.line(from, (x, y), c);
                        self.last = Some((x, y));
                        self.dirty = true;
                    }
                }
            }
        } else {
            // A quick click can press and release between two frames.
            let click = resp.clicked() || resp.secondary_clicked();
            if click && !self.stroking {
                if let Some((x, y)) = resp.interact_pointer_pos().and_then(to_px) {
                    let erase = resp.secondary_clicked() || self.tool == Tool::Eraser;
                    match self.tool {
                        Tool::Picker if !erase => {
                            let c = self.px.get(x, y);
                            self.color = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3].max(1));
                            self.tool = Tool::Pencil;
                        }
                        Tool::Fill if !erase => {
                            self.snapshot();
                            let c = self.rgba();
                            self.fill(x, y, c);
                            self.dirty = true;
                        }
                        _ => {
                            self.snapshot();
                            let c = if erase { [0, 0, 0, 0] } else { self.rgba() };
                            self.paint_at(x, y, c);
                            self.dirty = true;
                        }
                    }
                }
            }
            self.stroking = false;
            self.last = None;
        }
        ui.label(RichText::new(format!("{w}×{h} pixels. Left click paints, right click erases. Ctrl+Z undoes.")).size(12.0).color(MUTED));
    }
}

pub fn checker(p: &egui::Painter, rect: Rect, cell: f32) {
    p.rect_filled(rect, 0.0, Color32::from_gray(58));
    let c2 = Color32::from_gray(78);
    let nx = (rect.width() / cell).ceil() as i32;
    let ny = (rect.height() / cell).ceil() as i32;
    for y in 0..ny {
        for x in 0..nx {
            if (x + y) % 2 == 0 {
                let r = Rect::from_min_size(rect.min + vec2(x as f32 * cell, y as f32 * cell), vec2(cell, cell)).intersect(rect);
                p.rect_filled(r, 0.0, c2);
            }
        }
    }
}

/// Where the parts of the app's built-in entity model sit on its 64×64 texture.
pub fn quadruped_guides() -> Vec<(Rect, &'static str)> {
    vec![
        (Rect::from_min_size(pos2(0.0, 0.0), vec2(48.0, 22.0)), "body"),
        (Rect::from_min_size(pos2(0.0, 24.0), vec2(32.0, 16.0)), "head"),
        (Rect::from_min_size(pos2(8.0, 32.0), vec2(8.0, 8.0)), "face"),
        (Rect::from_min_size(pos2(32.0, 24.0), vec2(16.0, 10.0)), "legs"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_undo_redo_mirror() {
        let mut p = PixelPainter::new(Pixels::new(4, 4));
        p.snapshot();
        p.fill(0, 0, [255, 0, 0, 255]);
        assert!(p.px.data.iter().all(|c| *c == [255, 0, 0, 255]));
        p.undo();
        assert!(p.px.data.iter().all(|c| c[3] == 0));
        assert!(!p.dirty, "undoing back to the opened picture is no change");
        p.redo();
        assert_eq!(p.px.get(3, 3), [255, 0, 0, 255]);
        assert!(p.dirty);
        p.mirror = true;
        p.paint_at(0, 1, [0, 0, 255, 255]);
        assert_eq!(p.px.get(3, 1), [0, 0, 255, 255]);
        p.line((0, 0), (3, 3), [1, 2, 3, 255]);
        assert_eq!(p.px.get(2, 2), [1, 2, 3, 255]);
        p.resize(8, 8);
        assert_eq!(p.px.w, 8);
        assert_eq!(p.px.get(7, 7), [1, 2, 3, 255]);
        let png = p.px.png();
        let back = PixelPainter::from_png(&png).unwrap();
        assert_eq!(back.px.data, p.px.data);
    }
}
