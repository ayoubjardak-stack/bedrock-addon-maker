//! Material sets: one material (like Ruby) and everything made from it in one go: the gem or
//! ingot, tools, a sword, armor and an ore block, each with its texture in the material's
//! colour, crafting recipes and repair item. Other add-on makers make you build these one by one.

use crate::art::{Pixels, Rgba};
use crate::content::{BlockDef, ItemDef};
use crate::project::identifier;
use crate::templates;

#[derive(Clone, Debug, PartialEq)]
pub struct SetForm {
    pub name: String,
    /// Like "#d63031".
    pub color: String,
    /// How strong it is: "iron", "diamond" or "netherite".
    pub strength: String,
    /// "gem" or "ingot".
    pub material: String,
    pub tools: bool,
    pub sword: bool,
    pub armor: bool,
    pub ore: bool,
}

impl Default for SetForm {
    fn default() -> Self {
        Self {
            name: "Ruby".into(),
            color: "#d63031".into(),
            strength: "diamond".into(),
            material: "gem".into(),
            tools: true,
            sword: true,
            armor: true,
            ore: true,
        }
    }
}

pub struct MadeSet {
    pub items: Vec<ItemDef>,
    pub ore: Option<BlockDef>,
}

fn grid(rows: [&str; 9], m: &str) -> Vec<String> {
    rows.iter().map(|r| if *r == "M" { m.to_string() } else { r.to_string() }).collect()
}

/// The parts of a set. `ns` is the add-on's namespace, used to point recipes at the material.
pub fn make(form: &SetForm, ns: &str) -> Result<MadeSet, String> {
    let name = form.name.trim();
    if name.is_empty() {
        return Err("Give the material a name, like Ruby.".into());
    }
    let base_id = identifier(name);
    if base_id.is_empty() {
        return Err("Use letters or numbers in the material's name.".into());
    }
    let color = form.color.trim().to_string();
    let strength = match form.strength.as_str() {
        "iron" | "diamond" | "netherite" => form.strength.as_str(),
        _ => "diamond",
    };
    let mat_id = format!("{ns}:{base_id}");
    let mut items = vec![];

    let mut material = templates::build("material", "");
    material.template = if form.material == "ingot" { "ingot".into() } else { "gem".into() };
    material.display_name = name.to_string();
    material.id = base_id.clone();
    material.tier = "custom".into();
    material.color = color.clone();
    items.push(material);

    let mut piece = |key: &str, label: &str, rows: [&str; 9]| {
        let mut it = templates::build(key, strength);
        it.display_name = format!("{name} {label}");
        it.id = identifier(&it.display_name);
        it.tier = "custom".into();
        it.color = color.clone();
        it.repair_item = mat_id.clone();
        it.craft = true;
        it.craft_count = 1;
        it.craft_grid = grid(rows, &mat_id);
        items.push(it);
    };
    if form.sword {
        piece("sword", "Sword", ["", "M", "", "", "M", "", "", "stick", ""]);
    }
    if form.tools {
        piece("pickaxe", "Pickaxe", ["M", "M", "M", "", "stick", "", "", "stick", ""]);
        piece("axe", "Axe", ["M", "M", "", "M", "stick", "", "", "stick", ""]);
        piece("shovel", "Shovel", ["", "M", "", "", "stick", "", "", "stick", ""]);
        piece("hoe", "Hoe", ["M", "M", "", "", "stick", "", "", "stick", ""]);
    }
    if form.armor {
        piece("helmet", "Helmet", ["M", "M", "M", "M", "", "M", "", "", ""]);
        piece("chestplate", "Chestplate", ["M", "", "M", "M", "M", "M", "M", "M", "M"]);
        piece("leggings", "Leggings", ["M", "M", "M", "M", "", "M", "M", "", "M"]);
        piece("boots", "Boots", ["", "", "", "M", "", "M", "M", "", "M"]);
    }
    let ore = form.ore.then(|| {
        let mut b = crate::picker::block("ore");
        // The ore gets its own picture in the material's colour, not the game's diamond ore.
        b.game_textures.clear();
        b.display_name = format!("{name} Ore");
        b.id = identifier(&b.display_name);
        b.drops = "item".into();
        b.drop_item = mat_id.clone();
        b.drop_min = 1;
        b.drop_max = 1;
        b
    });
    Ok(MadeSet { items, ore })
}

