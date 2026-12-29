//! Ready-made item templates: swords, the mace, spears, tools, armor, bows,
//! food and more. Each one fills in an item with the right settings and a
//! starting texture drawn in code.

use crate::art::{Pixels, Rgba};
use crate::content::ItemDef;

pub struct Tier {
    pub key: &'static str,
    pub name: &'static str,
    /// Base, light and dark colours of the material.
    pub colors: [Rgba; 3],
    /// Tool uses, or the armor durability multiplier.
    pub uses: u32,
    pub speed: f32,
    /// Extra damage over a wooden tool.
    pub bonus: u32,
    /// Armor points for head, chest, legs and feet.
    pub armor: [u32; 4],
    pub repair: &'static str,
    pub enchant: u32,
}

const fn c(r: u8, g: u8, b: u8) -> Rgba {
    [r, g, b, 255]
}

pub const TOOL_TIERS: [Tier; 7] = [
    Tier {
        key: "wood",
        name: "Wooden",
        colors: [c(150, 108, 58), c(188, 146, 90), c(96, 66, 32)],
        uses: 59,
        speed: 2.0,
        bonus: 0,
        armor: [0; 4],
        repair: "minecraft:oak_planks",
        enchant: 15,
    },
    Tier {
        key: "stone",
        name: "Stone",
        colors: [c(128, 128, 128), c(170, 170, 170), c(78, 78, 78)],
        uses: 131,
        speed: 4.0,
        bonus: 1,
        armor: [0; 4],
        repair: "minecraft:cobblestone",
        enchant: 5,
    },
    Tier {
        key: "iron",
        name: "Iron",
        colors: [c(200, 200, 200), c(240, 240, 240), c(130, 130, 130)],
        uses: 250,
        speed: 6.0,
        bonus: 2,
        armor: [0; 4],
        repair: "minecraft:iron_ingot",
        enchant: 14,
    },
    Tier {
        key: "gold",
        name: "Golden",
        colors: [c(240, 200, 50), c(255, 242, 140), c(170, 120, 20)],
        uses: 32,
        speed: 12.0,
        bonus: 0,
        armor: [0; 4],
        repair: "minecraft:gold_ingot",
        enchant: 22,
    },
    Tier {
        key: "diamond",
        name: "Diamond",
        colors: [c(70, 220, 210), c(170, 255, 245), c(20, 130, 130)],
        uses: 1561,
        speed: 8.0,
        bonus: 3,
        armor: [0; 4],
        repair: "minecraft:diamond",
        enchant: 10,
    },
    Tier {
        key: "netherite",
        name: "Netherite",
        colors: [c(80, 70, 76), c(124, 112, 118), c(42, 36, 40)],
        uses: 2031,
        speed: 9.0,
        bonus: 4,
        armor: [0; 4],
        repair: "minecraft:netherite_ingot",
        enchant: 15,
    },
    Tier {
        key: "custom",
        name: "Ruby",
        colors: [c(214, 48, 49), c(255, 118, 117), c(120, 20, 24)],
        uses: 1000,
        speed: 8.0,
        bonus: 3,
        armor: [0; 4],
        repair: "",
        enchant: 12,
    },
];

pub const ARMOR_TIERS: [Tier; 7] = [
    Tier {
        key: "leather",
        name: "Leather",
        colors: [c(160, 101, 64), c(198, 140, 98), c(100, 60, 34)],
        uses: 5,
        speed: 0.0,
        bonus: 0,
        armor: [1, 3, 2, 1],
        repair: "minecraft:leather",
        enchant: 15,
    },
    Tier {
        key: "chain",
        name: "Chainmail",
        colors: [c(150, 150, 160), c(200, 200, 210), c(80, 80, 90)],
        uses: 15,
        speed: 0.0,
        bonus: 0,
        armor: [2, 5, 4, 1],
        repair: "minecraft:iron_ingot",
        enchant: 12,
    },
    Tier {
        key: "iron",
        name: "Iron",
        colors: [c(200, 200, 200), c(240, 240, 240), c(130, 130, 130)],
        uses: 15,
        speed: 0.0,
        bonus: 0,
        armor: [2, 6, 5, 2],
        repair: "minecraft:iron_ingot",
        enchant: 9,
    },
    Tier {
        key: "gold",
        name: "Golden",
        colors: [c(240, 200, 50), c(255, 242, 140), c(170, 120, 20)],
        uses: 7,
        speed: 0.0,
        bonus: 0,
        armor: [2, 5, 3, 1],
        repair: "minecraft:gold_ingot",
        enchant: 25,
    },
    Tier {
        key: "diamond",
        name: "Diamond",
        colors: [c(70, 220, 210), c(170, 255, 245), c(20, 130, 130)],
        uses: 33,
        speed: 0.0,
        bonus: 0,
        armor: [3, 8, 6, 3],
        repair: "minecraft:diamond",
        enchant: 10,
    },
    Tier {
        key: "netherite",
        name: "Netherite",
        colors: [c(80, 70, 76), c(124, 112, 118), c(42, 36, 40)],
        uses: 37,
        speed: 0.0,
        bonus: 0,
        armor: [3, 8, 6, 3],
        repair: "minecraft:netherite_ingot",
        enchant: 15,
    },
    Tier {
        key: "custom",
        name: "Ruby",
        colors: [c(214, 48, 49), c(255, 118, 117), c(120, 20, 24)],
        uses: 30,
        speed: 0.0,
        bonus: 0,
        armor: [3, 7, 6, 3],
        repair: "",
        enchant: 12,
    },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tiers {
    None,
    Tools,
    Armor,
}

pub struct Template {
    pub key: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub about: &'static str,
    pub tiers: Tiers,
}

const fn t(key: &'static str, name: &'static str, group: &'static str, tiers: Tiers, about: &'static str) -> Template {
    Template { key, name, group, about, tiers }
}

pub const TEMPLATES: [Template; 25] = [
    t("sword", "Sword", "Weapons", Tiers::Tools, "Melee weapon that cuts webs fast and takes sword enchantments."),
    t("mace", "Mace", "Weapons", Tiers::None, "Heavy weapon. Hitting while falling does extra damage (smash attack, uses a script)."),
    t("spear", "Spear", "Weapons", Tiers::Tools, "Long weapon. Use it to lunge forward (uses a script)."),
    t("trident", "Trident", "Weapons", Tiers::None, "Strong melee weapon. Throwing it like the vanilla trident isn't included."),
    t("dagger", "Dagger", "Weapons", Tiers::Tools, "Light, fast weapon with low damage."),
    t("battle_axe", "Battle axe", "Weapons", Tiers::Tools, "Big axe that hits hard and also chops wood."),
    t("pickaxe", "Pickaxe", "Tools", Tiers::Tools, "Mines stone, ores and metal. The tier decides which ores drop."),
    t("axe", "Axe", "Tools", Tiers::Tools, "Chops wood fast and hits hard."),
    t("shovel", "Shovel", "Tools", Tiers::Tools, "Digs dirt, sand, gravel and snow fast."),
    t("hoe", "Hoe", "Tools", Tiers::Tools, "Breaks crops and leaves fast and takes hoe enchantments."),
    t("paxel", "Paxel", "Tools", Tiers::Tools, "Pickaxe, axe and shovel in one tool."),
    t("shears", "Shears", "Tools", Tiers::None, "Cuts webs, leaves and wool fast."),
    t("bow", "Bow", "Ranged", Tiers::None, "Shoots arrows. Hold to draw for more power."),
    t("crossbow", "Crossbow", "Ranged", Tiers::None, "Loads an arrow while you hold it, then shoots."),
    t("throwable", "Throwing item", "Ranged", Tiers::None, "Thrown like a snowball when used."),
    t("helmet", "Helmet", "Armor", Tiers::Armor, "Worn on the head. Comes with a worn texture."),
    t("chestplate", "Chestplate", "Armor", Tiers::Armor, "Worn on the body. Comes with a worn texture."),
    t("leggings", "Leggings", "Armor", Tiers::Armor, "Worn on the legs. Comes with a worn texture."),
    t("boots", "Boots", "Armor", Tiers::Armor, "Worn on the feet. Comes with a worn texture."),
    t("food", "Food", "Food and drink", Tiers::None, "Eaten to fill hunger, like an apple."),
    t("meal", "Bowl meal", "Food and drink", Tiers::None, "A filling stew that leaves the bowl behind."),
    t("drink", "Drink", "Food and drink", Tiers::None, "Drunk from a bottle, which is left behind."),
    t("material", "Material", "Other", Tiers::None, "A gem or ingot to craft with. Stacks to 64."),
    t("fuel", "Fuel", "Other", Tiers::None, "Burns in a furnace like coal."),
    t("blank", "Blank item", "Other", Tiers::None, "An empty item to set up yourself."),
];

pub fn find(key: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.key == key)
}

