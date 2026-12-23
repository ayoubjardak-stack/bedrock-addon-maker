//! Original pixel art made in code: grass block textures, small menu icons,
//! pack icons and placeholder item textures. No files are copied from anywhere.

pub type Rgba = [u8; 4];

#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub w: usize,
    pub h: usize,
    pub data: Vec<Rgba>,
}

impl Pixels {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, data: vec![[0, 0, 0, 0]; w * h] }
    }
    pub fn set(&mut self, x: usize, y: usize, c: Rgba) {
        if x < self.w && y < self.h {
            self.data[y * self.w + x] = c;
        }
    }
    pub fn get(&self, x: usize, y: usize) -> Rgba {
        self.data[y.min(self.h - 1) * self.w + x.min(self.w - 1)]
    }
    pub fn flat(&self) -> Vec<u8> {
        self.data.iter().flatten().copied().collect()
    }
    /// Each pixel becomes an n by n square, so pixel art stays sharp.
    pub fn scaled(&self, n: usize) -> Self {
        let mut out = Pixels::new(self.w * n, self.h * n);
        for y in 0..out.h {
            for x in 0..out.w {
                out.set(x, y, self.get(x / n, y / n));
            }
        }
        out
    }

    pub fn from_png(bytes: &[u8]) -> Option<Self> {
        let img = image::load_from_memory(bytes).ok()?.to_rgba8();
        let (w, h) = (img.width() as usize, img.height() as usize);
        if w == 0 || h == 0 || w > 1024 || h > 1024 {
            return None;
        }
        let data = img.as_raw().chunks(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
        Some(Self { w, h, data })
    }
    pub fn png(&self) -> Vec<u8> {
        let img = image::RgbaImage::from_raw(self.w as u32, self.h as u32, self.flat()).unwrap();
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
        buf.into_inner()
    }
}