/// [base, light, dark] shades of a material colour.
pub fn shades(hex: &str) -> [Rgba; 3] {
    let c = crate::art::parse_hex(hex);
    let k = |f: f32| [(c[0] as f32 * f).min(255.0) as u8, (c[1] as f32 * f).min(255.0) as u8, (c[2] as f32 * f).min(255.0) as u8, 255];
    let light = [c[0].saturating_add(70), c[1].saturating_add(70), c[2].saturating_add(70), 255];
    [k(1.0), light, k(0.55)]
}

/// The ore block's texture with its spots in the material's colour.
pub fn ore_texture(block: &BlockDef, hex: &str) -> Pixels {
    let mut px = crate::picker::block_face("ore", &block.id, "All sides");
    let [base, light, dark] = shades(hex);
    for p in px.data.iter_mut() {
        let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
        // The stone is grey; the spots are the coloured pixels.
        if (r - g).abs() + (g - b).abs() + (r - b).abs() > 40 {
            let lum = (r + g + b) as f32 / 3.0 / 255.0;
            *p = if lum > 0.72 {
                light
            } else if lum > 0.45 {
                base
            } else {
                dark
            };
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_a_whole_set_with_recipes_and_colour() {
        let set = make(&SetForm::default(), "ayub").unwrap();
        let names: Vec<&str> = set.items.iter().map(|i| i.display_name.as_str()).collect();
        assert_eq!(
            names,
            ["Ruby", "Ruby Sword", "Ruby Pickaxe", "Ruby Axe", "Ruby Shovel", "Ruby Hoe", "Ruby Helmet", "Ruby Chestplate", "Ruby Leggings", "Ruby Boots"]
        );
        let sword = &set.items[1];
        assert_eq!(sword.repair_item, "ayub:ruby");
        assert_eq!(sword.craft_grid[1], "ayub:ruby");
        assert_eq!(sword.craft_grid[7], "stick");
        assert!(sword.durability >= 1000, "diamond strength");
        // Textures take the chosen colour.
        let red = templates::icon(sword);
        let blue_form = SetForm { color: "#2050e0".into(), ..SetForm::default() };
        let blue = templates::icon(&make(&blue_form, "ayub").unwrap().items[1]);
        assert_ne!(red, blue);
        let ore = set.ore.unwrap();
        assert_eq!(ore.drop_item, "ayub:ruby");
        let tex = ore_texture(&ore, "#d63031");
        assert!(tex.data.iter().any(|p| p[0] > 150 && p[1] < 90), "red spots");
        assert!(make(&SetForm { name: "  ".into(), ..SetForm::default() }, "ayub").is_err());
    }

    #[test]
    fn every_piece_saves_in_an_addon() {
        let (_t, mut w) = crate::project::tests::ws();
        let slug = w.create_addon(&crate::project::tests::new("Gems")).unwrap();
        let ns = w.get(&slug).unwrap().meta.namespace.clone();
        let set = make(&SetForm::default(), &ns).unwrap();
        for it in set.items {
            w.save_part(&slug, None, crate::project::PartDef::Item(it)).unwrap();
        }
        w.save_part(&slug, None, crate::project::PartDef::Block(set.ore.unwrap())).unwrap();
        let a = w.get(&slug).unwrap();
        assert_eq!(a.meta.items.len(), 10);
        assert_eq!(a.meta.blocks.len(), 1);
        assert!(crate::check::check(a).iter().all(|i| !i.error), "{:?}", crate::check::check(a));
    }
}
