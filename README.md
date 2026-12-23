# Addon Maker for Minecraft Bedrock

A Windows desktop app for making Minecraft Bedrock add-ons, written in Rust with [egui](https://github.com/emilk/egui).

The main screen follows a phone add-on maker layout, made for a wide PC window: tabs in a sidebar, a search bar, quick buttons for Item, Block, Entity, Recipe and Folder, and a details panel for the add-on you pick.

## What it does

- **Create new addon** makes a behavior pack and a resource pack with linked `manifest.json` files, pack icons and texts.
- **Editors** for each part, with the settings on the left and a texture painter and live JSON preview on the right:
  - **Items:** creative tab, stack size, held like a tool, enchanted shine, off hand, durability, attack damage, melee weapon, faster mining with a tier, smash or lunge ability, enchantments, repair item, armor slot and points, shooting like a bow or crossbow, throwing, cooldown, food or drink and what it leaves behind, fuel.
  - **Blocks:** break time, blast resistance, glow, light blocking, slipperiness, sound, solid / see-through / glass-like, separate top and bottom textures, catches fire, map colour, drops itself / an item / nothing (loot table).
  - **Entities:** health, speed, hit box, size, knockback resistance, fire immunity, attacks with targets, spawn egg colours, drops (loot table), natural spawning with biomes, group size and weight (spawn rules), the built-in four-legged model or an imported Blockbench `.geo.json`, the game's walk and look animations.
  - **Recipes:** shaped crafting, any-order crafting, furnace. Pick ids from your own items and blocks or common Minecraft ones.
  - **Extra components:** any Bedrock component as JSON, for things the forms don't cover.
- **Creator screen** shows the items, blocks, mobs and recipes of the add-on you're working on, as picture tiles (right-click a tile to delete it). Switch add-ons with the drop-down. **Create new addon** makes one straight away and opens Select item; you type the add-on's name when you press **Export**. The list of all add-ons and folders is on the Manage screen.
- **Texture library** in the editor: 269 textures drawn in code (ingots, nuggets, gems, dust, orbs, coins, rings, keys, tools, weapons, armor in 12 materials, plus food, wands and block faces) to start a texture from.
- **Select item screen** (like the phone app): search, a category list on the left (Combat, Tools, Ranged, Throwables, Armor set, Vanilla armor, Items, Foods, Building block, Functional block, Custom mobs, Recipe, Function, Scripts) and picture tiles. A material row picks wood to netherite or your own material for tools, weapons and armor. Vanilla armor tiles make a full four-piece set at once.
- **Item editor in cards** like the phone app's Create Weapon screen: General (name, id, a copyable `/give` command, category, group), Effects on hit, Durability, Hand equipped, Tool, On use effect, Repairable items, Special attack, Block placer, Entity placer, Cooldown, Glint, Can destroy in creative, Damage, Enchantable, Armor, Shooter, Throwable, Food, Fuel, Fire resistant, Rarity, Allow off hand, Tags and Crafting (a 3x3 recipe that makes the item), each with a switch and minus/plus fields. Effects and attacks use a script that the app writes and turns on.
- **Manage screen** like the phone app: Project, Download, Test in game, problem check, new version and folder tiles, then Editors: Items, Drop item, Recipe, Block and Mob managers, Select item, Scripts, Tick functions, Files and Showcase.
- **New item templates:** sword, mace, spear, trident, dagger, battle axe, pickaxe, axe, shovel, hoe, paxel, shears, bow, crossbow, throwing item, helmet, chestplate, leggings, boots, food, bowl meal, drink, material, fuel and a blank item. Tools, weapons and armor come in wooden/stone/iron/golden/diamond/netherite (or leather/chainmail for armor) or your own material. Each fills in durability, damage, mining speed and tier, enchantments, repair item, armor points, ammo and so on, plus a drawn starting texture. Armor also gets the worn texture and the attachable that shows it on the player. The mace's smash attack and the spear's lunge are made with a script (`scripts/addon_maker_items.js`), and the app turns scripts on for them.
- **Texture painter:** pencil, eraser, fill, colour picker, palette, mirror, grid, undo and redo (Ctrl+Z / Ctrl+Y), png import, 16 / 32 / 64 pixel sizes, a guide for the entity skin layout.
- **Files view:** every file in both packs with a code editor that colours JSON, JavaScript and `.mcfunction`, JSON checking and tidying, new files from templates, the painter for any png.
- **Scripts:** turn on the Script API in Pack settings; the app adds the script module and a starter `scripts/main.js`.
- **Tick Json:** functions that run every game tick (`BP/functions/tick.json`).
- **Import** an existing `.mcaddon`, `.mcpack`, `.zip` or pack folder (button, or drop it on the window). Files are kept as they are; the manifests' uuids, version and script settings are read.
- **Test in game:** copies both packs into Minecraft's `development_behavior_packs` and `development_resource_packs`, replacing only the earlier copy of the same pack.
- **Check:** finds broken JSON, missing textures, missing function or script files, and recipes or drops that use ids the add-on doesn't have.
- **Export** zips both packs into a `.mcaddon`. Open it and Minecraft imports it.
- **Manage** (versions, settings, test, check, export), **Addons** (your exports), **Showcase** (a shareable description you can copy or save as `showcase.md`), **Settings** (workspace folder, Minecraft folder, author name).

Files the app makes from a form are made again each time you save that form. Shared files (manifests, lang file, texture lists, `blocks.json`) are merged: your own entries in them are kept. Press **Edit as files** in an editor to stop using the form for a part and edit its files by hand.

## AI

### Make with AI (in the app)

Press **Make with AI** on the Creator screen and describe what you want, like "a fire sword that sets mobs on fire, made from blaze rods". Claude (model `claude-opus-5-6`) makes it with the same tools the MCP server has, and you see each step as it happens. It works in the add-on you have open, or makes a new one.

It needs a Claude API key. Put it in **Settings > AI helper**. The key is kept as plain text in the app's `config.json`. Each request costs a little on your Claude account. If the key field is empty, the app uses `ANTHROPIC_API_KEY` or a login saved with the `ant` CLI:

```
ant auth login   # or set ANTHROPIC_API_KEY, ant CLI: https://platform.claude.com/docs/en/cli-sdks-libraries/cli/quickstart
```

The requests turn on Claude's server-side fallback (`fallbacks: "default"`), so if Claude declines a request, another model can answer it.

### MCP server (for Claude Desktop and other AI apps)

`addon-maker --mcp` runs the app as an MCP server over stdin and stdout, on the same workspace folder. Add it to Claude Desktop's `claude_desktop_config.json` (Settings > AI apps in the app shows this with the right path):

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

Tools: `list_addons`, `list_templates`, `create_addon`, `get_part`, `add_item`, `add_block`, `add_entity`, `add_recipe`, `edit_part`, `delete_part`, `set_texture`, `add_tick_function`, `set_pack`, `check_addon`, `export_addon`, `install_addon`. When the app is open, it shows the AI's changes by itself.

### Skill

`skill/bedrock-addon-maker/SKILL.md` tells an AI how to use these tools well: the order to call them, the templates and materials, and setting examples. Add it to Claude as a skill.

Your work is saved in `Documents\Bedrock Addon Maker` (change it in Settings, or set `ADDON_MAKER_HOME`).

## Run on Windows

Download `addon-maker.exe` and double-click it. Windows may warn that the app is from an unknown publisher, because it isn't signed: choose **More info**, then **Run anyway**.

## Build it yourself

You need [Rust](https://rustup.rs).

```
cargo run --release
```

To build the Windows exe from Linux:

```
rustup target add x86_64-pc-windows-gnu
sudo apt install gcc-mingw-w64-x86-64
cargo build --release --target x86_64-pc-windows-gnu
```

## Tests

```
cargo test
```

The tests make add-ons in a temporary folder, run the MCP tools, drive Make with AI with scripted Claude replies (no key needed), and check the manifests, every part's JSON, renaming parts, keeping files the app didn't make, scripts, loot tables, spawn rules, import of exported and hand-made packs, installing, the checker and the painter.

## Layout of the code

- `src/project.rs`: add-ons on disk, generating and merging files, export
- `src/content.rs`: JSON for items, blocks, entities, loot tables, spawn rules and recipes
- `src/import.rs`: opening .mcaddon / .mcpack / folders
- `src/install.rs`: copying packs into Minecraft's development folders
- `src/check.rs`: the problem checker
- `src/picker.rs`: the Select item screen's categories, presets and drawn pictures
- `src/templates.rs`: the New item templates, their stats and drawn textures
- `src/editor.rs`: part editors and pack settings
- `src/painter.rs`: the pixel painter
- `src/files.rs`: the Files view
- `src/art.rs`: pixel art made in code (grass block, icons, placeholders)
- `src/widgets.rs`: colours, icons, buttons, code colouring, background pattern
- `src/app.rs`: the window, tabs, details panel and dialogs
- `src/mcp.rs`: the MCP server and its tools
- `src/ai.rs`: Make with AI, which calls Claude with the MCP tools

Not an official Minecraft product. Not approved by or connected to Mojang or Microsoft.