fn hash(x: usize, y: usize, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

fn pick(x: usize, y: usize, seed: u32, colors: &[Rgba]) -> Rgba {
    colors[(hash(x, y, seed) as usize) % colors.len()]
}

const GREENS: [Rgba; 4] = [
    [95, 159, 53, 255],
    [79, 138, 44, 255],
    [110, 176, 66, 255],
    [88, 150, 49, 255],
];
const DIRT: [Rgba; 5] = [
    [134, 96, 67, 255],
    [112, 80, 55, 255],
    [150, 110, 77, 255],
    [121, 87, 60, 255],
    [98, 70, 49, 255],
];

pub fn grass_top() -> Pixels {
    let mut p = Pixels::new(16, 16);
    for y in 0..16 {
        for x in 0..16 {
            p.set(x, y, pick(x, y, 7, &GREENS));
        }
    }
    p
}

pub fn grass_side() -> Pixels {
    let mut p = Pixels::new(16, 16);
    for y in 0..16 {
        for x in 0..16 {
            let drip = 3 + (hash(x, 0, 11) % 3) as usize; // green reaches 3..5 rows down
            let c = if y < drip {
                pick(x, y, 7, &GREENS)
            } else if hash(x, y, 5) % 23 == 0 {
                [127, 127, 127, 255] // a few small stones
            } else {
                pick(x, y, 3, &DIRT)
            };
            p.set(x, y, c);
        }
    }
    p
}

/// Draws a small isometric grass block into an image (used for pack icons).
pub fn iso_block(size: usize) -> Pixels {
    let top = grass_top();
    let side = grass_side();
    let mut out = Pixels::new(size, size);
    let s = size as f32;
    let w = s * 0.86;
    let cx = s / 2.0;
    let y0 = s * 0.06;
    let h = w; // full cube height on screen is w * 1.0
    let t = (cx, y0);
    let r = (cx + w / 2.0, y0 + h / 4.0);
    let b = (cx, y0 + h / 2.0);
    let l = (cx - w / 2.0, y0 + h / 4.0);
    let down = h / 2.0;
    let solve = |o: (f32, f32), u: (f32, f32), v: (f32, f32), p: (f32, f32)| -> Option<(f32, f32)> {
        let det = u.0 * v.1 - u.1 * v.0;
        let dx = p.0 - o.0;
        let dy = p.1 - o.1;
        let a = (dx * v.1 - dy * v.0) / det;
        let bb = (u.0 * dy - u.1 * dx) / det;
        ((0.0..1.0).contains(&a) && (0.0..1.0).contains(&bb)).then_some((a, bb))
    };
    let shade = |c: Rgba, f: f32| -> Rgba {
        [(c[0] as f32 * f) as u8, (c[1] as f32 * f) as u8, (c[2] as f32 * f) as u8, 255]
    };
    for py in 0..size {
        for px in 0..size {
            let p = (px as f32 + 0.5, py as f32 + 0.5);
            let tu = (r.0 - t.0, r.1 - t.1);
            let tv = (l.0 - t.0, l.1 - t.1);
            if let Some((a, bb)) = solve(t, tu, tv, p) {
                out.set(px, py, top.get((a * 16.0) as usize, (bb * 16.0) as usize));
            } else if let Some((a, bb)) = solve(l, (b.0 - l.0, b.1 - l.1), (0.0, down), p) {
                out.set(px, py, shade(side.get((a * 16.0) as usize, (bb * 16.0) as usize), 0.82));
            } else if let Some((a, bb)) = solve(b, (r.0 - b.0, r.1 - b.1), (0.0, down), p) {
                out.set(px, py, shade(side.get((a * 16.0) as usize, (bb * 16.0) as usize), 0.64));
            }
        }
    }
    out
}

pub fn pack_icon_png() -> Vec<u8> {
    let small = iso_block(32);
    // Scale up with hard edges so it stays pixel-looking in game.
    let mut big = Pixels::new(128, 128);
    for y in 0..128 {
        for x in 0..128 {
            big.set(x, y, small.get(x / 4, y / 4));
        }
    }
    big.png()
}

/// A simple gem-shaped placeholder texture, coloured from the item id.
pub fn item_placeholder(id: &str) -> Pixels {
    let seed = id.bytes().fold(17u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    let palettes: [[Rgba; 3]; 6] = [
        [[214, 48, 49, 255], [255, 118, 117, 255], [120, 20, 24, 255]],
        [[9, 132, 227, 255], [116, 185, 255, 255], [8, 60, 110, 255]],
        [[0, 184, 148, 255], [85, 239, 196, 255], [0, 90, 70, 255]],
        [[253, 203, 110, 255], [255, 234, 167, 255], [160, 110, 20, 255]],
        [[162, 155, 254, 255], [210, 205, 255, 255], [80, 60, 160, 255]],
        [[232, 67, 147, 255], [253, 121, 168, 255], [120, 20, 70, 255]],
    ];
    let [base, light, dark] = palettes[(seed as usize) % palettes.len()];
    let mut p = Pixels::new(16, 16);
    for y in 0..16i32 {
        for x in 0..16i32 {
            let d = (x - 8).abs() + (y - 8).abs();
            if d <= 6 {
                let c = if d == 6 {
                    dark
                } else if x < 8 && y < 8 && d <= 3 {
                    light
                } else {
                    base
                };
                p.set(x as usize, y as usize, c);
            }
        }
    }
    p
}

#[cfg(test)]
pub fn item_placeholder_png(id: &str) -> Vec<u8> {
    item_placeholder(id).png()
}

pub fn parse_hex(s: &str) -> Rgba {
    let h = s.trim().trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).unwrap_or(0x888888);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8, 255]
}

fn tint(c: Rgba, f: f32) -> Rgba {
    let m = |x: u8| (x as f32 * f).clamp(0.0, 255.0) as u8;
    [m(c[0]), m(c[1]), m(c[2]), 255]
}

/// A bevelled block texture with a little noise, coloured from the block id.
pub fn block_placeholder(id: &str) -> Pixels {
    let seed = id.bytes().fold(7u32, |h, b| h.wrapping_mul(33).wrapping_add(b as u32));
    let bases: [Rgba; 6] = [
        [190, 50, 60, 255],
        [60, 120, 200, 255],
        [70, 170, 110, 255],
        [210, 170, 70, 255],
        [140, 110, 190, 255],
        [150, 150, 155, 255],
    ];
    let base = bases[(seed as usize) % bases.len()];
    let mut p = Pixels::new(16, 16);
    for y in 0..16 {
        for x in 0..16 {
            let n = 0.88 + (hash(x, y, seed) % 25) as f32 / 100.0;
            let f = if x == 0 || y == 0 {
                1.25
            } else if x == 15 || y == 15 {
                0.65
            } else if (x == 1 || y == 1) && x < 15 && y < 15 {
                1.1
            } else {
                n
            };
            p.set(x, y, tint(base, f));
        }
    }
    p
}

