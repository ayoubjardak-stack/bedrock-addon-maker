//! Items, blocks, entities and recipes: their settings and the Bedrock JSON made from them.
//!
//! Every part also has `extra`: components written as raw JSON in the editor's
//! "Extra components" box. They are added last, so they can also replace a
//! component the form made.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

fn merge_extra(components: &mut Map<String, Value>, extra: &str) -> Result<(), String> {
    let t = extra.trim();
    if t.is_empty() {
        return Ok(());
    }
    let v: Value = serde_json::from_str(t).map_err(|e| format!("Extra components are not valid JSON: {e}"))?;
    let obj = v.as_object().ok_or("Extra components must be a JSON object, like { \"minecraft:glint\": true }")?;
    for (k, v) in obj {
        components.insert(k.clone(), v.clone());
    }
    Ok(())
}

pub fn check_extra(extra: &str) -> Result<(), String> {
    merge_extra(&mut Map::new(), extra)
}

// ------------------------------------------------------------------ items

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ItemDef {
    /// Short id without namespace, e.g. `ruby`.
    pub id: String,
    pub display_name: String,
    pub max_stack: u32,
    /// Creative menu category: construction, equipment, items, nature.
    pub category: String,
    pub hand_equipped: bool,
    pub glint: bool,
    pub allow_off_hand: bool,
    /// 0 means the item never wears out.
    pub durability: u32,
    /// Extra attack damage, 0 for none.
    pub damage: u32,
    pub food: bool,
    pub nutrition: u32,
    pub saturation: f32,
    pub can_always_eat: bool,
    /// Seconds it burns in a furnace, 0 for not a fuel.
    pub fuel: f32,
    /// The template it started from, e.g. `sword`. Only picks the starting texture.
    pub template: String,
    /// Material of a tool, weapon or armor piece: wood, stone, iron, gold, diamond, netherite, leather, chain or custom.
    pub tier: String,
    /// Colour of a custom material, like "#d63031", for its drawn textures. "" uses the default.
    pub color: String,
    /// The game's own picture this item uses, like "textures/items/iron_sword", while it hasn't
    /// been painted on. Minecraft finds it in its own resource pack, so nothing is copied.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub game_texture: String,
    /// The same for the armor as worn, like "textures/models/armor/iron_1".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub game_worn: String,
    /// Mines faster with: "", pickaxe, axe, shovel, hoe, paxel, sword or shears.
    pub tool: String,
    pub dig_speed: f32,
    /// A melee weapon: it can't break blocks in creative.
    pub weapon: bool,
    /// Which enchantments it takes: "", sword, pickaxe, bow, armor_head and so on.
    pub enchant_slot: String,
    pub enchant_value: u32,
    /// Item that repairs it in an anvil, "" for none.
    pub repair_item: String,
    /// Worn as armor: "", head, chest, legs or feet.
    pub armor_slot: String,
    pub protection: u32,
    /// Shoots like a "bow" or "crossbow", "" for neither.
    pub shooter: String,
    pub ammo: String,
    /// Entity it throws when used, like minecraft:snowball. "" for none.
    pub throws: String,
    /// Drunk instead of eaten.
    pub drink: bool,
    /// Item left after eating or drinking, like minecraft:bowl.
    pub leaves_item: String,
    /// Seconds before it can be used again, 0 for none.
    pub cooldown: f32,
    /// Script ability: "", smash (mace) or lunge (spear). Turns scripts on.
    pub ability: String,
    /// Creative menu group, like "sword" for itemGroup.name.sword. "" for none.
    pub group: String,
    pub fire_resistant: bool,
    /// "", common, uncommon, rare or epic.
    pub rarity: String,
    /// Block it places when used, "" for none.
    pub block_placer: String,
    /// Entity it spawns when used, "" for none.
    pub entity_placer: String,
    /// Extra item tags, like minecraft:is_sword.
    pub tags: Vec<String>,
    /// Effect given to what you hit: effect id, seconds, level (1 = level I). Uses a script.
    pub hit_effect: String,
    pub hit_seconds: u32,
    pub hit_level: u32,
    /// Effect given to you when you use the item. Uses a script.
    pub use_effect: String,
    pub use_seconds: u32,
    pub use_level: u32,
    /// A shaped crafting recipe that makes this item.
    pub craft: bool,
    pub craft_count: u32,
    pub craft_grid: Vec<String>,
    pub extra: String,
}

impl ItemDef {
    /// Does it need the item script (abilities and effects)?
    pub fn uses_script(&self) -> bool {
        !self.ability.is_empty() || !self.hit_effect.is_empty() || !self.use_effect.is_empty()
    }

    /// The crafting recipe for this item, if it has one.
    pub fn craft_recipe(&self, ns: &str) -> Option<RecipeDef> {
        self.craft.then(|| RecipeDef {
            id: format!("{}_crafting", self.id),
            kind: RecipeKind::Shaped,
            grid: {
                let mut g = self.craft_grid.clone();
                g.resize(9, String::new());
                g
            },
            result: format!("{ns}:{}", self.id),
            count: self.craft_count.max(1),
        })
    }
}

impl Default for ItemDef {
    fn default() -> Self {
        Self {
            id: String::new(),
            display_name: String::new(),
            max_stack: 64,
            category: "items".into(),
            hand_equipped: false,
            glint: false,
            allow_off_hand: false,
            durability: 0,
            damage: 0,
            food: false,
            nutrition: 4,
            saturation: 0.6,
            can_always_eat: false,
            fuel: 0.0,
            template: String::new(),
            tier: String::new(),
            color: String::new(),
            game_texture: String::new(),
            game_worn: String::new(),
            tool: String::new(),
            dig_speed: 6.0,
            weapon: false,
            enchant_slot: String::new(),
            enchant_value: 10,
            repair_item: String::new(),
            armor_slot: String::new(),
            protection: 0,
            shooter: String::new(),
            ammo: "minecraft:arrow".into(),
            throws: String::new(),
            drink: false,
            leaves_item: String::new(),
            cooldown: 0.0,
            ability: String::new(),
            group: String::new(),
            fire_resistant: false,
            rarity: String::new(),
            block_placer: String::new(),
            entity_placer: String::new(),
            tags: vec![],
            hit_effect: String::new(),
            hit_seconds: 5,
            hit_level: 1,
            use_effect: String::new(),
            use_seconds: 10,
            use_level: 1,
            craft: false,
            craft_count: 1,
            craft_grid: vec![String::new(); 9],
            extra: String::new(),
        }
    }
}

