//! The "Select item" screen: every kind of thing you can add, in categories,
//! like the phone app. Also the drawn pictures for its tiles and the starting
//! textures of block presets.

use crate::art::{self, Pixels, Rgba};
use crate::content::{BlockDef, EntityDef, ItemDef, RecipeDef, RecipeKind};
use crate::templates;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Make {
    /// An item template from `templates.rs`.
    Item(&'static str),
    /// A throwing item: icon key, entity it throws, name.
    Throw(&'static str, &'static str, &'static str),
    /// Golden food: shiny, can always be eaten.
    GoldenFood,
    /// An item from one of the extra drawings: drawing key and name.
    Drawn(&'static str, &'static str),
    /// All four armor pieces of one material.
    ArmorSet(&'static str),
    /// One armor piece in a set material: (helmet/chestplate/leggings/boots, material).
    ArmorPiece(&'static str, &'static str),
    Block(&'static str),
    Entity(&'static str),
    Recipe(RecipeKind),
    Tick,
    Scripts,
    /// A built-in Bedrock geometry starter.
    Model(&'static str),
    /// A model imported into the user's own template library.
    UserModel(PathBuf),
    /// A material with its tools, sword, armor and ore.
    MaterialSet,
}

#[derive(Clone)]
pub struct Entry {
    pub name: &'static str,
    pub about: &'static str,
    pub make: Make,
}

#[derive(Clone)]
pub struct Category {
    pub name: &'static str,
    pub entries: Vec<Entry>,
}

fn e(name: &'static str, about: &'static str, make: Make) -> Entry {
    Entry { name, about, make }
}

fn from_templates(group: &str) -> Vec<Entry> {
    templates::TEMPLATES.iter().filter(|t| t.group == group).map(|t| e(t.name, t.about, Make::Item(t.key))).collect()
}

pub fn catalog() -> Vec<Category> {
    use Make::*;
    let mut items = from_templates("Other");
    items.retain(|x| x.make != Item("blank"));
    for (key, name, about) in [
        ("ingot", "Ingot", "A metal bar to craft with."),
        ("nugget", "Nugget", "A small piece of metal."),
        ("gem", "Gem", "A cut gem, like a diamond."),
        ("dust", "Dust", "A pile of powder, like redstone."),
        ("orb", "Orb", "A shiny magic orb."),
        ("coin", "Coin", "A coin, for trading or collecting."),
        ("ring", "Ring", "A ring with a gem."),
        ("key", "Key", "A key, for maps and quests."),
        ("stick", "Stick", "A handle to craft tools with."),
        ("wand", "Magic wand", "A shiny wand you hold like a tool."),
    ] {
        items.push(e(name, about, Drawn(key, name)));
    }
    items.push(e("Blank item", "An empty item to set up yourself.", Item("blank")));
    let mut foods = from_templates("Food and drink");
    foods.push(e("Golden food", "Shiny food you can eat even when full, like a golden apple.", GoldenFood));
    foods.push(e("Bread", "Fills 5 hunger points.", Drawn("bread", "Bread")));
    foods.push(e("Carrot", "A quick snack.", Drawn("carrot", "Carrot")));
    foods.push(e("Steak", "Cooked meat that fills 8 hunger points.", Drawn("steak", "Steak")));
    vec![
        Category {
            name: "Material set",
            entries: vec![e(
                "Material set",
                "A new material, like Ruby, with its tools, sword, armor and ore in one go, all in its colour and with crafting recipes.",
                MaterialSet,
            )],
        },
        Category { name: "Combat", entries: from_templates("Weapons") },
        Category { name: "Tools", entries: from_templates("Tools") },
        Category {
            name: "Ranged",
            entries: vec![
                e("Bow", "Shoots arrows. Hold to draw for more power.", Item("bow")),
                e("Crossbow", "Loads an arrow while you hold it, then shoots.", Item("crossbow")),
            ],
        },
        Category {
            name: "Throwables",
            entries: vec![
                e("Snowball", "Thrown like a snowball when used.", Item("throwable")),
                e("Egg", "Thrown like an egg. It can hatch chickens.", Throw("egg", "minecraft:egg", "Throwing Egg")),
                e("Ender pearl", "Teleports you where it lands.", Throw("pearl", "minecraft:ender_pearl", "Ender Orb")),
                e("Experience bottle", "Breaks into experience orbs.", Throw("xp_bottle", "minecraft:xp_bottle", "Experience Flask")),
                e("Wind charge", "Bursts into a gust that pushes things away.", Throw("wind_charge", "minecraft:wind_charge_projectile", "Gust Charge")),
            ],
        },
        Category {
            name: "Armor set",
            entries: {
                let mut v = from_templates("Armor");
                v.push(e("Full set", "Helmet, chestplate, leggings and boots in one go.", ArmorSet("iron")));
                v
            },
        },
        Category {
            name: "Vanilla armor",
            // Each piece on its own, then the whole set, for every material.
            entries: templates::ARMOR_TIERS
                .iter()
                .filter(|t| t.key != "custom")
                .flat_map(|t| {
                    let mut v: Vec<Entry> = [("helmet", "Helmet"), ("chestplate", "Chestplate"), ("leggings", "Leggings"), ("boots", "Boots")]
                        .into_iter()
                        .map(|(k, n)| e(leak(format!("{} {n}", t.name)), "One armor piece in this material.", ArmorPiece(k, t.key)))
                        .collect();
                    v.push(e(leak(format!("{} full set", t.name)), "All four armor pieces in this material.", ArmorSet(t.key)));
                    v
                })
                .collect(),
        },
        Category { name: "Items", entries: items },
        Category { name: "Foods", entries: foods },
        Category {
            name: "Building block",
            entries: vec![
                e("Block", "A plain solid block.", Block("block")),
                e("Log", "A pillar with a different top and bottom, like a log.", Block("log")),
                e("Glass", "See-through, like glass. Drops nothing.", Block("glass")),
                e("Leaves", "Leaves with see-through holes. Burns.", Block("leaves")),
                e("Ice", "Slippery, like ice.", Block("ice")),
            ],
        },
        Category {
            name: "Functional block",
            entries: vec![e("Ore", "Drops an item when mined, like diamond ore.", Block("ore")), e("Light block", "Glows like glowstone.", Block("glowing"))],
        },
        Category {
            name: "Custom mobs",
            entries: vec![
                e("Animal", "A friendly four-legged mob.", Entity("animal")),
                e("Monster", "A hostile mob that attacks players.", Entity("monster")),
                e("Custom model", "A mob with a model you import from Blockbench.", Entity("custom")),
            ],
        },
        Category {
            name: "Recipe",
            entries: vec![
                e("Shaped recipe", "Crafting with a pattern in the 3x3 grid.", Recipe(RecipeKind::Shaped)),
                e("Shapeless recipe", "Crafting with items in any order.", Recipe(RecipeKind::Shapeless)),
                e("Furnace recipe", "Smelting one item into another.", Recipe(RecipeKind::Furnace)),
            ],
        },
        Category { name: "Function", entries: vec![e("Tick function", "Commands that run every game tick.", Tick)] },
        Category { name: "Scripts", entries: vec![e("Scripts", "Turn on the Script API and write JavaScript.", Scripts)] },
        Category { name: "3D Models", entries: crate::model_templates::PRESETS.iter().map(|p| e(p.name, p.about, Model(p.key))).collect() },
    ]
}

/// Does the entry come in materials (wood to netherite)?
pub fn has_tiers(make: &Make) -> bool {
    match make {
        Make::Item(k) => templates::find(k).is_some_and(|t| !templates::tiers_of(t).is_empty()),
        _ => false,
    }
}

// ------------------------------------------------------------------ what each entry makes

/// Entry names made at run time live as long as the app.
fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

pub fn item(make: &Make, tier: &str) -> Option<ItemDef> {
    let mut it = item_from_template(make, tier)?;
    use_game_pictures(&mut it, make);
    Some(it)
}

fn item_from_template(make: &Make, tier: &str) -> Option<ItemDef> {
    Some(match make {
        Make::ArmorPiece(k, t) => templates::build(k, t),
        Make::Item(k) => {
            let tp = templates::find(k)?;
            let tier = if templates::tiers_of(tp).iter().any(|t| t.key == tier) { tier } else { "iron" };
            templates::build(k, tier)
        }
        Make::Throw(icon, entity, name) => {
            let mut it = templates::build("throwable", "");
            it.template = (*icon).into();
            it.throws = (*entity).into();
            it.display_name = (*name).into();
            if *icon == "xp_bottle" {
                it.max_stack = 64;
            }
            it
        }
        Make::Drawn(key, name) => {
            let base = match *key {
                "bread" | "carrot" | "steak" => "food",
                "wand" => "blank",
                _ => "material",
            };
            let mut it = templates::build(base, "");
            it.template = (*key).into();
            it.display_name = (*name).into();
            match *key {
                "bread" => {
                    it.nutrition = 5;
                    it.saturation = 0.6;
                }
                "carrot" => {
                    it.nutrition = 3;
                    it.saturation = 0.6;
                }
                "steak" => {
                    it.nutrition = 8;
                    it.saturation = 0.8;
                }
                "wand" => {
                    it.max_stack = 1;
                    it.hand_equipped = true;
                    it.glint = true;
                    it.category = "equipment".into();
                }
                "orb" => it.glint = true,
                "ring" => {
                    it.glint = true;
                    it.max_stack = 16;
                }
                "key" | "coin" => it.max_stack = 16,
                _ => {}
            }
            it
        }
        Make::GoldenFood => {
            let mut it = templates::build("food", "");
            it.template = "golden_food".into();
            it.display_name = "Golden Fruit".into();
            it.glint = true;
            it.can_always_eat = true;
            it.saturation = 1.2;
            it.rarity = "rare".into();
            it
        }
        _ => return None,
    })
}

/// The four pieces of a full armor set.
pub fn armor_set(tier: &str) -> Vec<ItemDef> {
    ["helmet", "chestplate", "leggings", "boots"]
        .iter()
        .map(|k| {
            let mut it = templates::build(k, tier);
            use_game_pictures(&mut it, &Make::Item(k));
            it
        })
        .collect()
}

pub fn block(look: &str) -> BlockDef {
    let mut b = BlockDef { look: look.into(), ..Default::default() };
    match look {
        "log" => {
            b.display_name = "Log".into();
            b.top_bottom = true;
            b.sound = "wood".into();
            b.destroy_time = 2.0;
            b.resistance = 2.0;
            b.flammable = true;
        }
        "glass" => {
            b.display_name = "Glass".into();
            b.render = "blend".into();
            b.sound = "glass".into();
            b.destroy_time = 0.3;
            b.resistance = 0.3;
            b.light_dampening = 0;
            b.drops = "nothing".into();
        }
        "leaves" => {
            b.display_name = "Leaves".into();
            b.render = "alpha_test".into();
            b.sound = "grass".into();
            b.destroy_time = 0.2;
            b.resistance = 0.2;
            b.light_dampening = 1;
            b.flammable = true;
            b.category = "nature".into();
        }
        "ice" => {
            b.display_name = "Ice".into();
            b.sound = "glass".into();
            b.friction = 0.02;
            b.destroy_time = 0.5;
            b.resistance = 0.5;
            b.render = "blend".into();
            b.light_dampening = 2;
        }
        "ore" => {
            b.display_name = "Ore".into();
            b.destroy_time = 3.0;
            b.resistance = 3.0;
            b.drops = "item".into();
            b.drop_item = "minecraft:diamond".into();
            b.category = "nature".into();
        }
        "glowing" => {
            b.display_name = "Light Block".into();
            b.light = 15;
            b.sound = "glass".into();
            b.destroy_time = 0.3;
            b.resistance = 0.3;
        }
        _ => b.display_name = "Block".into(),
    }
    b.game_textures = block_game_textures(look, b.top_bottom);
    b
}

pub fn entity(kind: &str) -> EntityDef {
    let mut x = EntityDef::default();
    match kind {
        "monster" => {
            x.display_name = "Monster".into();
            x.hostile = true;
            x.damage = 4;
            x.health = 24;
            x.egg_base = "#3f6b3a".into();
            x.egg_spots = "#1e2b1a".into();
        }
        "custom" => {
            x.display_name = "Custom Mob".into();
            x.model = "custom".into();
        }
        _ => x.display_name = "Animal".into(),
    }
    x
}

pub fn recipe(kind: RecipeKind) -> RecipeDef {
    RecipeDef { id: String::new(), kind, grid: vec![String::new(); 9], result: String::new(), count: 1 }
}

// ------------------------------------------------------------------ pictures

/// A tile picture: flat pixel art, or a block drawn in 3D from a top and a side.
pub enum Pic {
    Flat(Pixels),
    /// 32x16: top face on the left half, side face on the right.
    Block(Pixels),
}

fn c(r: u8, g: u8, b: u8) -> Rgba {
    [r, g, b, 255]
}

fn noise(x: usize, y: usize, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

fn shade(c0: Rgba, f: f32) -> Rgba {
    let m = |x: u8| (x as f32 * f).clamp(0.0, 255.0) as u8;
    [m(c0[0]), m(c0[1]), m(c0[2]), c0[3]]
}

/// A 16x16 face of a block preset. `face` is "Sides", "Top", "Bottom" or "All sides".
pub fn block_face(look: &str, seed: &str, face: &str) -> Pixels {
    let top = face == "Top" || face == "Bottom";
    let mut p = Pixels::new(16, 16);
    let s = seed.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    for y in 0..16 {
        for x in 0..16 {
            let n = noise(x, y, s);
            let f = 0.88 + (n % 24) as f32 / 100.0;
            let col = match look {
                "log" if top => {
                    let d = ((x as f32 - 7.5).powi(2) + (y as f32 - 7.5).powi(2)).sqrt();
                    if d > 7.0 {
                        shade(c(104, 80, 48), f)
                    } else if (d as usize).is_multiple_of(3) {
                        shade(c(150, 116, 68), f)
                    } else {
                        shade(c(184, 148, 90), f)
                    }
                }
                "log" => {
                    let stripe = if (x + (n % 2) as usize).is_multiple_of(4) { 0.7 } else { 1.0 };
                    shade(c(110, 84, 50), f * stripe)
                }
                "glass" => {
                    let edge = x == 0 || y == 0 || x == 15 || y == 15;
                    if edge {
                        c(200, 230, 240)
                    } else if (x == 3 && y > 2 && y < 6) || (x == 4 && y == 3) || (x == 11 && y == 11) {
                        [255, 255, 255, 230]
                    } else {
                        [190, 225, 240, 40]
                    }
                }
                "leaves" => {
                    if n.is_multiple_of(7) {
                        [0, 0, 0, 0]
                    } else {
                        shade(c(60, 140, 50), f * if n.is_multiple_of(5) { 0.75 } else { 1.0 })
                    }
                }
                "ice" => {
                    if (x + y * 3 + (n % 3) as usize).is_multiple_of(11) {
                        [235, 250, 255, 220]
                    } else {
                        let b = shade(c(140, 190, 245), f);
                        [b[0], b[1], b[2], 210]
                    }
                }
                "ore" => {
                    let spot = noise(x / 2, y / 2, s ^ 99).is_multiple_of(6);
                    if spot {
                        shade(c(80, 225, 215), f)
                    } else {
                        shade(c(125, 125, 125), f)
                    }
                }
                "glowing" => {
                    if n.is_multiple_of(4) {
                        shade(c(255, 236, 150), f)
                    } else {
                        shade(c(220, 160, 60), f)
                    }
                }
                _ => return art::block_placeholder(&format!("{seed}{}", if top { "_top" } else { "" })),
            };
            p.set(x, y, col);
        }
    }
    p
}

fn atlas(top: &Pixels, side: &Pixels) -> Pixels {
    let mut a = Pixels::new(32, 16);
    for y in 0..16 {
        for x in 0..16 {
            a.set(x, y, top.get(x, y));
            a.set(16 + x, y, side.get(x, y));
        }
    }
    a
}

fn grass_atlas() -> Pixels {
    atlas(&art::grass_top(), &art::grass_side())
}

/// Pixel maps for the pictures that aren't items.
fn map_pic(key: &str) -> Option<Pixels> {
    let rows: &[&str] = match key {
        "recipe" => &[
            "................",
            ".oooooooooooooo.",
            ".obbbobbbbobbbo.",
            ".obBbobBBbobBbo.",
            ".obbbobbbbobbbo.",
            ".oooooooooooooo.",
            ".obbbobbbbobbbo.",
            ".obBbobBBbobBbo.",
            ".obbbobbbbobbbo.",
            ".oooooooooooooo.",
            ".obbbobbbbobbbo.",
            ".obBbobBBbobBbo.",
            ".obbbobbbbobbbo.",
            ".oooooooooooooo.",
            "................",
            "................",
        ],
        "shapeless" => &[
            "................",
            "......oooo......",
            ".....obbbbo.....",
            "......oBBo......",
            ".....obbbbo.....",
            "....obbBBbbo....",
            "...obbBBBBbbo...",
            "..obbBBBBBBbbo..",
            "..obBBBBBBBBbo..",
            "..obBBBBBBBBbo..",
            "..obbBBBBBBbbo..",
            "...obbbbbbbbo...",
            "....oooooooo....",
            "................",
            "................",
            "................",
        ],
        "furnace" => &[
            "................",
            ".oooooooooooooo.",
            ".oggggggggggggo.",
            ".ogGGGGGGGGGGgo.",
            ".oggggggggggggo.",
            ".ogooooooooooGo.",
            ".ogoGGGGGGGGoGo.",
            ".ogoGrrRRrrGoGo.",
            ".ogoGRrrrrRGoGo.",
            ".ogoGGGGGGGGoGo.",
            ".ogooooooooooGo.",
            ".oggggggggggggo.",
            ".oGGGGGGGGGGGGo.",
            ".oooooooooooooo.",
            "................",
            "................",
        ],
        "function" => &[
            "................",
            "...oooooooooo...",
            "..obbbbbbbbbbo..",
            "..obBBBBBBBBbo..",
            "..obBwwwwwwBbo..",
            "..obBBBBBBBBbo..",
            "..obBwwwwBBBbo..",
            "..obBBBBBBBBbo..",
            "..obBwwwwwBBbo..",
            "..obBBBBBBBBbo..",
            "..obbbbbbbbbbo..",
            "..owwwwwwwwwwo..",
            "...oooooooooo...",
            "................",
            "................",
            "................",
        ],
        "scripts" => &[
            "................",
            "..oooooooooo....",
            ".owwwwwwwwwwo...",
            "..owBBwwBwwwo...",
            "..owwwwwwwwwo...",
            "..owBBBwBBwwo...",
            "..owwwwwwwwwo...",
            "..owBwBBBwwwo...",
            "..owwwwwwwwwo...",
            "..owBBwwBBBwo...",
            "..owwwwwwwwwo...",
            ".owwwwwwwwwwo...",
            "..oooooooooo....",
            ".........orro...",
            ".........oRRo...",
            "..........oo....",
        ],
        _ => return None,
    };
    let pal = [
        ('o', c(24, 20, 22)),
        ('b', c(130, 86, 44)),
        ('B', c(176, 126, 74)),
        ('g', c(150, 150, 156)),
        ('G', c(96, 96, 104)),
        ('r', c(255, 150, 40)),
        ('R', c(220, 70, 30)),
        ('w', c(238, 228, 200)),
    ];
    let mut p = Pixels::new(16, 16);
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if let Some((_, col)) = pal.iter().find(|(k, _)| *k == ch) {
                p.set(x, y, *col);
            }
        }
    }
    Some(p)
}

fn mob_face(def: &EntityDef) -> Pixels {
    let skin = art::entity_placeholder(&def.egg_base, &def.egg_spots);
    let mut p = Pixels::new(16, 16);
    for y in 0..16 {
        for x in 0..16 {
            p.set(x, y, skin.get(8 + x / 2, 32 + y / 2));
        }
    }
    p
}

/// The names Minecraft gives the picture of this tile, best first (empty when the game has
/// nothing like it). Used to show the game's own pictures from this PC.
pub fn game_names(make: &Make, tier: &str) -> Vec<String> {
    let tool_tier: &[&str] = match tier {
        "wood" => &["wood", "wooden"],
        "stone" => &["stone"],
        "gold" => &["gold", "golden"],
        "diamond" => &["diamond"],
        "netherite" => &["netherite"],
        "iron" | "" => &["iron"],
        _ => &[],
    };
    let armor_tier = |t: &str| -> Vec<&'static str> {
        match t {
            "leather" => vec!["leather"],
            "chain" => vec!["chainmail"],
            "iron" => vec!["iron"],
            "gold" => vec!["gold", "golden"],
            "diamond" => vec!["diamond"],
            "netherite" => vec!["netherite"],
            _ => vec![],
        }
    };
    let tiered = |names: &[&str]| -> Vec<String> { tool_tier.iter().flat_map(|t| names.iter().map(move |n| format!("{t}_{n}"))).collect() };
    let list = |names: &[&str]| -> Vec<String> { names.iter().map(|n| n.to_string()).collect() };
    match make {
        Make::Item(k) => match *k {
            "sword" => tiered(&["sword"]),
            "spear" => tiered(&["spear"]),
            "battle_axe" | "axe" => tiered(&["axe"]),
            "pickaxe" => tiered(&["pickaxe"]),
            "shovel" => tiered(&["shovel"]),
            "hoe" => tiered(&["hoe"]),
            "mace" => list(&["mace"]),
            "trident" => list(&["trident"]),
            "shears" => list(&["shears"]),
            "bow" => list(&["bow_standby", "bow"]),
            "crossbow" => list(&["crossbow_standby", "crossbow"]),
            "throwable" => list(&["snowball"]),
            "food" => list(&["apple"]),
            "meal" => list(&["mushroom_stew"]),
            "drink" => list(&["potion_bottle_drinkable", "potion"]),
            "fuel" => list(&["coal"]),
            "helmet" | "chestplate" | "leggings" | "boots" => {
                armor_tier(if tier.is_empty() { "iron" } else { tier }).iter().map(|t| format!("{t}_{k}")).collect()
            }
            _ => vec![],
        },
        Make::ArmorPiece(k, t) => armor_tier(t).iter().map(|m| format!("{m}_{k}")).collect(),
        Make::ArmorSet(t) => armor_tier(t).iter().map(|m| format!("{m}_chestplate")).collect(),
        Make::Throw(icon, ..) => match *icon {
            "egg" => list(&["egg"]),
            "pearl" => list(&["ender_pearl"]),
            "xp_bottle" => list(&["experience_bottle"]),
            "wind_charge" => list(&["wind_charge"]),
            _ => vec![],
        },
        Make::GoldenFood => list(&["apple_golden", "golden_apple"]),
        Make::Drawn(k, _) => match *k {
            "bread" => list(&["bread"]),
            "carrot" => list(&["carrot"]),
            "steak" => list(&["beef_cooked", "cooked_beef"]),
            "ingot" => list(&["iron_ingot"]),
            "nugget" => list(&["iron_nugget"]),
            "gem" => list(&["diamond"]),
            "dust" => list(&["redstone_dust"]),
            "stick" => list(&["stick"]),
            _ => vec![],
        },
        _ => vec![],
    }
}

/// Where the first of these game pictures sits in the game's resource pack, if this PC has it.
fn game_rel(names: &[String]) -> Option<String> {
    let s = crate::gameart::store();
    let game = s.game.as_ref()?;
    game.rel_of(&game_path(game, names)?)
}

/// Points a new item at the game's own pictures (icon, and armor as worn) where its tile shows
/// one, so the editor and the game show the same picture the tile did. Nothing is copied:
/// Minecraft finds these in its own resource pack.
pub fn use_game_pictures(it: &mut ItemDef, make: &Make) {
    if it.tier == "custom" || !it.color.is_empty() {
        return;
    }
    if let Some(rel) = game_rel(&game_names(make, &it.tier)) {
        if crate::gameart::resolve(&rel).and_then(|p| first_square(&p)).is_some_and(|px| px.w == 16) {
            it.game_texture = rel;
        }
    }
    if !it.armor_slot.is_empty() {
        let layer = match it.tier.as_str() {
            "chain" => "chain",
            "iron" => "iron",
            "gold" => "gold",
            "diamond" => "diamond",
            "netherite" => "netherite",
            _ => "",
        };
        if !layer.is_empty() {
            let rel = format!("textures/models/armor/{layer}_{}", if it.armor_slot == "legs" { 2 } else { 1 });
            let ok = crate::gameart::resolve(&rel).and_then(|p| Pixels::from_png(&std::fs::read(p).ok()?)).is_some_and(|px| px.w == 64 && px.h == 32);
            if ok {
                it.game_worn = rel;
            }
        }
    }
}

/// The game's pictures for a block template's faces, in the order of its texture keys.
fn block_game_textures(look: &str, top_bottom: bool) -> Vec<String> {
    let (side, top, bottom): (&[&str], &[&str], &[&str]) = match look {
        "block" => (&["grass_side_carried", "grass_side"], &["grass_carried"], &["dirt"]),
        "log" => (&["log_oak"], &["log_oak_top"], &["log_oak_top"]),
        "glass" => (&["glass"], &["glass"], &["glass"]),
        "leaves" => (&["leaves_oak_carried", "leaves_oak_opaque"], &["leaves_oak_carried", "leaves_oak_opaque"], &["leaves_oak_carried", "leaves_oak_opaque"]),
        "ice" => (&["ice"], &["ice"], &["ice"]),
        "ore" => (&["diamond_ore"], &["diamond_ore"], &["diamond_ore"]),
        "glowing" => (&["glowstone"], &["glowstone"], &["glowstone"]),
        _ => return vec![],
    };
    let rel = |l: &[&str]| game_rel(&l.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap_or_default();
    let v = if top_bottom { vec![rel(side), rel(top), rel(bottom)] } else { vec![rel(side)] };
    if v.iter().all(|s| s.is_empty()) {
        vec![]
    } else {
        v
    }
}

/// A picture from the game on this PC, made 16 × 16 or kept at its own size when it's square.
fn game_pixels(names: &[String]) -> Option<Pixels> {
    if names.is_empty() {
        return None;
    }
    let path = {
        let s = crate::gameart::store();
        let game = s.game.as_ref()?;
        game_path(game, names)?
    };
    first_square(&path)
}

fn game_path(game: &crate::gameart::GameArt, names: &[String]) -> Option<PathBuf> {
    names.iter().find_map(|n| game.path_for(n))
}

fn first_square(path: &std::path::Path) -> Option<Pixels> {
    let px = Pixels::from_png(&std::fs::read(path).ok()?)?;
    // Some game pictures are strips of animation frames: keep the first square.
    let side = px.w.min(px.h);
    let mut out = Pixels::new(side, side);
    for y in 0..side {
        for x in 0..side {
            out.set(x, y, px.get(x, y));
        }
    }
    Some(out)
}

fn to16(px: &Pixels) -> Pixels {
    let mut o = Pixels::new(16, 16);
    for y in 0..16 {
        for x in 0..16 {
            o.set(x, y, px.get(x * px.w / 16, y * px.h / 16));
        }
    }
    o
}

/// The game's own top and side pictures of a block tile.
fn game_block(look: &str) -> Option<Pixels> {
    let (top, side): (&[&str], &[&str]) = match look {
        "block" => (&["grass_carried", "grass_top"], &["grass_side_carried", "grass_side"]),
        "log" => (&["log_oak_top"], &["log_oak"]),
        "glass" => (&["glass"], &["glass"]),
        "leaves" => (&["leaves_oak_carried", "leaves_oak_opaque"], &["leaves_oak_carried", "leaves_oak_opaque"]),
        "ice" => (&["ice"], &["ice"]),
        "ore" => (&["diamond_ore"], &["diamond_ore"]),
        "glowing" => (&["glowstone"], &["glowstone"]),
        _ => return None,
    };
    let names = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    Some(atlas(&to16(&game_pixels(&names(top))?), &to16(&game_pixels(&names(side))?)))
}

pub fn picture(make: &Make, tier: &str) -> Pic {
    if let Make::Block(look) = make {
        if let Some(a) = game_block(look) {
            return Pic::Block(a);
        }
    }
    if let Some(px) = game_pixels(&game_names(make, tier)) {
        return Pic::Flat(px);
    }
    match make {
        Make::Item(_) | Make::Throw(..) | Make::GoldenFood | Make::Drawn(..) | Make::ArmorPiece(..) => {
            let mut it = item(make, tier).unwrap_or_default();
            it.id = it.template.clone();
            Pic::Flat(templates::icon(&it))
        }
        Make::ArmorSet(t) => {
            let mut it = templates::build("chestplate", t);
            it.id = "set".into();
            Pic::Flat(templates::icon(&it))
        }
        Make::Block("block") => Pic::Block(grass_atlas()),
        Make::Block(look) => {
            let top = block_face(look, look, if *look == "log" { "Top" } else { "All sides" });
            let side = block_face(look, look, if *look == "log" { "Sides" } else { "All sides" });
            Pic::Block(atlas(&top, &side))
        }
        Make::Entity(kind) => {
            if *kind == "custom" {
                Pic::Flat(mob_face(&EntityDef { egg_base: "#6b5bd6".into(), egg_spots: "#2a1f6e".into(), ..Default::default() }))
            } else {
                Pic::Flat(mob_face(&entity(kind)))
            }
        }
        Make::Recipe(RecipeKind::Shaped) => Pic::Flat(map_pic("recipe").unwrap()),
        Make::Recipe(RecipeKind::Shapeless) => Pic::Flat(map_pic("shapeless").unwrap()),
        Make::Recipe(RecipeKind::Furnace) => Pic::Flat(map_pic("furnace").unwrap()),
        Make::Tick => Pic::Flat(map_pic("function").unwrap()),
        Make::Scripts => Pic::Flat(map_pic("scripts").unwrap()),
        Make::Model(key) => Pic::Flat(crate::model_templates::preview_icon(key)),
        Make::MaterialSet => {
            let mut it = templates::build("sword", "diamond");
            it.tier = "custom".into();
            it.color = "#d63031".into();
            Pic::Flat(templates::icon(&it))
        }
        Make::UserModel(path) => {
            let pic = crate::model_templates::user_preview(path).unwrap_or_else(|| crate::model_templates::preview_icon("robot"));
            Pic::Flat(pic)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_use_the_games_own_pictures_when_found() {
        let t = tempfile::tempdir().unwrap();
        let items = t.path().join("resource_pack/textures/items");
        std::fs::create_dir_all(&items).unwrap();
        std::fs::write(t.path().join("resource_pack/textures/item_texture.json"), "{\"texture_data\":{}}").unwrap();
        for n in ["iron_sword", "gold_sword", "mace", "trident", "iron_spear", "chainmail_helmet", "apple_golden"] {
            std::fs::write(items.join(format!("{n}.png")), crate::art::item_placeholder_png(n)).unwrap();
        }
        let game = crate::gameart::GameArt::open(t.path()).expect("made-up game found");
        let find = |m: Make, tier: &str| game_path(&game, &game_names(&m, tier)).map(|p| p.file_stem().unwrap().to_string_lossy().to_string());
        assert_eq!(find(Make::Item("sword"), "iron").as_deref(), Some("iron_sword"));
        assert_eq!(find(Make::Item("sword"), "gold").as_deref(), Some("gold_sword"));
        assert_eq!(find(Make::Item("mace"), "").as_deref(), Some("mace"));
        assert_eq!(find(Make::Item("trident"), "").as_deref(), Some("trident"));
        assert_eq!(find(Make::Item("spear"), "iron").as_deref(), Some("iron_spear"));
        assert_eq!(find(Make::ArmorPiece("helmet", "chain"), "").as_deref(), Some("chainmail_helmet"));
        assert_eq!(find(Make::GoldenFood, "").as_deref(), Some("apple_golden"));
        // Nothing in the game looks like a dagger, so the app's own drawing stays.
        assert_eq!(find(Make::Item("dagger"), "iron"), None);
        assert!(first_square(&items.join("mace.png")).is_some());
    }

    /// A template that shows the game's picture on its tile opens with that picture, and the
    /// add-on points at it instead of copying it, until the picture is painted on.
    #[test]
    fn templates_use_the_games_picture_everywhere_until_painted() {
        let t = tempfile::tempdir().unwrap();
        let rp = t.path().join("resource_pack");
        for d in ["textures/items", "textures/blocks", "textures/models/armor"] {
            std::fs::create_dir_all(rp.join(d)).unwrap();
        }
        std::fs::write(rp.join("textures/item_texture.json"), "{\"texture_data\":{}}").unwrap();
        let sword = crate::art::item_placeholder_png("iron_sword");
        std::fs::write(rp.join("textures/items/iron_sword.png"), &sword).unwrap();
        std::fs::write(rp.join("textures/items/iron_helmet.png"), crate::art::item_placeholder_png("iron_helmet")).unwrap();
        std::fs::write(rp.join("textures/models/armor/iron_1.png"), Pixels::new(64, 32).png()).unwrap();
        std::fs::write(rp.join("textures/blocks/glass.png"), Pixels::new(16, 16).png()).unwrap();
        let before = crate::gameart::store().game.take();
        crate::gameart::store().game = crate::gameart::GameArt::open(t.path());

        let mut it = item(&Make::Item("sword"), "iron").unwrap();
        it.id = "steel_sword".into();
        let mut helmet = item(&Make::Item("helmet"), "iron").unwrap();
        helmet.id = "steel_helmet".into();
        let custom = item(&Make::Item("sword"), "custom").unwrap();
        let mut glass = block("glass");
        glass.id = "clear_glass".into();
        crate::gameart::store().game = before;

        assert_eq!(it.game_texture, "textures/items/iron_sword");
        assert_eq!(helmet.game_worn, "textures/models/armor/iron_1");
        assert!(custom.game_texture.is_empty(), "a custom material keeps its drawing");
        assert_eq!(glass.game_textures, vec!["textures/blocks/glass".to_string()]);

        // In the add-on: the texture list points at the game's picture and no copy is made.
        let (_d, mut w) = crate::project::tests::ws();
        let slug = w.create_addon(&crate::project::tests::new("Pics")).unwrap();
        w.save_part(&slug, None, crate::project::PartDef::Item(it.clone())).unwrap();
        w.save_part(&slug, None, crate::project::PartDef::Item(helmet.clone())).unwrap();
        w.save_part(&slug, None, crate::project::PartDef::Block(glass.clone())).unwrap();
        let a = w.get(&slug).unwrap().clone();
        let ns = &a.meta.namespace;
        let list = crate::project::read_json(&a.rp_dir().join("textures/item_texture.json")).unwrap();
        assert_eq!(list["texture_data"][format!("{ns}_{}", it.id)]["textures"], "textures/items/iron_sword");
        assert!(!a.rp_dir().join(format!("textures/items/{ns}_{}.png", it.id)).exists(), "no copy of the game's picture");
        let terrain = crate::project::read_json(&a.rp_dir().join("textures/terrain_texture.json")).unwrap();
        assert_eq!(terrain["texture_data"][format!("{ns}_{}", glass.id)]["textures"], "textures/blocks/glass");
        let att = crate::project::read_json(&a.rp_dir().join(format!("attachables/{}.json", helmet.id))).unwrap();
        assert_eq!(att["minecraft:attachable"]["description"]["textures"]["default"], "textures/models/armor/iron_1");
        assert!(crate::check::check(&a).iter().all(|i| !i.text.contains("texture")), "{:?}", crate::check::check(&a));

        // Painted on: it gets a picture of its own.
        let mut def = crate::project::PartDef::Item(it.clone());
        crate::project::clear_game_ref(&mut def, "Texture");
        w.save_part(&slug, Some(&it.id), def).unwrap();
        let a = w.get(&slug).unwrap();
        let list = crate::project::read_json(&a.rp_dir().join("textures/item_texture.json")).unwrap();
        assert_eq!(list["texture_data"][format!("{ns}_{}", it.id)]["textures"], format!("textures/items/{ns}_{}", it.id));
        assert!(a.rp_dir().join(format!("textures/items/{ns}_{}.png", it.id)).exists());
    }

    #[test]
    fn every_entry_makes_something_valid() {
        let cats = catalog();
        assert!(cats.len() >= 14);
        for cat in &cats {
            assert!(!cat.entries.is_empty(), "{} has entries", cat.name);
            for en in &cat.entries {
                let _ = picture(&en.make, "diamond");
                match &en.make {
                    Make::Item(_) | Make::Throw(..) | Make::GoldenFood | Make::Drawn(..) => {
                        let mut it = item(&en.make, "diamond").unwrap();
                        it.id = "x".into();
                        if it.display_name.is_empty() {
                            it.display_name = "X".into();
                        }
                        crate::content::item_json("a", &it).unwrap();
                    }
                    Make::ArmorSet(t) => assert_eq!(armor_set(t).len(), 4),
                    Make::Block(look) => {
                        let mut b = block(look);
                        b.id = "b".into();
                        crate::content::block_json("a", &b).unwrap();
                    }
                    Make::Entity(k) => {
                        let x = entity(k);
                        assert!(!x.display_name.is_empty());
                    }
                    _ => {}
                }
            }
        }
    }
}