pub fn tiers_of(t: &Template) -> &'static [Tier] {
    match t.tiers {
        Tiers::None => &[],
        Tiers::Tools => &TOOL_TIERS,
        Tiers::Armor => &ARMOR_TIERS,
    }
}

fn tier_for(item: &ItemDef) -> Option<&'static Tier> {
    let list: &[Tier] = if item.armor_slot.is_empty() { &TOOL_TIERS } else { &ARMOR_TIERS };
    list.iter().find(|t| t.key == item.tier)
}

/// A new item filled in from a template and tier (tier is ignored where it doesn't apply).
pub fn build(key: &str, tier: &str) -> ItemDef {
    let Some(tp) = find(key) else { return ItemDef::default() };
    let tiers = tiers_of(tp);
    let tr = tiers.iter().find(|x| x.key == tier).or(tiers.get(2)).or(tiers.first());
    let mut it = ItemDef { template: tp.key.into(), ..Default::default() };
    it.display_name = match tr {
        Some(tr) => format!("{} {}", tr.name, tp.name),
        None => tp.name.to_string(),
    };
    if let Some(tr) = tr {
        it.tier = tr.key.into();
        it.repair_item = tr.repair.into();
        it.enchant_value = tr.enchant;
        it.durability = tr.uses;
        it.dig_speed = tr.speed;
    }
    let bonus = tr.map(|t| t.bonus).unwrap_or(0);
    let tool = |it: &mut ItemDef, tool: &str, damage: u32| {
        it.category = "equipment".into();
        it.hand_equipped = true;
        it.tool = tool.into();
        it.enchant_slot = if tool == "paxel" { "pickaxe".into() } else { tool.into() };
        it.damage = damage;
    };
    let weapon = |it: &mut ItemDef, damage: u32| {
        it.category = "equipment".into();
        it.hand_equipped = true;
        it.weapon = true;
        it.enchant_slot = "sword".into();
        it.damage = damage;
    };
    match tp.key {
        "sword" => {
            weapon(&mut it, 4 + bonus);
            it.tool = "sword".into();
        }
        "mace" => {
            weapon(&mut it, 6);
            it.durability = 500;
            it.repair_item = "minecraft:breeze_rod".into();
            it.ability = "smash".into();
        }
        "spear" => {
            weapon(&mut it, 3 + bonus);
            it.ability = "lunge".into();
        }
        "trident" => {
            weapon(&mut it, 8);
            it.durability = 250;
            it.enchant_value = 1;
        }
        "dagger" => {
            weapon(&mut it, 2 + bonus);
            it.durability = it.durability * 3 / 4;
        }
        "battle_axe" => {
            weapon(&mut it, 6 + bonus);
            it.tool = "axe".into();
            it.durability = it.durability * 3 / 2;
        }
        "pickaxe" => tool(&mut it, "pickaxe", 2 + bonus),
        "axe" => tool(&mut it, "axe", 3 + bonus),
        "shovel" => tool(&mut it, "shovel", 1 + bonus),
        "hoe" => tool(&mut it, "hoe", 1),
        "paxel" => {
            tool(&mut it, "paxel", 3 + bonus);
            it.durability *= 2;
        }
        "shears" => {
            tool(&mut it, "shears", 0);
            it.durability = 238;
            it.dig_speed = 5.0;
            it.enchant_value = 1;
        }
        "bow" | "crossbow" => {
            it.category = "equipment".into();
            it.hand_equipped = true;
            it.shooter = tp.key.into();
            it.enchant_slot = tp.key.into();
            it.enchant_value = 1;
            it.durability = if tp.key == "bow" { 384 } else { 465 };
        }
        "throwable" => {
            it.max_stack = 16;
            it.throws = "minecraft:snowball".into();
        }
        "helmet" | "chestplate" | "leggings" | "boots" => {
            let (slot, i, base, ench) = match tp.key {
                "helmet" => ("head", 0, 11, "armor_head"),
                "chestplate" => ("chest", 1, 16, "armor_torso"),
                "leggings" => ("legs", 2, 15, "armor_legs"),
                _ => ("feet", 3, 13, "armor_feet"),
            };
            it.category = "equipment".into();
            it.armor_slot = slot.into();
            it.enchant_slot = ench.into();
            if let Some(tr) = tr {
                it.protection = tr.armor[i];
                it.durability = base * tr.uses;
            }
        }
        "food" => {
            it.food = true;
            it.nutrition = 4;
            it.saturation = 0.3;
        }
        "meal" => {
            it.food = true;
            it.max_stack = 1;
            it.nutrition = 6;
            it.saturation = 0.6;
            it.leaves_item = "minecraft:bowl".into();
        }
        "drink" => {
            it.food = true;
            it.drink = true;
            it.max_stack = 1;
            it.nutrition = 1;
            it.saturation = 0.1;
            it.can_always_eat = true;
            it.leaves_item = "minecraft:glass_bottle".into();
        }
        "fuel" => it.fuel = 80.0,
        _ => {}
    }
    if key == "blank" {
        it.display_name = String::new();
    }
    it
}