pub fn item_json(ns: &str, it: &ItemDef) -> Result<Value, String> {
    let full = format!("{ns}:{}", it.id);
    let mut c = Map::new();
    c.insert("minecraft:icon".into(), json!({ "textures": { "default": format!("{ns}_{}", it.id) } }));
    c.insert("minecraft:display_name".into(), json!({ "value": format!("item.{full}.name") }));
    let stack = if it.durability > 0 { 1 } else { it.max_stack.clamp(1, 64) };
    c.insert("minecraft:max_stack_size".into(), json!(stack));
    if it.hand_equipped {
        c.insert("minecraft:hand_equipped".into(), json!(true));
    }
    if it.glint {
        c.insert("minecraft:glint".into(), json!(true));
    }
    if it.allow_off_hand {
        c.insert("minecraft:allow_off_hand".into(), json!(true));
    }
    if it.durability > 0 {
        c.insert("minecraft:durability".into(), json!({ "max_durability": it.durability }));
    }
    if it.damage > 0 {
        c.insert("minecraft:damage".into(), json!({ "value": it.damage }));
    }
    if it.food {
        let mut food = json!({ "nutrition": it.nutrition, "saturation_modifier": it.saturation, "can_always_eat": it.can_always_eat });
        if !it.leaves_item.trim().is_empty() {
            food["using_converts_to"] = json!(full_id(&it.leaves_item));
        }
        c.insert("minecraft:food".into(), food);
        c.insert("minecraft:use_modifiers".into(), json!({ "use_duration": 1.6, "movement_modifier": 0.35 }));
        c.insert("minecraft:use_animation".into(), json!(if it.drink { "drink" } else { "eat" }));
    }
    if it.fuel > 0.0 {
        c.insert("minecraft:fuel".into(), json!({ "duration": it.fuel }));
    }
    let mut tags: Vec<String> = vec![];
    let tool = it.tool.as_str();
    if !tool.is_empty() {
        let speeds = dig_speeds(tool, it.dig_speed);
        if !speeds.is_empty() {
            c.insert("minecraft:digger".into(), json!({ "use_efficiency": true, "destroy_speeds": speeds }));
        }
        let kinds: &[&str] = match tool {
            "paxel" => &["pickaxe", "axe", "shovel"],
            "pickaxe" | "axe" | "shovel" | "hoe" | "sword" => std::slice::from_ref(&tool),
            _ => &[],
        };
        for k in kinds {
            tags.push(format!("minecraft:is_{k}"));
        }
        if tool != "sword" && tool != "shears" {
            tags.push("minecraft:is_tool".into());
        }
        if let Some(t) = tier_tag(&it.tier) {
            tags.push(t.into());
        }
    }
    if it.weapon {
        c.insert("minecraft:can_destroy_in_creative".into(), json!(false));
    }
    if !it.armor_slot.is_empty() {
        c.insert("minecraft:wearable".into(), json!({ "slot": armor_slot_name(&it.armor_slot), "protection": it.protection }));
        tags.push("minecraft:is_armor".into());
    }
    if !it.enchant_slot.is_empty() {
        c.insert("minecraft:enchantable".into(), json!({ "slot": it.enchant_slot, "value": it.enchant_value.clamp(1, 50) }));
    }
    if it.durability > 0 {
        let mut repair = vec![json!({
            "items": [full],
            "repair_amount": "context.other->query.remaining_durability + 0.05 * context.other->query.max_durability"
        })];
        if !it.repair_item.trim().is_empty() {
            repair.insert(0, json!({ "items": [full_id(&it.repair_item)], "repair_amount": "query.max_durability * 0.25" }));
        }
        c.insert("minecraft:repairable".into(), json!({ "repair_items": repair }));
    }
    match it.shooter.as_str() {
        "bow" | "crossbow" => {
            let crossbow = it.shooter == "crossbow";
            let ammo = if it.ammo.trim().is_empty() { "minecraft:arrow".to_string() } else { full_id(&it.ammo) };
            c.insert(
                "minecraft:shooter".into(),
                json!({
                    "ammunition": [{ "item": ammo, "use_offhand": true, "search_inventory": true, "use_in_creative": true }],
                    "max_draw_duration": if crossbow { 1.25 } else { 1.0 },
                    "scale_power_by_draw_duration": true,
                    "charge_on_draw": crossbow
                }),
            );
            c.insert("minecraft:use_modifiers".into(), json!({ "use_duration": 3600, "movement_modifier": 0.35 }));
            c.insert("minecraft:use_animation".into(), json!(if crossbow { "crossbow" } else { "bow" }));
        }
        _ => {}
    }
    if !it.throws.trim().is_empty() {
        c.insert("minecraft:throwable".into(), json!({ "do_swing_animation": true, "launch_power_scale": 1.0, "max_launch_power": 1.0 }));
        c.insert("minecraft:projectile".into(), json!({ "projectile_entity": full_id(&it.throws) }));
    }
    if it.cooldown > 0.0 {
        c.insert("minecraft:cooldown".into(), json!({ "category": full, "duration": it.cooldown }));
    }
    if it.fire_resistant {
        c.insert("minecraft:fire_resistant".into(), json!({ "value": true }));
    }
    if !it.rarity.is_empty() {
        c.insert("minecraft:rarity".into(), json!(it.rarity));
    }
    if !it.block_placer.trim().is_empty() {
        c.insert("minecraft:block_placer".into(), json!({ "block": full_id(&it.block_placer) }));
    }
    if !it.entity_placer.trim().is_empty() {
        c.insert("minecraft:entity_placer".into(), json!({ "entity": full_id(&it.entity_placer) }));
    }
    for t in &it.tags {
        let t = t.trim();
        if !t.is_empty() && !tags.iter().any(|x| x == t) {
            tags.push(t.to_string());
        }
    }
    if !tags.is_empty() {
        c.insert("minecraft:tags".into(), json!({ "tags": tags }));
    }
    merge_extra(&mut c, &it.extra)?;
    Ok(json!({
        "format_version": "1.21.40",
        "minecraft:item": {
            "description": { "identifier": full, "menu_category": menu_category(&it.category, &it.group) },
            "components": c
        }
    }))
}

