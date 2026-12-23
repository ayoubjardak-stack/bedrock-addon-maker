---
name: bedrock-addon-maker
description: Make Minecraft Bedrock add-ons (items, weapons, tools, armor, food, blocks, mobs, recipes, tick functions) with Ayub's Addon Maker app through its MCP server. Use when asked to create or change a Bedrock add-on, mod or item and the addon-maker MCP tools are available.
---

# Making Bedrock add-ons with Addon Maker

Addon Maker is a Windows app for making Minecraft Bedrock add-ons. Run `addon-maker.exe --mcp` and it works as an MCP server over stdin and stdout. It uses the same workspace folder as the app (by default `Documents\Bedrock Addon Maker`), so anything you make shows up in the app too.

## Set up (once)

In the app, Settings > AI apps (MCP) shows this config with the right path and a Copy button. In Claude Desktop's `claude_desktop_config.json`, add:

```json
{
  "mcpServers": {
    "addon-maker": {
      "command": "C:\\path\\to\\addon-maker.exe",
      "args": ["--mcp"]
    }
  }
}
```

## How to work

1. Call `list_addons`. If the add-on doesn't exist yet, call `create_addon` with a short name. The namespace is the prefix of every id, like `ruby` in `ruby:sword`. It can't change once the add-on has parts, so set it at creation if the person cares.
2. Call `list_templates` once. It lists item templates and their materials, block looks, mob kinds, effects, item groups, every item field, and the texture library names.
3. Add parts:
   - `add_item` with a `template` (sword, mace, spear, trident, dagger, battle_axe, pickaxe, axe, shovel, hoe, paxel, shears, bow, crossbow, throwable, helmet, chestplate, leggings, boots, food, meal, drink, material, fuel, blank) and a `tier`. Tool tiers are wood, stone, iron, gold, diamond, netherite and custom. Armor tiers are leather, chain, iron, gold, diamond, netherite and custom. The template fills in damage, durability, mining, enchanting, repair and armor points, and draws a texture.
   - For a gem, ingot, coin and the like, use template `material` with `settings: {"template": "gem"}`. Other drawings are nugget, dust, orb, ring, key, stick, wand, bread, carrot and steak.
   - Change any field with `settings`, for example `{"damage": 9, "glint": true, "hit_effect": "poison", "hit_seconds": 5, "rarity": "epic", "fire_resistant": true}`. To make the item craftable, use `{"craft": true, "craft_count": 1, "craft_grid": ["", "minecraft:diamond", "", "", "minecraft:diamond", "", "", "minecraft:stick", ""]}`.
   - `add_block` with a `look`: block, log, glass, leaves, ice, ore or glowing. For example, ores use `settings: {"drop_item": "ruby:ruby", "drop_min": 1, "drop_max": 2}`.
   - `add_entity` with `kind` animal or monster. Settings include health, speed, damage, egg_base, egg_spots, drops and spawn.
   - `add_recipe` takes `kind` (shaped, shapeless or furnace), a 9-slot `grid` and a `result`. Ids without a prefix are Minecraft's, so `iron_ingot` means `minecraft:iron_ingot`.
4. Use `set_texture` to set a texture from the library (for example "Ruby sword" or "Diamond gem") or from a png in base64. Armor also has a `Worn` texture.
5. Use `get_part` to see a part's fields, and `edit_part` to change them. Use `delete_part` to remove a part, but only when the person asked for it.
6. Finish with `check_addon` and fix any errors. Then `export_addon` makes the `.mcaddon` file and returns its path. `install_addon` copies the packs into Minecraft's development packs on this computer, for testing.

## Good to know

- Mace smash, spear lunge and the hit and use effects work through a script. The app turns scripts on for the add-on by itself.
- Items and blocks share one set of ids in an add-on. If an id is taken, the next free one is used, like `ruby_2`.
- Tell the person the `/give @s namespace:id` command that `add_item` returns, so they can get the item in game.
- Nothing has been tested inside Minecraft by the app's author yet. If something doesn't work in game, say so plainly and suggest checking the content log in Minecraft's settings.