// ------------------------------------------------------------------ textures

/// Pixel maps: `.` empty, `o` outline, `m` material, `l` light, `d` dark,
/// `h` handle, `H` dark handle, `w` white, `s` string, `g` grey metal, `G` dark grey,
/// `r` red, `R` dark red, `b` brown, `B` light brown.
fn icon_map(key: &str) -> &'static [&'static str] {
    match key {
        "sword" => &[
            "............ooo.",
            "...........olmo.",
            "..........olmdo.",
            ".........olmdo..",
            "........olmdo...",
            ".......olmdo....",
            "......olmdo.....",
            "..oo.olmdo......",
            "..odolmdo.......",
            "...odmdo........",
            "....oddo........",
            "...ohoodo.......",
            "..ohHo.oo.......",
            ".ohHo...........",
            ".oHo............",
            "..o.............",
        ],
        "dagger" => &[
            "................",
            "................",
            "................",
            "..........ooo...",
            ".........olmo...",
            "........olmdo...",
            ".......olmdo....",
            "......olmdo.....",
            "...oo.lmdo......",
            "...odomdo.......",
            "....oddo........",
            "...ohoodo.......",
            "..ohHo.oo.......",
            "..oHo...........",
            "...o............",
            "................",
        ],
        "pickaxe" => &[
            "................",
            ".....oooooo.....",
            "...oollllmmoo...",
            "..olmmoooodmmo..",
            ".olmdo.ohoodmdo.",
            ".omdo.ohHo.odmo.",
            ".odo.ohHo...odo.",
            ".oo.ohHo.....oo.",
            "...ohHo.........",
            "..ohHo..........",
            ".ohHo...........",
            ".oHo............",
            "..o.............",
            "................",
            "................",
            "................",
        ],
        "axe" | "battle_axe" => &[
            "................",
            "........ooo.....",
            ".......ollmo....",
            "......olmmmdo...",
            "......olmmmmdo..",
            ".......ommmmdo..",
            "......ohoommdo..",
            ".....ohHo.oddo..",
            "....ohHo...oo...",
            "...ohHo.........",
            "..ohHo..........",
            ".ohHo...........",
            ".oHo............",
            "..o.............",
            "................",
            "................",
        ],
        "shovel" => &[
            "................",
            "..........ooo...",
            ".........olmmo..",
            "........olmmmdo.",
            "........ommmmdo.",
            ".......ohommddo.",
            "......ohHoodoo..",
            ".....ohHo.oo....",
            "....ohHo........",
            "...ohHo.........",
            "..ohHo..........",
            ".ohHo...........",
            ".oHo............",
            "..o.............",
            "................",
            "................",
        ],
        "hoe" => &[
            "................",
            ".......ooooo....",
            "......ollmmmo...",
            "......odddohmo..",
            ".......ooohHo...",
            "........ohHo....",
            ".......ohHo.....",
            "......ohHo......",
            ".....ohHo.......",
            "....ohHo........",
            "...ohHo.........",
            "..ohHo..........",
            "..oHo...........",
            "...o............",
            "................",
            "................",
        ],
        "paxel" => &[
            "................",
            ".....oooooooo...",
            "...oollllmmmmo..",
            "..olmmooooddmmo.",
            ".olmdo.ohooommo.",
            ".omdo.ohHo.odmo.",
            ".odo.ohHo..oddo.",
            ".oo.ohHo....oo..",
            "...ohHo.........",
            "..ohHo..........",
            ".ohHo...........",
            ".oHo............",
            "..o.............",
            "................",
            "................",
            "................",
        ],
        "mace" => &[
            "................",
            ".........oooo...",
            "........ogllgo..",
            ".......oglggGGo.",
            ".......oggggGGo.",
            ".......oggGGGGo.",
            "........oGGGGo..",
            ".......ohoooo...",
            "......ohHo......",
            ".....ohHo.......",
            "....ohHo........",
            "...ohHo.........",
            "..ohHo..........",
            ".ohHo...........",
            ".oo.............",
            "................",
        ],
        "spear" => &[
            "............ooo.",
            "...........ollo.",
            "..........olmdo.",
            ".........olmdo..",
            "........oodoo...",
            ".......ohHo.....",
            "......ohHo......",
            ".....ohHo.......",
            "....ohHo........",
            "...ohHo.........",
            "..ohHo..........",
            ".ohHo...........",
            ".oHo............",
            "..o.............",
            "................",
            "................",
        ],
        "trident" => &[
            "..o...o...o.....",
            ".olo.olo.olo....",
            ".olo.olo.olo....",
            ".olo.olo.olo....",
            ".ollooloollo....",
            "..olllllllo.....",
            "...ooolllo......",
            ".....olo........",
            ".....oho........",
            ".....oHo........",
            ".....oho........",
            ".....oHo........",
            ".....oho........",
            ".....oHo........",
            ".....oho........",
            "......o.........",
        ],
        "shears" => &[
            "................",
            "................",
            "...........oo...",
            "..........olgo..",
            ".........olgo...",
            "...oo...olgo....",
            "..olgo.olgo.....",
            "...olgolgo......",
            "....olggo.......",
            "....oogo........",
            "...orroo........",
            "..orRo.oo.......",
            "..oRo.orro......",
            "...o..orRo......",
            "......oRo.......",
            ".......o........",
        ],
        "bow" => &[
            "................",
            "....oooooo......",
            "....osbbbbo.....",
            "....os...obo....",
            "....os....obo...",
            "....os.....obo..",
            "....os.....obo..",
            "....os.....oHo..",
            "....os.....oHo..",
            "....os.....obo..",
            "....os.....obo..",
            "....os....obo...",
            "....os...obo....",
            "....osbbbbo.....",
            "....oooooo......",
            "................",
        ],
        "crossbow" => &[
            "................",
            "..oooo.....oo...",
            ".obbbbo...obo...",
            "..oo.obo.obo....",
            ".....oboobo.....",
            "......obbo......",
            "......ohho......",
            ".....obooboo....",
            "....obo..obbo...",
            "...ohho...oobo..",
            "..ohHo......obo.",
            ".ohHo.......obo.",
            ".oHo.......obbo.",
            "..o........oooo.",
            "................",
            "................",
        ],
        "throwable" => &[
            "................",
            "................",
            "................",
            "................",
            "......oooo......",
            ".....ollmmo.....",
            "....ollmmmdo....",
            "....olmmmmdo....",
            "....ommmmmdo....",
            "....ommmmddo....",
            ".....oddddo.....",
            "......oooo......",
            "................",
            "................",
            "................",
            "................",
        ],
        "helmet" => &[
            "................",
            "................",
            "................",
            "....oooooooo....",
            "...ollllmmmmo...",
            "..olmmmmmmmmdo..",
            "..olmmmmmmmmdo..",
            "..ommooooooddo..",
            "..omdo....odmo..",
            "..omdo....odmo..",
            "..oodo....odoo..",
            "...oo......oo...",
            "................",
            "................",
            "................",
            "................",
        ],
        "chestplate" => &[
            "................",
            "................",
            "..ooo......ooo..",
            ".olmmoooooommdo.",
            ".olmmmlllmmmmdo.",
            ".ommmmmmmmmmmdo.",
            "..oommmmmmmdoo..",
            "...olmmmmmmdo...",
            "...olmmmmmmdo...",
            "...olmmmmmmdo...",
            "...ommmmmmmdo...",
            "...ommmmmmddo...",
            "...odddddddoo...",
            "...oooooooooo...",
            "................",
            "................",
        ],
        "leggings" => &[
            "................",
            "................",
            "....oooooooo....",
            "....olllmmmo....",
            "....ommmmmdo....",
            "....ommooddo....",
            "....omdoodmo....",
            "....omdoodmo....",
            "....omdoodmo....",
            "....omdoodmo....",
            "....omdoodmo....",
            "....omdoodmo....",
            "....oddoodmo....",
            "....oooooooo....",
            "................",
            "................",
        ],
        "boots" => &[
            "................",
            "................",
            "................",
            "................",
            "................",
            "...oooo..oooo...",
            "...olmo..olmo...",
            "...omdo..omdo...",
            "...omdo..omdo...",
            "...omdo..omdo...",
            ".oolmdo..olmdoo.",
            "olmmmdo..odmmmlo",
            "oddddoo..ooddddo",
            "oooooo....oooooo",
            "................",
            "................",
        ],
        "food" => &[
            "................",
            "........oo......",
            ".......obo......",
            "....ooooboooo...",
            "...orrrrorrrro..",
            "..orwrrrrrrrrRo.",
            "..orwrrrrrrrrRo.",
            "..orrrrrrrrrrRo.",
            "..orrrrrrrrrrRo.",
            "..orrrrrrrrrRRo.",
            "...orrrrrrrRRo..",
            "...oRrrrrrRRRo..",
            "....oRRooRRRo...",
            ".....ooo.ooo....",
            "................",
            "................",
        ],
        "meal" => &[
            "................",
            "................",
            "................",
            "................",
            "................",
            "...oooooooooo...",
            "..obbBBBBBBbbo..",
            ".obBBhBBBBhBBbo.",
            ".oohhhhhhhhhhoo.",
            "..ohhhhhhhhhho..",
            "..oHhhhhhhhhHo..",
            "...oHhhhhhhHo...",
            "....oHHHHHHo....",
            ".....oooooo.....",
            "................",
            "................",
        ],
        "drink" => &[
            "................",
            "......oooo......",
            "......owwo......",
            "......obbo......",
            "......owwo......",
            ".....owwwwo.....",
            "....owwwwwwo....",
            "...owmmmmmmwo...",
            "...omlmmmmmdo...",
            "...omlmmmmmdo...",
            "...ommmmmmmdo...",
            "...ommmmmmddo...",
            "....odddddddo...",
            ".....ooooooo....",
            "................",
            "................",
        ],
        "fuel" => &[
            "................",
            "................",
            "................",
            ".....oooo.......",
            "....oGGGGooo....",
            "...oGgGGGGGGo...",
            "...oGGGGGgGGGo..",
            "..oGGgGGGGGGGo..",
            "..oGGGGGGGgGGo..",
            "..oGGGGgGGGGo...",
            "...oGGGGGGGGo...",
            "....ooGGGGoo....",
            "......oooo......",
            "................",
            "................",
            "................",
        ],
        "egg" => &[
            "................",
            "................",
            "................",
            "......oooo......",
            ".....owwwwo.....",
            "....owwwwwBo....",
            "....owwwwwBo....",
            "...owwwwwwwBo...",
            "...owwwwwwwBo...",
            "...owwwwwwBBo...",
            "...oBwwwwwBBo...",
            "....oBBwBBBo....",
            ".....oooooo.....",
            "................",
            "................",
            "................",
        ],
        "pearl" => &[
            "................",
            "................",
            "................",
            "......oooo......",
            "....oommmmoo....",
            "....olldmmmo....",
            "...omlddddmmo...",
            "...ommddddmmo...",
            "...ommddddmmo...",
            "...ommmddmmdo...",
            "....ommmmmddo...",
            "....oodmmddoo...",
            "......oooo......",
            "................",
            "................",
            "................",
        ],
        "xp_bottle" => &[
            "................",
            "......oooo......",
            "......obbo......",
            "......owwo......",
            ".....owwwwo.....",
            "....owmmmmwo....",
            "...owlmmmmmmo...",
            "...omlmmmmmdo...",
            "...ommmmmmmdo...",
            "...ommmmmmddo...",
            "....odddddddo...",
            ".....ooooooo....",
            "................",
            "................",
            "................",
            "................",
        ],
        "wind_charge" => &[
            "................",
            "................",
            "....oooooo......",
            "...olllllmo.....",
            "..olmoooolmo....",
            "..omo.ooo.mo....",
            "..omoolmo.mo....",
            "..omolmdo.mo....",
            "..omoodo.omo....",
            "..odo...omdo....",
            "...odoooomo.....",
            "....oddddo......",
            ".....oooo.......",
            "................",
            "................",
            "................",
        ],
        "golden_food" => &[
            "................",
            "........oo......",
            ".......obo......",
            "....ooooboooo...",
            "...ommmmommmmo..",
            "..omlmmmmmmmmdo.",
            "..omlmmmmmmmmdo.",
            "..ommmmmmmmmmdo.",
            "..ommmmmmmmmmdo.",
            "..ommmmmmmmmddo.",
            "...ommmmmmmddo..",
            "...odmmmmmmdddo.",
            "....oddooddddo..",
            ".....ooo.ooo....",
            "................",
            "................",
        ],
        "ingot" => &[
            "................",
            "................",
            "................",
            "................",
            "................",
            "......oooooooo..",
            ".....ollllllmo..",
            "....ollmmmmmdo..",
            "...ollmmmmmddo..",
            "..ollmmmmmmdo...",
            "..ommmmmmmddo...",
            "..oddddddddo....",
            "..ooooooooo.....",
            "................",
            "................",
            "................",
        ],
        "nugget" => &[
            "................",
            "................",
            "................",
            "................",
            "................",
            ".......ooo......",
            "......ollmo.....",
            ".....olmmmdo....",
            "....oolmmddoo...",
            "...olmmoddolmo..",
            "...ommdo.oomdo..",
            "....oddo..odo...",
            ".....oo....o....",
            "................",
            "................",
            "................",
        ],
        "gem" => &[
            "................",
            "................",
            "................",
            ".....oooooo.....",
            "....ollllmmo....",
            "...olllmmmmdo...",
            "..oommmmmmmddo..",
            "..olmmmmmmmmdo..",
            "...olmmmmmmdo...",
            "....olmmmmdo....",
            ".....olmmdo.....",
            "......oldo......",
            ".......oo.......",
            "................",
            "................",
            "................",
        ],
        "stick" => &[
            "................",
            "................",
            "............oo..",
            "...........oBo..",
            "..........oBbo..",
            ".........oBbo...",
            "........oBbo....",
            ".......oBbo.....",
            "......oBbo......",
            ".....oBbo.......",
            "....oBbo........",
            "...oBbo.........",
            "...obo..........",
            "....o...........",
            "................",
            "................",
        ],
        "dust" => &[
            "................",
            "................",
            "................",
            "................",
            "................",
            "........o.......",
            ".......olo......",
            "......olmmo.....",
            ".....olmmmdo....",
            "....olmmmmmdo...",
            "...olmmmmmmmdo..",
            "..oddddddddddo..",
            "..oooooooooooo..",
            "................",
            "................",
            "................",
        ],
        "key" => &[
            "................",
            "................",
            "................",
            "..oooo..........",
            ".ollmmo.........",
            ".olooddo........",
            ".omo.omo........",
            ".odoodmooooooo..",
            "..oddmmmmmmmmdo.",
            "...oooooooodmdo.",
            "..........oddo..",
            "..........omdo..",
            "...........oo...",
            "................",
            "................",
            "................",
        ],
        "coin" => &[
            "................",
            "................",
            "................",
            ".....oooooo.....",
            "....ollllmmo....",
            "...ollmmmmmdo...",
            "...olmlllmmdo...",
            "...olmlmmmmdo...",
            "...olmlmmmmdo...",
            "...olmmlllmdo...",
            "...ommmmmmddo...",
            "....oddddddo....",
            ".....oooooo.....",
            "................",
            "................",
            "................",
        ],
        "ring" => &[
            "................",
            "................",
            ".......oo.......",
            "......owwo......",
            ".....owrrwo.....",
            "......owwo......",
            ".....oommoo.....",
            "....olmoodmo....",
            "...olmo..odmo...",
            "...omo....omo...",
            "...odmo..ommo...",
            "....odmoommo....",
            ".....oddddo.....",
            "......oooo......",
            "................",
            "................",
        ],
        "wand" => &[
            "............o...",
            "..........o.w.o.",
            "...........owo..",
            "..........owwwo.",
            "...........owo..",
            "..........ohoo..",
            ".........ohHo...",
            "........ohHo....",
            ".......ohHo.....",
            "......ohHo......",
            ".....ohHo.......",
            "....ohHo........",
            "...ohHo.........",
            "..ohHo..........",
            "..oHo...........",
            "...o............",
        ],
        "orb" => &[
            "................",
            "................",
            "................",
            ".....oooooo.....",
            "....owlmmmmo....",
            "...owllmmmmdo...",
            "...ollmmmmmdo...",
            "...olmmmmmmdo...",
            "...ommmmmmmdo...",
            "...ommmmmmddo...",
            "....oddddddo....",
            ".....oooooo.....",
            "................",
            "................",
            "................",
            "................",
        ],
        "bread" => &[
            "................",
            "................",
            "................",
            "................",
            "......oooooo....",
            "....ooBBBBBBoo..",
            "...oBBhBBhBBBbo.",
            "..oBhBBhBBhBBbo.",
            ".oBBBhBBhBBBbbo.",
            ".obBBBBBBBBbbo..",
            ".obbbbbbbbbbo...",
            "..oooooooooo....",
            "................",
            "................",
            "................",
            "................",
        ],
        "carrot" => &[
            "................",
            "...........o.o..",
            "..........okoko.",
            "...........okko.",
            "..........oooko.",
            ".........orroo..",
            "........orrRo...",
            ".......orrRo....",
            "......orrRo.....",
            ".....orrRo......",
            "....orrRo.......",
            "...orRRo........",
            "...oRRo.........",
            "...ooo..........",
            "................",
            "................",
        ],
        "steak" => &[
            "................",
            "................",
            "................",
            ".....oooooo.....",
            "....orrrrrRoo...",
            "...orwrrrrrRRo..",
            "..orrwwrrrrrRo..",
            "..orrrrrrrrRRo..",
            "..oRrrrrrrRRoo..",
            "...oRRrrRRRo....",
            "....oooRRRo.ooo.",
            ".......oooowwwo.",
            "..........owwo..",
            "...........oo...",
            "................",
            "................",
        ],
        _ => &[],
    }
}