fn menu_category(category: &str, group: &str) -> Value {
    if group.trim().is_empty() {
        json!({ "category": category })
    } else {
        json!({ "category": category, "group": format!("minecraft:itemGroup.name.{}", group.trim()) })
    }
}

/// Effects an item can give, as (id, name).
pub const EFFECTS: [(&str, &str); 26] = [
    ("speed", "Speed"),
    ("slowness", "Slowness"),
    ("haste", "Haste"),
    ("mining_fatigue", "Mining fatigue"),
    ("strength", "Strength"),
    ("weakness", "Weakness"),
    ("instant_health", "Instant health"),
    ("instant_damage", "Instant damage"),
    ("jump_boost", "Jump boost"),
    ("nausea", "Nausea"),
    ("regeneration", "Regeneration"),
    ("resistance", "Resistance"),
    ("fire_resistance", "Fire resistance"),
    ("water_breathing", "Water breathing"),
    ("invisibility", "Invisibility"),
    ("blindness", "Blindness"),
    ("night_vision", "Night vision"),
    ("hunger", "Hunger"),
    ("poison", "Poison"),
    ("wither", "Wither"),
    ("health_boost", "Health boost"),
    ("absorption", "Absorption"),
    ("levitation", "Levitation"),
    ("slow_falling", "Slow falling"),
    ("darkness", "Darkness"),
    ("wind_charged", "Wind charged"),
];

/// Creative menu groups for items, as (id, name).
pub const ITEM_GROUPS: [(&str, &str); 17] = [
    ("", "None"),
    ("sword", "Swords"),
    ("axe", "Axes"),
    ("pickaxe", "Pickaxes"),
    ("shovel", "Shovels"),
    ("hoe", "Hoes"),
    ("helmet", "Helmets"),
    ("chestplate", "Chestplates"),
    ("leggings", "Leggings"),
    ("boots", "Boots"),
    ("arrow", "Arrows"),
    ("cookedFood", "Cooked food"),
    ("miscFood", "Other food"),
    ("potion", "Potions"),
    ("ore", "Ores"),
    ("record", "Music discs"),
    ("enchantedBook", "Enchanted books"),
];

/// What a tool mines faster. Block tags are the ones vanilla blocks carry.
fn dig_speeds(tool: &str, speed: f32) -> Vec<Value> {
    let tags = |q: &str, speed: f32| json!({ "block": { "tags": q }, "speed": speed });
    let pick = "query.any_tag('stone', 'metal', 'rail', 'diamond_pick_diggable', 'iron_pick_diggable', 'stone_pick_diggable', 'gold_pick_diggable', 'wood_pick_diggable')";
    let axe = "query.any_tag('wood', 'log', 'pumpkin', 'plant')";
    let shovel = "query.any_tag('dirt', 'sand', 'gravel', 'grass', 'snow')";
    match tool {
        "pickaxe" => vec![tags(pick, speed)],
        "axe" => vec![tags(axe, speed)],
        "shovel" => vec![tags(shovel, speed)],
        "hoe" => vec![tags("query.any_tag('plant', 'crop', 'leaves')", speed)],
        "paxel" => vec![tags(pick, speed), tags(axe, speed), tags(shovel, speed)],
        "sword" => vec![json!({ "block": "minecraft:web", "speed": 15 }), json!({ "block": "minecraft:bamboo", "speed": 10 })],
        "shears" => vec![json!({ "block": "minecraft:web", "speed": 15 }), tags("query.any_tag('leaves', 'wool')", 5.0)],
        _ => vec![],
    }
}

/// Vanilla tier tag, which decides which blocks a pickaxe can mine and drop.
fn tier_tag(tier: &str) -> Option<&'static str> {
    Some(match tier {
        "wood" => "minecraft:wooden_tier",
        "stone" => "minecraft:stone_tier",
        "iron" => "minecraft:iron_tier",
        "gold" => "minecraft:golden_tier",
        "diamond" => "minecraft:diamond_tier",
        "netherite" | "custom" => "minecraft:netherite_tier",
        _ => return None,
    })
}

fn armor_slot_name(slot: &str) -> &'static str {
    match slot {
        "head" => "slot.armor.head",
        "legs" => "slot.armor.legs",
        "feet" => "slot.armor.feet",
        _ => "slot.armor.chest",
    }
}