/// 64x64 texture for the four-legged entity model, in the spawn egg colours.
pub fn entity_placeholder(base: &str, spots: &str) -> Pixels {
    let base = parse_hex(base);
    let spots = parse_hex(spots);
    let mut p = Pixels::new(64, 64);
    // body uv (0,0) 48x22, head uv (0,24) 32x16, legs uv (32,24) 16x10
    let areas = [(0, 0, 48, 22, 1.0), (0, 24, 32, 16, 1.08), (32, 24, 16, 10, 0.8)];
    for (ax, ay, w, h, f) in areas {
        for y in ay..ay + h {
            for x in ax..ax + w {
                let r = hash(x, y, 9);
                let c = if r % 9 == 0 { spots } else { tint(base, f * (0.92 + (r % 16) as f32 / 100.0)) };
                p.set(x, y, c);
            }
        }
    }
    // face: front of head is at (8, 32), 8x8
    let eye = [20, 20, 24, 255];
    let white = [235, 235, 235, 255];
    for (x, y, c) in [(9, 35, white), (10, 35, eye), (13, 35, eye), (14, 35, white), (9, 36, white), (10, 36, eye), (13, 36, eye), (14, 36, white)] {
        p.set(x, y, c);
    }
    for x in 10..14 {
        p.set(x, 38, tint(base, 0.6));
    }
    p
}

/// Builds an image from rows of characters. `.` is transparent.
pub fn from_rows(rows: &[&str], palette: &[(char, Rgba)]) -> Pixels {
    let h = rows.len();
    let w = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0);
    let mut p = Pixels::new(w, h);
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if let Some((_, c)) = palette.iter().find(|(k, _)| *k == ch) {
                p.set(x, y, *c);
            }
        }
    }
    p
}

pub fn pickaxe_icon() -> Pixels {
    from_rows(
        &[
            "....ccccccc.....",
            "..cCCCCCCCCcc...",
            ".cCc....wwcCCc..",
            "cCc.....wwc.cCc.",
            "cc.....ww....cCc",
            "c.....ww......cc",
            "......ww.......c",
            ".....ww.........",
            "....ww..........",
            "...ww...........",
            "..ww............",
            ".ww.............",
            "ww..............",
        ],
        &[
            ('c', [40, 150, 160, 255]),
            ('C', [90, 220, 220, 255]),
            ('w', [150, 105, 60, 255]),
        ],
    )
}

pub fn chest_icon() -> Pixels {
    from_rows(
        &[
            ".DDDDDDDDDDDDDD.",
            "DBBBBBBBBBBBBBBD",
            "DBbbbbbbbbbbbbBD",
            "DBbbbbbbbbbbbbBD",
            "DDDDDDDYYDDDDDDD",
            "DBBBBBBYYBBBBBBD",
            "DBbbbbbbbbbbbbBD",
            "DBbbbbbbbbbbbbBD",
            "DBbbbbbbbbbbbbBD",
            "DBbbbbbbbbbbbbBD",
            "DBBBBBBBBBBBBBBD",
            ".DDDDDDDDDDDDDD.",
        ],
        &[
            ('D', [70, 45, 22, 255]),
            ('B', [160, 110, 50, 255]),
            ('b', [128, 86, 38, 255]),
            ('Y', [230, 200, 80, 255]),
        ],
    )
}

pub fn showcase_icon() -> Pixels {
    from_rows(
        &[
            "FFFFFFFFFFFFFFFF",
            "FsssssssssssssSF",
            "FssssssssssyysSF",
            "FssssssssssyysSF",
            "FssssgsssssssssF",
            "FsssgGgssssssssF",
            "FssgGGGgssgsssSF",
            "FsgGGGGGggGgssSF",
            "FgGGGGGGGGGGggSF",
            "FGGGGGGGGGGGGGGF",
            "FFFFFFFFFFFFFFFF",
        ],
        &[
            ('F', [120, 82, 45, 255]),
            ('s', [70, 110, 170, 255]),
            ('S', [60, 95, 150, 255]),
            ('y', [250, 215, 90, 255]),
            ('g', [70, 130, 50, 255]),
            ('G', [95, 160, 60, 255]),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pngs_decode() {
        for bytes in [pack_icon_png(), item_placeholder_png("ruby")] {
            let img = image::load_from_memory(&bytes).unwrap();
            assert!(img.width() == 128 || img.width() == 16);
        }
        let block = iso_block(64);
        assert!(block.data.iter().any(|c| c[3] == 255));
        assert_eq!(pickaxe_icon().w, 16);
    }
}