fn icon_colors(item: &ItemDef) -> [Rgba; 3] {
    if item.tier == "custom" && !item.color.trim().is_empty() {
        return crate::sets::shades(&item.color);
    }
    if let Some(t) = tier_for(item) {
        return t.colors;
    }
    match item.template.as_str() {
        "trident" => [c(70, 170, 160), c(130, 220, 205), c(30, 100, 95)],
        "drink" => [c(150, 90, 220), c(200, 150, 255), c(90, 40, 150)],
        "throwable" => [c(235, 245, 255), c(255, 255, 255), c(170, 190, 210)],
        "pearl" => [c(30, 130, 110), c(110, 230, 200), c(12, 60, 52)],
        "xp_bottle" => [c(120, 230, 90), c(200, 255, 170), c(50, 140, 40)],
        "wind_charge" => [c(170, 190, 235), c(230, 240, 255), c(100, 120, 180)],
        "golden_food" => TOOL_TIERS[3].colors,
        "gem" => TOOL_TIERS[4].colors,
        "dust" => LIBRARY_COLORS[0].1,
        "orb" => LIBRARY_COLORS[3].1,
        "coin" | "ring" | "key" | "nugget" => TOOL_TIERS[3].colors,
        _ => TOOL_TIERS[2].colors,
    }
}