/// The resource pack file that makes worn armor show on the player.
pub fn armor_attachable_json(ns: &str, it: &ItemDef) -> Option<Value> {
    let (geo, var) = match it.armor_slot.as_str() {
        "head" => ("geometry.humanoid.armor.helmet", "variable.helmet_layer_visible = 0.0;"),
        "chest" => ("geometry.humanoid.armor.chestplate", "variable.chest_layer_visible = 0.0;"),
        "legs" => ("geometry.humanoid.armor.leggings", "variable.leg_layer_visible = 0.0;"),
        "feet" => ("geometry.humanoid.armor.boots", "variable.boot_layer_visible = 0.0;"),
        _ => return None,
    };
    Some(json!({
        "format_version": "1.10.0",
        "minecraft:attachable": {
            "description": {
                "identifier": format!("{ns}:{}", it.id),
                "materials": { "default": "armor", "enchanted": "armor_enchanted" },
                "textures": {
                    "default": if it.game_worn.is_empty() { format!("textures/models/armor/{ns}_{}", it.id) } else { it.game_worn.clone() },
                    "enchanted": "textures/misc/enchanted_item_glint"
                },
                "geometry": { "default": geo },
                "scripts": { "parent_setup": var },
                "render_controllers": ["controller.render.armor"]
            }
        }
    }))
}

// ------------------------------------------------------------------ blocks

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct BlockDef {
    pub id: String,
    pub display_name: String,
    /// Seconds to break by hand.
    pub destroy_time: f32,
    pub resistance: f32,
    /// 0 to 15.
    pub light: u32,
    /// How much light it blocks, 0 to 15.
    pub light_dampening: u32,
    pub friction: f32,
    pub category: String,
    /// stone, wood, grass, gravel, glass, metal...
    pub sound: String,
    /// opaque, alpha_test (see-through holes) or blend (glass-like)
    pub render: String,
    /// One texture on every side, or its own top and bottom texture too.
    pub top_bottom: bool,
    pub flammable: bool,
    pub map_color: String,
    /// "itself", "nothing" or "item"
    pub drops: String,
    pub drop_item: String,
    pub drop_min: u32,
    pub drop_max: u32,
    /// Starting texture style from the Select item screen: log, glass, leaves, ice, ore, glowing.
    pub look: String,
    /// The game's own pictures used for each of `texture_keys` that hasn't been painted on,
    /// like "textures/blocks/glass"; "" for one that has its own picture.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub game_textures: Vec<String>,
    pub extra: String,
}

impl Default for BlockDef {
    fn default() -> Self {
        Self {
            id: String::new(),
            display_name: String::new(),
            destroy_time: 1.5,
            resistance: 6.0,
            light: 0,
            light_dampening: 15,
            friction: 0.4,
            category: "construction".into(),
            sound: "stone".into(),
            render: "opaque".into(),
            top_bottom: false,
            flammable: false,
            map_color: String::new(),
            drops: "itself".into(),
            drop_item: String::new(),
            drop_min: 1,
            drop_max: 1,
            look: String::new(),
            game_textures: vec![],
            extra: String::new(),
        }
    }
}

impl BlockDef {
    pub fn texture_keys(&self, ns: &str) -> Vec<String> {
        let base = format!("{ns}_{}", self.id);
        if self.top_bottom {
            vec![base.clone(), format!("{base}_top"), format!("{base}_bottom")]
        } else {
            vec![base]
        }
    }
}

pub fn block_json(ns: &str, b: &BlockDef) -> Result<Value, String> {
    let full = format!("{ns}:{}", b.id);
    let mut c = Map::new();
    c.insert("minecraft:destructible_by_mining".into(), json!({ "seconds_to_destroy": b.destroy_time.max(0.0) }));
    c.insert("minecraft:destructible_by_explosion".into(), json!({ "explosion_resistance": b.resistance.max(0.0) }));
    let key = format!("{ns}_{}", b.id);
    let render = if b.render.is_empty() { "opaque" } else { &b.render };
    let mut mi = Map::new();
    mi.insert("*".into(), json!({ "texture": key, "render_method": render }));
    if b.top_bottom {
        mi.insert("up".into(), json!({ "texture": format!("{key}_top"), "render_method": render }));
        mi.insert("down".into(), json!({ "texture": format!("{key}_bottom"), "render_method": render }));
    }
    c.insert("minecraft:material_instances".into(), Value::Object(mi));
    c.insert("minecraft:geometry".into(), json!("minecraft:geometry.full_block"));
    if b.light > 0 {
        c.insert("minecraft:light_emission".into(), json!(b.light.min(15)));
    }
    if b.light_dampening != 15 || render != "opaque" {
        c.insert("minecraft:light_dampening".into(), json!(b.light_dampening.min(15)));
    }
    if (b.friction - 0.4).abs() > 0.001 {
        c.insert("minecraft:friction".into(), json!(b.friction.clamp(0.0, 0.9)));
    }
    if b.flammable {
        c.insert("minecraft:flammable".into(), json!({ "catch_chance_modifier": 5, "destroy_chance_modifier": 20 }));
    }
    if !b.map_color.trim().is_empty() {
        c.insert("minecraft:map_color".into(), json!(b.map_color.trim()));
    }
    if b.drops != "itself" {
        c.insert("minecraft:loot".into(), json!(format!("loot_tables/blocks/{}.json", b.id)));
    }
    merge_extra(&mut c, &b.extra)?;
    Ok(json!({
        "format_version": "1.21.40",
        "minecraft:block": {
            "description": { "identifier": full, "menu_category": { "category": b.category } },
            "components": c
        }
    }))
}

/// Loot table for a block that doesn't drop itself, or None when it does.
pub fn block_loot_json(b: &BlockDef) -> Option<Value> {
    match b.drops.as_str() {
        "nothing" => Some(json!({ "pools": [] })),
        "item" => Some(loot_table(&[DropDef { item: b.drop_item.clone(), min: b.drop_min, max: b.drop_max, chance: 1.0 }])),
        _ => None,
    }
}

// ------------------------------------------------------------------ entities

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DropDef {
    pub item: String,
    pub min: u32,
    pub max: u32,
    /// 0.0 to 1.0
    pub chance: f32,
}

impl Default for DropDef {
    fn default() -> Self {
        Self { item: String::new(), min: 1, max: 1, chance: 1.0 }
    }
}

