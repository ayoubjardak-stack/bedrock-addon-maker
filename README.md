# Fire Maker

Fire Maker (before 0.7.0: Addon Maker) is a Windows desktop app for making Minecraft Bedrock add-ons, written in Rust with [egui](https://github.com/emilk/egui).

The main screen follows a phone add-on maker layout, made for a wide PC window: tabs in a sidebar, a search bar, quick buttons for Item, Block, Entity, Recipe and Folder, and a details panel for the add-on you pick.

## What it does

- **Create new addon** makes a behavior pack and a resource pack with linked `manifest.json` files, pack icons and texts.
- **Editors** for each part, with the settings on the left and a texture painter and live JSON preview on the right:
  - **Items:** creative tab, stack size, held like a tool, enchanted shine, off hand, durability, attack damage, melee weapon, faster mining with a tier, smash or lunge ability, enchantments, repair item, armor slot and points, shooting like a bow or crossbow, throwing, cooldown, food or drink and what it leaves behind, fuel.
  - **Blocks:** break time, blast resistance, glow, light blocking, slipperiness, sound, solid / see-through / glass-like, separate top and bottom textures, catches fire, map colour, drops itself / an item / nothing (loot table).
  - **Entities:** health, speed, hit box, size, knockback resistance, fire immunity, attacks with targets, spawn egg colours, drops (loot table), natural spawning with biomes, group size and weight (spawn rules), the built-in four-legged model, starter 3D models (car, plane, helicopter, boat, train, rocket, robot, dragon, dinosaur and house), or an imported Blockbench `.geo.json`.
  - **Recipes:** shaped crafting, any-order crafting, furnace. Pick ids from your own items and blocks or common Minecraft ones.
  - **Extra components:** any Bedrock component as JSON, for things the forms don't cover.
- **Creator screen** shows the items, blocks, mobs and recipes of the add-on you're working on, as picture tiles (right-click a tile to delete it). Switch add-ons with the drop-down. **Create new addon** makes one straight away and opens Select item; you type the add-on's name when you press **Export**. The list of all add-ons and folders is on the Manage screen.
- **Your pictures:** every png you import (Import png, or drop it on the window) is kept in the workspace's `library` folder and shown first in the texture library. Right-click one to remove it.
- **Minecraft's own pictures:** the app looks for Minecraft Bedrock on your PC (like `C:\XboxGames\Minecraft for Windows`) and reads the item pictures from the game's own files, for the item pickers and the texture library. Pick the folder in Settings > Minecraft pictures if it is elsewhere. Nothing of Minecraft is part of the app; without the game, the app shows its drawn icons.
- **Minecraft interface icons:** sidebar and button icons use Minecraft item textures from the local game files or a resource pack folder you choose in Settings. To use the Mojang sample textures, choose the extracted `resource_pack` folder from the `bedrock-samples` repository. If the pack is unavailable, Fire Maker falls back to its original drawn icons. Mojang textures are read locally and are not bundled with Fire Maker.
- **3D model workshop:** the Select item screen has a 3D Models category with vehicle, transport, robot and creature starters. These are geometry and texture starters; they do not automatically add driving, flying or other gameplay behaviour.
- **Your model templates:** use **Add my model template** in Select item to import a Bedrock `.geo.json` file and optionally its PNG texture. Fire Maker saves them in the workspace's `model_templates` folder so they can be reused across add-ons.
- **Embedded Blockbench:** select a custom entity, open its **3D Preview** tab and press **Edit in Blockbench**. Fire Maker embeds the official Blockbench web app in its own window and loads the current geometry. After exporting a Bedrock geometry file from Blockbench, use **Import updated model** to replace the entity's geometry and optionally its texture without closing Fire Maker. An internet connection and a working system webview are required. Windows uses WebView2; macOS uses WKWebView. The default build does not include the large optional Chromium backend for Linux, so embedded Blockbench is not available there.
- **Item pickers** (crafting grid, recipes, drops, repair item and so on) show a grid of item pictures, with the name when you point at one, and a search box.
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
- **Manage** (versions, settings, test, check, export), **Addons** (your exports), **Showcase** (a shareable description you can copy or save as `showcase.md`), **Settings** (workspace folder, Minecraft folder, author name, colour theme with blue as default, AI helper, MCP, updates).

Files the app makes from a form are made again each time you save that form. Shared files (manifests, lang file, texture lists, `blocks.json`) are merged: your own entries in them are kept. Press **Edit as files** in an editor to stop using the form for a part and edit its files by hand.

## AI

### Make with AI (in the app)

Press **Make with AI** on the Creator screen and describe what you want, like "a fire sword that sets mobs on fire, made from blaze rods". The AI works in the add-on you have open, or makes a new one, and you see its changes as steps.

The agent can inspect the actual BP/RP files, read existing scripts and JSON, create or update pack files, and work with custom scripts, loot tables, spawn rules, models, animations, render controllers, attachables, functions and language resources. It uses the visual item/block/entity/recipe tools for standard parts and the file tools for custom Bedrock content. Before overwriting a file, it creates a timestamped backup inside that add-on's `.firemaker-agent-backups` folder. It runs the add-on checker at the end and reports remaining issues.

In **Settings > AI helper > Agent permissions**, public GitHub research can be enabled as a read-only capability. The agent can search public repositories, inspect repository file trees and read source files; it does not access private repositories, push commits, create pull requests, or run GitHub Actions. Deleting parts, exporting add-ons and installing into Minecraft are separate opt-in permissions.

In **Settings > AI helper**, pick a provider, add its API key and choose a model, then press **Test**:

- **Claude** (default, model `claude-opus-5-6`; Sonnet 5.6, Haiku 5.5 and Fable 5.2 can be picked) through Anthropic's official Rust SDK.
- **OpenAI, Gemini, OpenRouter, Groq, Mistral, DeepSeek, xAI**, **Ollama** on your PC, or any other OpenAI-compatible address, through their chat API. **Load models** lists the provider's models. The model has to support tools (function calling).

Keys are kept on your PC only, as plain text in the app's `config.json`, and each key is only sent to its own provider. Each request costs a little on that account. For Claude, if the key field is empty, the app uses `ANTHROPIC_API_KEY` or a login saved with the `ant` CLI:

```
ant auth login   # or set ANTHROPIC_API_KEY, ant CLI: https://platform.claude.com/docs/en/cli-sdks-libraries/cli/quickstart
```

Claude requests (except Haiku) turn on Claude's server-side fallback (`fallbacks: "default"`), so if Claude declines a request, another model can answer it.

### MCP server (for Claude Desktop and other AI apps)

`fire-maker --mcp` runs the app as an MCP server over stdin and stdout, on the same workspace folder. Add it to Claude Desktop's `claude_desktop_config.json` (Settings > AI apps in the app shows this with the right path):

```json
{
  "mcpServers": {
    "fire-maker": {
      "command": "C:\\path\\to\\fire-maker.exe",
      "args": ["--mcp"]
    }
  }
}
```

Tools: `list_addons`, `list_templates`, `create_addon`, `get_part`, `add_item`, `add_block`, `add_entity`, `add_recipe`, `edit_part`, `delete_part`, `set_texture`, `add_tick_function`, `set_pack`, `list_pack_files`, `read_pack_file`, `write_pack_file`, `github_search_repositories`, `github_list_repo_tree`, `github_read_repo_file`, `check_addon`, `export_addon`, `install_addon`. GitHub tools read public content only. The in-app agent's available tools are filtered by the permissions in Settings; the standalone MCP server retains its full tool list. When the app is open, it shows the AI's changes by itself.

### Skill

`skill/bedrock-addon-maker/SKILL.md` tells an AI how to use these tools well: the order to call them, the templates and materials, and setting examples. Add it to Claude as a skill.

Your work is saved in `Documents\Bedrock Addon Maker` (change it in Settings, or set `ADDON_MAKER_HOME`).

## Install on Windows

Download `FireMakerSetup-<version>.exe` from the newest release and run it. It installs for your Windows user only (no admin needed) into `%LOCALAPPDATA%\Programs\Fire Maker`, adds a Start menu shortcut and, if you leave it ticked, a desktop shortcut. Uninstall it from Windows' Installed apps. Your add-ons stay in `Documents\Bedrock Addon Maker`.

Windows may warn that the installer is from an unknown publisher, because it isn't signed: choose **More info**, then **Run anyway**. `fire-maker.exe` on its own also runs without installing.

## Updates

When the app starts, it reads the newest release of this repo on GitHub. If that release has a higher version, a bar at the top offers **Update and restart**: the app downloads `fire-maker.exe` from the release, checks it (it must be a Windows program, and its SHA-256 must match the one GitHub reports), puts it in place of the running exe and restarts. Settings > Updates has **Check for updates**, a switch to stop checking at start, and an optional GitHub token, needed only while the repo is private.

To publish a version:

1. Raise `version` in `Cargo.toml` and run `installer/build.sh`. It makes `dist/fire-maker.exe` and `dist/FireMakerSetup-<version>.exe`.
2. On github.com, make a release with the tag `v<version>` (like `v0.7.0`) and attach both files. The updater needs the file named exactly `fire-maker.exe`.

## Build the installer

`installer/build.sh` builds the Windows exe and the installer with [NSIS](https://nsis.sourceforge.io) (`sudo apt install nsis`, plus the mingw tools below). The installer script is `installer/fire-maker.nsi`, and the icon is `assets/icon.ico`.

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
- `src/ai.rs`: Make with AI, which calls Claude or another provider with the MCP tools
- `src/update.rs`: the auto updater
- `installer/`: the NSIS installer script and build script

## License

MIT. See [LICENSE](LICENSE).

Not an official Minecraft product. Not approved by or connected to Mojang or Microsoft.