/// The starting texture for an item: a template drawing, or a gem made from its id.
pub fn icon(item: &ItemDef) -> Pixels {
    let map = icon_map(&item.template);
    if map.is_empty() {
        return icon_flat(item);
    }
    light(icon_flat(item))
}

/// Gives a flat drawing depth: the black outline takes a dark shade of the colour next to it,
/// edges facing the light (top left) get brighter and edges away from it get darker, and
/// shiny parts get a small highlight. This makes the drawings look less flat.
pub fn light(src: Pixels) -> Pixels {
    let (w, h) = (src.w, src.h);
    let mut out = src.clone();
    let at = |x: i32, y: i32| -> Option<Rgba> {
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            return None;
        }
        let p = src.get(x as usize, y as usize);
        (p[3] > 0).then_some(p)
    };
    let is_outline = |p: Rgba| p[0] < 40 && p[1] < 40 && p[2] < 40;
    let lum = |p: Rgba| p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11;
    let scale = |p: Rgba, f: f32| -> Rgba {
        [(p[0] as f32 * f).clamp(0.0, 255.0) as u8, (p[1] as f32 * f).clamp(0.0, 255.0) as u8, (p[2] as f32 * f).clamp(0.0, 255.0) as u8, p[3]]
    };
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let Some(p) = at(x, y) else { continue };
            if is_outline(p) {
                // Outline: a very dark version of the colours it borders.
                let mut sum = [0u32; 3];
                let mut n = 0;
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if let Some(q) = at(x + dx, y + dy).filter(|q| !is_outline(*q)) {
                        for k in 0..3 {
                            sum[k] += q[k] as u32;
                        }
                        n += 1;
                    }
                }
                if let (Some(r), Some(g), Some(b)) = (sum[0].checked_div(n), sum[1].checked_div(n), sum[2].checked_div(n)) {
                    let avg = [r as u8, g as u8, b as u8, 255];
                    let d = scale(avg, 0.2);
                    out.set(x as usize, y as usize, [d[0].max(14), d[1].max(12), d[2].max(14), 255]);
                }
                continue;
            }
            let open = |dx: i32, dy: i32| at(x + dx, y + dy).is_none_or(is_outline);
            let mut f = 1.0;
            if open(-1, 0) || open(0, -1) {
                f *= 1.16; // facing the light
            }
            if open(1, 0) || open(0, 1) {
                f *= 0.84; // in shadow
            }
            if open(-1, -1) && !open(1, 1) && lum(p) > 150.0 {
                f *= 1.08;
            }
            let mut q = scale(p, f);
            // A white glint on the brightest corner pixels.
            if open(-1, 0) && open(0, -1) && lum(p) > 170.0 {
                q = [q[0].saturating_add(40), q[1].saturating_add(40), q[2].saturating_add(40), q[3]];
            }
            out.set(x as usize, y as usize, q);
        }
    }
    out
}