pub fn loot_table(drops: &[DropDef]) -> Value {
    let pools: Vec<Value> = drops
        .iter()
        .filter(|d| !d.item.trim().is_empty())
        .map(|d| {
            let (lo, hi) = (d.min.min(d.max), d.max.max(d.min).max(1));
            let mut pool = json!({
                "rolls": 1,
                "entries": [{
                    "type": "item",
                    "name": full_id(&d.item),
                    "weight": 1,
                    "functions": [{ "function": "set_count", "count": { "min": lo, "max": hi } }]
                }]
            });
            if d.chance < 0.999 {
                pool["conditions"] = json!([{ "condition": "random_chance", "chance": d.chance.clamp(0.0, 1.0) }]);
            }
            pool
        })
        .collect();
    json!({ "pools": pools })
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SpawnDef {
    pub enabled: bool,
    pub biomes: Vec<String>,
    pub underground: bool,
    pub weight: u32,
    pub herd_min: u32,
    pub herd_max: u32,
}

impl Default for SpawnDef {
    fn default() -> Self {
        Self { enabled: false, biomes: vec!["plains".into(), "forest".into()], underground: false, weight: 8, herd_min: 1, herd_max: 3 }
    }
}

pub const BIOME_TAGS: [&str; 14] =
    ["plains", "forest", "birch", "taiga", "jungle", "savanna", "desert", "mesa", "swamp", "mountains", "ice", "ocean", "beach", "the_nether"];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EntityDef {
    pub id: String,
    pub display_name: String,
    pub health: u32,
    pub speed: f32,
    pub hostile: bool,
    pub damage: u32,
    /// Families it attacks when hostile, e.g. player, villager.
    pub targets: Vec<String>,
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub fire_immune: bool,
    pub knockback_resistance: f32,
    /// Spawn egg colours, like "#3fae4c".
    pub egg_base: String,
    pub egg_spots: String,
    pub drops: Vec<DropDef>,
    pub spawn: SpawnDef,
    /// "quadruped" for the app's own model, "custom" for an imported Blockbench model.
    pub model: String,
    /// geometry identifier inside the imported .geo.json
    pub geometry: String,
    /// Use the game's walk animation (needs bones leg0..leg3) and head turning (bone head).
    pub animate: bool,
    /// Built-in movement for a model made from a 3D template ("car", "robot"...): wheels and
    /// rotors spin, legs walk, wings flap. "" for none.
    pub motion: String,
    pub extra: String,
}

impl Default for EntityDef {
    fn default() -> Self {
        Self {
            id: String::new(),
            display_name: String::new(),
            health: 20,
            speed: 0.25,
            hostile: false,
            damage: 3,
            targets: vec!["player".into()],
            width: 0.9,
            height: 1.1,
            scale: 1.0,
            fire_immune: false,
            knockback_resistance: 0.0,
            egg_base: "#46965a".into(),
            egg_spots: "#e6d25a".into(),
            drops: vec![],
            spawn: SpawnDef::default(),
            model: "quadruped".into(),
            geometry: String::new(),
            animate: true,
            motion: String::new(),
            extra: String::new(),
        }
    }
}

impl EntityDef {
    pub fn geometry_id(&self, ns: &str) -> String {
        if self.model == "custom" && !self.geometry.trim().is_empty() {
            self.geometry.trim().to_string()
        } else {
            format!("geometry.{ns}_{}", self.id)
        }
    }
}

pub fn entity_behavior_json(ns: &str, e: &EntityDef) -> Result<Value, String> {
    let full = format!("{ns}:{}", e.id);
    let mut c = Map::new();
    c.insert("minecraft:type_family".into(), json!({ "family": [format!("{ns}_{}", e.id), if e.hostile { "monster" } else { "mob" }] }));
    c.insert("minecraft:health".into(), json!({ "value": e.health.max(1), "max": e.health.max(1) }));
    c.insert("minecraft:collision_box".into(), json!({ "width": e.width.max(0.1), "height": e.height.max(0.1) }));
    if (e.scale - 1.0).abs() > 0.001 {
        c.insert("minecraft:scale".into(), json!({ "value": e.scale.max(0.05) }));
    }
    c.insert("minecraft:physics".into(), json!({}));
    c.insert("minecraft:pushable".into(), json!({ "is_pushable": true, "is_pushable_by_piston": true }));
    c.insert("minecraft:breathable".into(), json!({ "total_supply": 15, "suffocate_time": 0 }));
    c.insert("minecraft:movement".into(), json!({ "value": e.speed.clamp(0.0, 1.0) }));
    c.insert("minecraft:movement.basic".into(), json!({}));
    c.insert("minecraft:jump.static".into(), json!({}));
    c.insert("minecraft:navigation.walk".into(), json!({ "can_walk": true, "avoid_water": true, "avoid_damage_blocks": true }));
    c.insert("minecraft:behavior.float".into(), json!({ "priority": 0 }));
    c.insert("minecraft:behavior.random_stroll".into(), json!({ "priority": 6, "speed_multiplier": 1.0 }));
    c.insert("minecraft:behavior.look_at_player".into(), json!({ "priority": 7, "look_distance": 6.0 }));
    c.insert("minecraft:behavior.random_look_around".into(), json!({ "priority": 8 }));
    if e.fire_immune {
        c.insert("minecraft:fire_immune".into(), json!({}));
    }
    if e.knockback_resistance > 0.0 {
        c.insert("minecraft:knockback_resistance".into(), json!({ "value": e.knockback_resistance.clamp(0.0, 1.0) }));
    }
    if !e.drops.iter().all(|d| d.item.trim().is_empty()) {
        c.insert("minecraft:loot".into(), json!({ "table": format!("loot_tables/entities/{}.json", e.id) }));
    }
    if e.hostile {
        c.insert("minecraft:attack".into(), json!({ "damage": e.damage.max(1) }));
        c.insert("minecraft:behavior.melee_attack".into(), json!({ "priority": 3, "speed_multiplier": 1.2, "track_target": true }));
        let targets: Vec<Value> = if e.targets.is_empty() { vec![json!("player")] } else { e.targets.iter().map(|t| json!(t)).collect() };
        let entity_types: Vec<Value> =
            targets.iter().map(|t| json!({ "filters": { "test": "is_family", "subject": "other", "value": t }, "max_dist": 16 })).collect();
        c.insert("minecraft:behavior.nearest_attackable_target".into(), json!({ "priority": 2, "must_see": true, "entity_types": entity_types }));
        c.insert("minecraft:behavior.hurt_by_target".into(), json!({ "priority": 1 }));
    } else {
        c.insert("minecraft:behavior.panic".into(), json!({ "priority": 1, "speed_multiplier": 1.25 }));
    }
    merge_extra(&mut c, &e.extra)?;
    Ok(json!({
        "format_version": "1.21.40",
        "minecraft:entity": {
            "description": { "identifier": full, "is_spawnable": true, "is_summonable": true },
            "components": c
        }
    }))
}

pub fn entity_client_json(ns: &str, e: &EntityDef) -> Value {
    let key = format!("{ns}_{}", e.id);
    let mut desc = json!({
        "identifier": format!("{ns}:{}", e.id),
        "materials": { "default": "entity_alphatest" },
        "textures": { "default": format!("textures/entity/{key}") },
        "geometry": { "default": e.geometry_id(ns) },
        "render_controllers": ["controller.render.default"],
        "spawn_egg": { "base_color": e.egg_base, "overlay_color": e.egg_spots }
    });
    if e.animate {
        desc["animations"] = json!({
            "walk": "animation.quadruped.walk",
            "look_at_target": "animation.common.look_at_target"
        });
        desc["scripts"] = json!({ "animate": ["walk", "look_at_target"] });
    } else if e.model == "custom" && crate::model_templates::has_motion(&e.motion) {
        let mut anims = json!({ "move": format!("animation.{ns}_{}.move", e.id) });
        let mut run = vec![json!("move")];
        if crate::model_templates::turns_head(&e.motion) {
            anims["look_at_target"] = json!("animation.common.look_at_target");
            run.push(json!("look_at_target"));
        }
        desc["animations"] = anims;
        desc["scripts"] = json!({ "animate": run });
    }
    json!({ "format_version": "1.10.0", "minecraft:client_entity": { "description": desc } })
}

/// The app's own four-legged body, which the game's walk animation can move.
pub fn entity_geometry_json(ns: &str, e: &EntityDef) -> Value {
    let leg = |name: &str, x: f32, z: f32| {
        json!({
            "name": name, "parent": "body", "pivot": [x + 2.0, 6.0, z + 2.0],
            "cubes": [{ "origin": [x, 0.0, z], "size": [4, 6, 4], "uv": [32, 24] }]
        })
    };
    json!({
        "format_version": "1.12.0",
        "minecraft:geometry": [{
            "description": {
                "identifier": format!("geometry.{ns}_{}", e.id),
                "texture_width": 64,
                "texture_height": 64,
                "visible_bounds_width": 2,
                "visible_bounds_height": 2,
                "visible_bounds_offset": [0, 1, 0]
            },
            "bones": [
                { "name": "body", "pivot": [0, 10, 0], "cubes": [{ "origin": [-5, 6, -7], "size": [10, 8, 14], "uv": [0, 0] }] },
                { "name": "head", "parent": "body", "pivot": [0, 12, -7], "cubes": [{ "origin": [-4, 9, -13], "size": [8, 8, 8], "uv": [0, 24] }] },
                leg("leg0", -5.0, 3.0),
                leg("leg1", 1.0, 3.0),
                leg("leg2", -5.0, -7.0),
                leg("leg3", 1.0, -7.0)
            ]
        }]
    })
}

pub fn spawn_rules_json(ns: &str, e: &EntityDef) -> Value {
    let s = &e.spawn;
    let mut cond = Map::new();
    if s.underground {
        cond.insert("minecraft:spawns_underground".into(), json!({}));
    } else {
        cond.insert("minecraft:spawns_on_surface".into(), json!({}));
    }
    if e.hostile {
        cond.insert("minecraft:brightness_filter".into(), json!({ "min": 0, "max": 7, "adjust_for_weather": true }));
        cond.insert("minecraft:difficulty_filter".into(), json!({ "min": "easy", "max": "hard" }));
    } else {
        cond.insert("minecraft:brightness_filter".into(), json!({ "min": 7, "max": 15, "adjust_for_weather": false }));
    }
    cond.insert("minecraft:weight".into(), json!({ "default": s.weight.max(1) }));
    cond.insert("minecraft:herd".into(), json!({ "min_size": s.herd_min.max(1), "max_size": s.herd_max.max(s.herd_min).max(1) }));
    cond.insert("minecraft:density_limit".into(), json!({ "surface": 6, "underground": 4 }));
    let tags: Vec<Value> = s.biomes.iter().map(|b| json!({ "test": "has_biome_tag", "value": b })).collect();
    if !tags.is_empty() {
        cond.insert("minecraft:biome_filter".into(), json!([{ "any_of": tags }]));
    }
    json!({
        "format_version": "1.8.0",
        "minecraft:spawn_rules": {
            "description": {
                "identifier": format!("{ns}:{}", e.id),
                "population_control": if e.hostile { "monster" } else { "animal" }
            },
            "conditions": [Value::Object(cond)]
        }
    })
}

/// Reads the geometry identifier, bone names and texture size from a Blockbench / Bedrock .geo.json.
pub fn read_geometry(text: &str) -> Result<(String, Vec<String>, [u32; 2]), String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("That model file is not valid JSON: {e}"))?;
    let geo = v
        .get("minecraft:geometry")
        .and_then(|g| g.as_array())
        .and_then(|a| a.first())
        .ok_or("That file has no \"minecraft:geometry\". Export it from Blockbench as a Bedrock model.")?;
    let id = geo["description"]["identifier"].as_str().ok_or("The model has no identifier.")?.to_string();
    let bones = geo["bones"].as_array().map(|b| b.iter().filter_map(|x| x["name"].as_str().map(String::from)).collect()).unwrap_or_default();
    let w = geo["description"]["texture_width"].as_u64().unwrap_or(64) as u32;
    let h = geo["description"]["texture_height"].as_u64().unwrap_or(64) as u32;
    Ok((id, bones, [w, h]))
}