/// The drawing in flat colours, before `light`.
fn icon_flat(item: &ItemDef) -> Pixels {
    let map = icon_map(&item.template);
    if map.is_empty() {
        let seed = if item.id.is_empty() { &item.display_name } else { &item.id };
        return crate::art::item_placeholder(seed);
    }
    let [m, l, d] = icon_colors(item);
    let mut p = Pixels::new(16, 16);
    for (y, row) in map.iter().enumerate().take(16) {
        for (x, ch) in row.chars().enumerate().take(16) {
            let col = match ch {
                'o' => c(24, 20, 22),
                'm' => m,
                'l' => l,
                'd' => d,
                'h' => c(137, 99, 58),
                'H' => c(92, 64, 34),
                'w' => c(235, 240, 245),
                's' => c(225, 225, 225),
                'g' => c(176, 176, 182),
                'G' => c(92, 92, 100),
                'r' => c(214, 40, 40),
                'R' => c(140, 20, 24),
                'b' => c(130, 86, 44),
                'B' => c(176, 126, 74),
                'k' => c(70, 160, 50),
                _ => continue,
            };
            // A little grain, like hand-painted pixel art.
            let n = (x * 7 + y * 13 + (x * y) % 5) % 9;
            let f = match ch {
                'o' | 'w' | 's' => 1.0,
                _ => [0.94, 1.0, 1.05, 0.97, 1.0, 1.03, 0.96, 1.0, 1.02][n],
            };
            let col = [((col[0] as f32) * f).min(255.0) as u8, ((col[1] as f32) * f).min(255.0) as u8, ((col[2] as f32) * f).min(255.0) as u8, 255];
            p.set(x, y, col);
        }
    }
    p
}

/// Extra material colours for the texture library.
pub const LIBRARY_COLORS: [(&str, [Rgba; 3]); 6] = [
    ("Ruby", [[214, 48, 49, 255], [255, 118, 117, 255], [120, 20, 24, 255]]),
    ("Sapphire", [[40, 90, 220, 255], [120, 170, 255, 255], [16, 40, 120, 255]]),
    ("Emerald", [[30, 190, 90, 255], [120, 245, 160, 255], [10, 100, 45, 255]]),
    ("Amethyst", [[150, 90, 220, 255], [205, 160, 255, 255], [80, 40, 140, 255]]),
    ("Copper", [[212, 110, 60, 255], [245, 160, 110, 255], [130, 60, 30, 255]]),
    ("Obsidian", [[50, 30, 70, 255], [100, 70, 140, 255], [20, 10, 30, 255]]),
];

/// Draws one of the maps above in the given colours.
pub fn draw(key: &str, colors: [Rgba; 3]) -> Pixels {
    let it = ItemDef { template: key.into(), id: key.into(), ..Default::default() };
    let mut p = icon_flat(&it);
    let base = icon_colors(&it);
    // Swap the default colours for the wanted ones.
    for px in p.data.iter_mut() {
        for (i, b) in base.iter().enumerate() {
            let close = (0..3).all(|k| (px[k] as i32 - b[k] as i32).abs() <= 30);
            if close && px[3] > 0 {
                let f = (px[0] as f32 + px[1] as f32 + px[2] as f32 + 1.0) / (b[0] as f32 + b[1] as f32 + b[2] as f32 + 1.0);
                let c0 = colors[i];
                *px = [((c0[0] as f32) * f).min(255.0) as u8, ((c0[1] as f32) * f).min(255.0) as u8, ((c0[2] as f32) * f).min(255.0) as u8, 255];
                break;
            }
        }
    }
    light(p)
}

/// Every drawn item texture, in several materials, for the editor's texture library.
pub fn library() -> Vec<(String, Pixels)> {
    let mut out = vec![];
    let material_maps = ["ingot", "nugget", "gem", "dust", "orb", "coin", "ring", "key"];
    let tool_maps = ["sword", "pickaxe", "axe", "shovel", "hoe", "dagger", "spear", "paxel", "helmet", "chestplate", "leggings", "boots"];
    let names: Vec<(&str, [Rgba; 3])> =
        TOOL_TIERS.iter().filter(|t| t.key != "custom").map(|t| (t.name, t.colors)).chain(LIBRARY_COLORS.iter().map(|(n, c)| (*n, *c))).collect();
    for (n, col) in &names {
        for k in material_maps.iter().chain(tool_maps.iter()) {
            out.push((format!("{n} {k}"), draw(k, *col)));
        }
    }
    let fixed = [
        "mace",
        "trident",
        "shears",
        "bow",
        "crossbow",
        "throwable",
        "egg",
        "pearl",
        "xp_bottle",
        "wind_charge",
        "food",
        "golden_food",
        "meal",
        "drink",
        "fuel",
        "stick",
        "wand",
        "bread",
        "carrot",
        "steak",
    ];
    for k in fixed {
        let it = ItemDef { template: k.into(), id: k.into(), ..Default::default() };
        out.push((k.replace('_', " "), icon(&it)));
    }
    out
}

/// The worn armor texture (64x32 layout used by vanilla armor), in the tier's colours.
pub fn armor_layer(item: &ItemDef) -> Pixels {
    let [m, l, d] = icon_colors(item);
    let mut p = Pixels::new(64, 32);
    let mut fill = |x0: usize, y0: usize, w: usize, h: usize| {
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                let edge = x == x0 || y == y0 || x == x0 + w - 1 || y == y0 + h - 1;
                let shade = if edge {
                    d
                } else if (x + y) % 7 == 0 {
                    l
                } else {
                    m
                };
                p.set(x, y, shade);
            }
        }
    };
    match item.armor_slot.as_str() {
        "head" => {
            fill(0, 0, 32, 16); // helmet box
        }
        "chest" => {
            fill(16, 16, 24, 16); // body
            fill(40, 16, 16, 16); // arms
        }
        "legs" => {
            fill(16, 16, 24, 16); // waist (layer 2 body)
            fill(0, 16, 16, 16); // legs
        }
        "feet" => {
            fill(0, 16, 16, 16); // boot area of the legs
        }
        _ => {}
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_builds_valid_json() {
        for tp in &TEMPLATES {
            let tiers = tiers_of(tp);
            let keys: Vec<&str> = if tiers.is_empty() { vec![""] } else { tiers.iter().map(|t| t.key).collect() };
            for k in keys {
                let mut it = build(tp.key, k);
                if it.display_name.is_empty() {
                    it.display_name = "Thing".into();
                }
                it.id = crate::project::identifier(&it.display_name);
                let v = crate::content::item_json("ayub", &it).unwrap_or_else(|e| panic!("{} {k}: {e}", tp.key));
                assert!(v["minecraft:item"]["components"].is_object());
                let px = icon(&it);
                assert_eq!((px.w, px.h), (16, 16));
                if tp.key != "blank" && tp.key != "material" {
                    assert!(!icon_map(tp.key).is_empty(), "{} has a drawing", tp.key);
                }
            }
        }
    }

    #[test]
    fn templates_fill_the_right_parts() {
        let sword = build("sword", "diamond");
        assert_eq!(sword.display_name, "Diamond Sword");
        assert_eq!((sword.damage, sword.durability, sword.enchant_slot.as_str()), (7, 1561, "sword"));
        let v = crate::content::item_json("a", &ItemDef { id: "s".into(), ..sword }).unwrap();
        let comp = &v["minecraft:item"]["components"];
        assert_eq!(comp["minecraft:can_destroy_in_creative"], false);
        assert!(comp["minecraft:tags"]["tags"].as_array().unwrap().iter().any(|t| t == "minecraft:is_sword"));
        assert_eq!(comp["minecraft:repairable"]["repair_items"][0]["items"][0], "minecraft:diamond");

        let pick = build("pickaxe", "iron");
        let v = crate::content::item_json("a", &ItemDef { id: "p".into(), ..pick }).unwrap();
        let comp = &v["minecraft:item"]["components"];
        assert_eq!(comp["minecraft:digger"]["destroy_speeds"][0]["speed"], 6.0);
        assert!(comp["minecraft:tags"]["tags"].as_array().unwrap().iter().any(|t| t == "minecraft:iron_tier"));

        let helmet = build("helmet", "diamond");
        assert_eq!((helmet.protection, helmet.durability, helmet.armor_slot.as_str()), (3, 363, "head"));
        let at = crate::content::armor_attachable_json("a", &ItemDef { id: "h".into(), ..helmet.clone() }).unwrap();
        assert_eq!(at["minecraft:attachable"]["description"]["geometry"]["default"], "geometry.humanoid.armor.helmet");
        assert_eq!(armor_layer(&helmet).w, 64);

        let mace = build("mace", "");
        assert_eq!((mace.ability.as_str(), mace.damage), ("smash", 6));
        let bow = build("bow", "");
        let v = crate::content::item_json("a", &ItemDef { id: "b".into(), ..bow }).unwrap();
        assert_eq!(v["minecraft:item"]["components"]["minecraft:shooter"]["ammunition"][0]["item"], "minecraft:arrow");
        let drink = build("drink", "");
        let v = crate::content::item_json("a", &ItemDef { id: "d".into(), ..drink }).unwrap();
        assert_eq!(v["minecraft:item"]["components"]["minecraft:food"]["using_converts_to"], "minecraft:glass_bottle");
        assert_eq!(v["minecraft:item"]["components"]["minecraft:use_animation"], "drink");
    }
}