// ------------------------------------------------------------------ recipes

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum RecipeKind {
    Shaped,
    Shapeless,
    Furnace,
}

impl RecipeKind {
    pub fn label(self) -> &'static str {
        match self {
            RecipeKind::Shaped => "Crafting (shaped)",
            RecipeKind::Shapeless => "Crafting (any order)",
            RecipeKind::Furnace => "Furnace",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RecipeDef {
    pub id: String,
    pub kind: RecipeKind,
    /// 3x3 crafting grid, row by row. Empty string is an empty slot.
    /// Shapeless uses the filled slots in any order; furnace uses slot 0.
    pub grid: Vec<String>,
    pub result: String,
    pub count: u32,
}

/// Turns "diamond" into "minecraft:diamond"; keeps "ayub:ruby" as it is.
pub fn full_id(s: &str) -> String {
    let s = s.trim().to_lowercase().replace(' ', "_");
    if s.is_empty() || s.contains(':') {
        s
    } else {
        format!("minecraft:{s}")
    }
}

pub fn recipe_json(ns: &str, r: &RecipeDef) -> Result<Value, String> {
    let result = full_id(&r.result);
    if result.is_empty() {
        return Err("Pick what the recipe makes.".into());
    }
    let id = format!("{ns}:{}", r.id);
    let count = r.count.clamp(1, 64);
    let slot = |i: usize| r.grid.get(i).map(|s| full_id(s)).unwrap_or_default();
    match r.kind {
        RecipeKind::Shaped => {
            let filled: Vec<usize> = (0..9).filter(|&i| !slot(i).is_empty()).collect();
            if filled.is_empty() {
                return Err("Put at least one item in the grid.".into());
            }
            let (rows, cols): (Vec<usize>, Vec<usize>) = filled.iter().map(|&i| (i / 3, i % 3)).unzip();
            let (r0, r1) = (*rows.iter().min().unwrap(), *rows.iter().max().unwrap());
            let (c0, c1) = (*cols.iter().min().unwrap(), *cols.iter().max().unwrap());
            let mut letters: Vec<String> = vec![];
            let mut key = Map::new();
            let mut pattern = vec![];
            for row in r0..=r1 {
                let mut line = String::new();
                for col in c0..=c1 {
                    let item = slot(row * 3 + col);
                    if item.is_empty() {
                        line.push(' ');
                        continue;
                    }
                    let n = match letters.iter().position(|l| *l == item) {
                        Some(n) => n,
                        None => {
                            letters.push(item.clone());
                            letters.len() - 1
                        }
                    };
                    let ch = (b'A' + n as u8) as char;
                    key.insert(ch.to_string(), json!({ "item": item }));
                    line.push(ch);
                }
                pattern.push(line);
            }
            Ok(json!({
                "format_version": "1.20.10",
                "minecraft:recipe_shaped": {
                    "description": { "identifier": id },
                    "tags": ["crafting_table"],
                    "pattern": pattern,
                    "key": key,
                    "result": { "item": result, "count": count }
                }
            }))
        }
        RecipeKind::Shapeless => {
            let mut ingredients: Vec<(String, u32)> = vec![];
            for i in 0..9 {
                let item = slot(i);
                if item.is_empty() {
                    continue;
                }
                match ingredients.iter_mut().find(|(n, _)| *n == item) {
                    Some((_, c)) => *c += 1,
                    None => ingredients.push((item, 1)),
                }
            }
            if ingredients.is_empty() {
                return Err("Put at least one item in the grid.".into());
            }
            let list: Vec<Value> = ingredients.iter().map(|(n, c)| json!({ "item": n, "count": c })).collect();
            Ok(json!({
                "format_version": "1.20.10",
                "minecraft:recipe_shapeless": {
                    "description": { "identifier": id },
                    "tags": ["crafting_table"],
                    "ingredients": list,
                    "result": { "item": result, "count": count }
                }
            }))
        }
        RecipeKind::Furnace => {
            let input = slot(0);
            if input.is_empty() {
                return Err("Pick what goes into the furnace.".into());
            }
            Ok(json!({
                "format_version": "1.20.10",
                "minecraft:recipe_furnace": {
                    "description": { "identifier": id },
                    "tags": ["furnace", "blast_furnace"],
                    "input": input,
                    "output": result
                }
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recipe(kind: RecipeKind, grid: &[&str]) -> RecipeDef {
        let mut g: Vec<String> = grid.iter().map(|s| s.to_string()).collect();
        g.resize(9, String::new());
        RecipeDef { id: "r".into(), kind, grid: g, result: "ayub:ruby_sword".into(), count: 1 }
    }

    #[test]
    fn shaped_pattern_is_trimmed_and_keyed() {
        let r = recipe(RecipeKind::Shaped, &["", "ayub:ruby", "", "", "ayub:ruby", "", "", "stick", ""]);
        let v = recipe_json("ayub", &r).unwrap();
        let s = &v["minecraft:recipe_shaped"];
        assert_eq!(s["pattern"], json!(["A", "A", "B"]));
        assert_eq!(s["key"]["A"]["item"], "ayub:ruby");
        assert_eq!(s["key"]["B"]["item"], "minecraft:stick");
        assert_eq!(s["result"]["item"], "ayub:ruby_sword");
    }

    #[test]
    fn shapeless_counts_and_furnace() {
        let r = recipe(RecipeKind::Shapeless, &["iron_ingot", "iron_ingot", "", "coal"]);
        let v = recipe_json("ayub", &r).unwrap();
        assert_eq!(v["minecraft:recipe_shapeless"]["ingredients"][0], json!({ "item": "minecraft:iron_ingot", "count": 2 }));
        let f = recipe(RecipeKind::Furnace, &["ayub:raw_ruby"]);
        let v = recipe_json("ayub", &f).unwrap();
        assert_eq!(v["minecraft:recipe_furnace"]["input"], "ayub:raw_ruby");
        assert!(recipe_json("ayub", &recipe(RecipeKind::Shaped, &[])).is_err());
    }

    #[test]
    fn items_get_their_components() {
        let it = ItemDef { id: "ruby_sword".into(), display_name: "Ruby Sword".into(), durability: 500, damage: 7, hand_equipped: true, ..Default::default() };
        let v = item_json("ayub", &it).unwrap();
        let c = &v["minecraft:item"]["components"];
        assert_eq!(c["minecraft:max_stack_size"], 1, "tools don't stack");
        assert_eq!(c["minecraft:durability"]["max_durability"], 500);
        assert_eq!(c["minecraft:damage"]["value"], 7);
        assert_eq!(c["minecraft:hand_equipped"], true);
        let food =
            ItemDef { id: "ruby_apple".into(), food: true, extra: r#"{"minecraft:glint": true, "minecraft:max_stack_size": 16}"#.into(), ..Default::default() };
        let v = item_json("ayub", &food).unwrap();
        let c = &v["minecraft:item"]["components"];
        assert_eq!(c["minecraft:food"]["nutrition"], 4);
        assert_eq!(c["minecraft:glint"], true);
        assert_eq!(c["minecraft:max_stack_size"], 16, "extra components win");
        let bad = ItemDef { extra: "{oops".into(), ..Default::default() };
        assert!(item_json("ayub", &bad).is_err());
        assert!(check_extra("[1]").is_err());
    }

    #[test]
    fn entity_and_block_json() {
        let mut e = EntityDef { id: "ruby_golem".into(), display_name: "Ruby Golem".into(), health: 30, hostile: true, damage: 4, ..Default::default() };
        e.targets = vec!["player".into(), "villager".into()];
        e.drops = vec![DropDef { item: "ayub:ruby".into(), min: 1, max: 3, chance: 0.5 }];
        e.spawn.enabled = true;
        let b = entity_behavior_json("ayub", &e).unwrap();
        let c = &b["minecraft:entity"]["components"];
        assert_eq!(b["minecraft:entity"]["description"]["identifier"], "ayub:ruby_golem");
        assert_eq!(c["minecraft:behavior.nearest_attackable_target"]["entity_types"].as_array().unwrap().len(), 2);
        assert_eq!(c["minecraft:loot"]["table"], "loot_tables/entities/ruby_golem.json");
        let loot = loot_table(&e.drops);
        assert_eq!(loot["pools"][0]["entries"][0]["name"], "ayub:ruby");
        assert_eq!(loot["pools"][0]["conditions"][0]["chance"], 0.5);
        let sr = spawn_rules_json("ayub", &e);
        assert_eq!(sr["minecraft:spawn_rules"]["description"]["population_control"], "monster");
        assert_eq!(sr["minecraft:spawn_rules"]["conditions"][0]["minecraft:biome_filter"][0]["any_of"].as_array().unwrap().len(), 2);
        let g = entity_geometry_json("ayub", &e);
        assert_eq!(g["minecraft:geometry"][0]["bones"].as_array().unwrap().len(), 6);
        assert_eq!(entity_client_json("ayub", &e)["minecraft:client_entity"]["description"]["geometry"]["default"], "geometry.ayub_ruby_golem");
        e.model = "custom".into();
        e.geometry = "geometry.my_dragon".into();
        e.animate = false;
        let cl = entity_client_json("ayub", &e);
        assert_eq!(cl["minecraft:client_entity"]["description"]["geometry"]["default"], "geometry.my_dragon");
        assert!(cl["minecraft:client_entity"]["description"]["animations"].is_null());

        let bl = BlockDef {
            id: "ruby_block".into(),
            display_name: "Ruby Block".into(),
            light: 7,
            top_bottom: true,
            drops: "item".into(),
            drop_item: "ayub:ruby".into(),
            drop_min: 2,
            drop_max: 4,
            ..Default::default()
        };
        let j = block_json("ayub", &bl).unwrap();
        let c = &j["minecraft:block"]["components"];
        assert_eq!(c["minecraft:light_emission"], 7);
        assert_eq!(c["minecraft:material_instances"]["up"]["texture"], "ayub_ruby_block_top");
        assert_eq!(c["minecraft:loot"], "loot_tables/blocks/ruby_block.json");
        assert_eq!(block_loot_json(&bl).unwrap()["pools"][0]["entries"][0]["functions"][0]["count"]["max"], 4);
        assert_eq!(bl.texture_keys("ayub").len(), 3);
    }

    #[test]
    fn reads_blockbench_geometry() {
        let text = r#"{"format_version":"1.12.0","minecraft:geometry":[{"description":{"identifier":"geometry.dragon","texture_width":128,"texture_height":64},"bones":[{"name":"body"},{"name":"leg0"}]}]}"#;
        let (id, bones, size) = read_geometry(text).unwrap();
        assert_eq!(id, "geometry.dragon");
        assert_eq!(bones, vec!["body", "leg0"]);
        assert_eq!(size, [128, 64]);
        assert!(read_geometry("{}").is_err());
    }
}