#[cfg(test)]
mod sheet {
    /// Writes all template icons, 8x bigger, to the file in ICON_SHEET (for looking at them).
    #[test]
    fn icon_sheet() {
        let Ok(out) = std::env::var("ICON_SHEET") else { return };
        let s = 8;
        let n = super::TEMPLATES.len();
        let cols = 7;
        let rows = n.div_ceil(cols);
        let mut big = crate::art::Pixels::new(cols * 18 * s, rows * 18 * s);
        for (i, tp) in super::TEMPLATES.iter().enumerate() {
            let it = super::build(tp.key, "diamond");
            let px = super::icon(&crate::content::ItemDef { id: tp.key.into(), ..it });
            let _ = &px;
            let (ox, oy) = ((i % cols) * 18 * s, (i / cols) * 18 * s);
            for y in 0..16 * s {
                for x in 0..16 * s {
                    let c = px.get(x / s, y / s);
                    big.set(ox + x, oy + y, if c[3] == 0 { [60, 60, 60, 255] } else { c });
                }
            }
        }
        std::fs::write(out, big.png()).unwrap();
    }
}

#[cfg(test)]
mod library_tests {
    #[test]
    fn library_has_many_textures() {
        let lib = super::library();
        assert!(lib.len() > 150, "{}", lib.len());
        assert!(lib.iter().all(|(_, p)| p.w == 16 && p.h == 16 && p.data.iter().any(|c| c[3] > 0)));
        if let Ok(out) = std::env::var("LIB_SHEET") {
            let s = 5;
            let cols = 20;
            let rows = lib.len().div_ceil(cols);
            let mut big = crate::art::Pixels::new(cols * 18 * s, rows * 18 * s);
            for (i, (_, px)) in lib.iter().enumerate() {
                let (ox, oy) = ((i % cols) * 18 * s, (i / cols) * 18 * s);
                for y in 0..16 * s {
                    for x in 0..16 * s {
                        let c = px.get(x / s, y / s);
                        big.set(ox + x, oy + y, if c[3] == 0 { [50, 50, 50, 255] } else { c });
                    }
                }
            }
            std::fs::write(out, big.png()).unwrap();
        }
    }
}

/// A drawn picture for a Minecraft item id, used when the game's own textures aren't on this PC.
/// Ids the app has no drawing for get the plain placeholder.
pub fn vanilla_icon(id: &str) -> Pixels {
    let id = id.trim().to_lowercase();
    let id = id.strip_prefix("minecraft:").unwrap_or(&id).to_string();
    let tier = |k: &str| TOOL_TIERS.iter().find(|t| t.key == k).map(|t| t.colors);
    let lib = |n: &str| LIBRARY_COLORS.iter().find(|(name, _)| *name == n).map(|(_, c)| *c);
    let gray: [Rgba; 3] = [[90, 90, 96, 255], [140, 140, 146, 255], [40, 40, 44, 255]];
    let red: [Rgba; 3] = [[200, 20, 20, 255], [255, 80, 70, 255], [110, 10, 10, 255]];
    let coal: [Rgba; 3] = [[44, 44, 48, 255], [80, 80, 86, 255], [20, 20, 22, 255]];
    let item = |template: &str, t: &str| icon(&ItemDef { template: template.into(), id: template.into(), tier: t.into(), ..Default::default() });
    // Tools, weapons and armor: "diamond_sword", "golden_helmet" and so on.
    fn material(m: &str) -> Option<&'static str> {
        match m {
            "wooden" => Some("wood"),
            "golden" => Some("gold"),
            "stone" => Some("stone"),
            "iron" => Some("iron"),
            "diamond" => Some("diamond"),
            "netherite" => Some("netherite"),
            _ => None,
        }
    }
    if let Some((m, kind)) = id.split_once('_') {
        if let Some(t) = material(m) {
            if ["sword", "pickaxe", "axe", "shovel", "hoe", "helmet", "chestplate", "leggings", "boots"].contains(&kind) {
                if let Some(c) = tier(t) {
                    return draw(kind, c);
                }
            }
        }
    }
    let drawn = match id.as_str() {
        "diamond" => tier("diamond").map(|c| draw("gem", c)),
        "emerald" => lib("Emerald").map(|c| draw("gem", c)),
        "amethyst_shard" => lib("Amethyst").map(|c| draw("gem", c)),
        "lapis_lazuli" => lib("Sapphire").map(|c| draw("gem", c)),
        "coal" | "charcoal" => Some(draw("gem", coal)),
        "iron_ingot" => tier("iron").map(|c| draw("ingot", c)),
        "gold_ingot" => tier("gold").map(|c| draw("ingot", c)),
        "netherite_ingot" => tier("netherite").map(|c| draw("ingot", c)),
        "copper_ingot" => lib("Copper").map(|c| draw("ingot", c)),
        "iron_nugget" => tier("iron").map(|c| draw("nugget", c)),
        "gold_nugget" => tier("gold").map(|c| draw("nugget", c)),
        "redstone" => Some(draw("dust", red)),
        "gunpowder" => Some(draw("dust", gray)),
        "glowstone_dust" => tier("gold").map(|c| draw("dust", c)),
        "stick" | "blaze_rod" | "breeze_rod" => Some(item("stick", "")),
        "apple" => Some(item("food", "")),
        "golden_apple" => Some(item("golden_food", "")),
        "bread" => Some(item("bread", "")),
        "carrot" => Some(item("carrot", "")),
        "beef" | "cooked_beef" | "porkchop" | "cooked_porkchop" => Some(item("steak", "")),
        "bowl" => Some(item("meal", "")),
        "glass_bottle" | "potion" => Some(item("drink", "")),
        "ender_pearl" => Some(item("pearl", "")),
        "egg" => Some(item("egg", "")),
        "experience_bottle" => Some(item("xp_bottle", "")),
        "wind_charge" => Some(item("wind_charge", "")),
        "snowball" => Some(item("throwable", "")),
        "bow" => Some(item("bow", "")),
        "crossbow" => Some(item("crossbow", "")),
        "trident" => Some(item("trident", "")),
        "mace" => Some(item("mace", "")),
        "shears" => Some(item("shears", "")),
        "oak_log" | "spruce_log" | "birch_log" => Some(crate::picker::block_face("log", &id, "Sides")),
        "glass" => Some(crate::picker::block_face("glass", &id, "Sides")),
        "ice" | "packed_ice" => Some(crate::picker::block_face("ice", &id, "Sides")),
        "oak_leaves" => Some(crate::picker::block_face("leaves", &id, "Sides")),
        "grass_block" | "grass" => Some(crate::art::grass_side()),
        _ => None,
    };
    drawn.unwrap_or_else(|| crate::art::item_placeholder(&id))
}
