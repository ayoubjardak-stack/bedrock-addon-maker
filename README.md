# Addon Maker for Minecraft Bedrock

A Windows desktop app for making Minecraft Bedrock add-ons, written in Rust with [egui](https://github.com/emilk/egui).

The main screen follows a phone add-on maker layout, made for a wide PC window: tabs in a sidebar, a search bar, quick buttons for Item, Block, Entity, Recipe and Folder, and a details panel for the add-on you pick.

## What it does

- **Create new addon** makes a behavior pack and a resource pack with valid, linked `manifest.json` files, pack icons and texts.
- **Item**: custom items with a name, stack size and creative tab, plus a placeholder texture.
- **Block**: custom blocks with break time, glow level, sound and a placeholder texture.
- **Entity**: a four-legged mob with health, speed, optional attacks, a spawn egg, a model and a texture in the egg colours. It walks with the game's own walk animation.
- **Recipe**: shaped crafting, any-order crafting, or furnace recipes.
- **Tick Json**: functions that run every game tick (`BP/functions/tick.json`).
- **Folders** to group add-ons, search, sort, grid or list view.
- **Export** zips both packs into a `.mcaddon`. Open it and Minecraft imports it.
- **Manage** raises versions, renames, opens or deletes add-ons. **Addons** lists your exports.

Placeholder textures are made in code. Replace the png files in the resource pack with your own art; the app never overwrites a texture that already exists.

Your work is saved in `Documents\Bedrock Addon Maker` (set `ADDON_MAKER_HOME` to use another folder).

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

The tests create add-ons in a temporary folder and check the manifests, items, blocks, entities, recipes, tick functions and the exported `.mcaddon`.

## Layout of the code

- `src/project.rs`: add-ons on disk, generating files, export
- `src/content.rs`: JSON for blocks, entities and recipes
- `src/art.rs`: pixel art made in code (grass block, icons, placeholders)
- `src/widgets.rs`: colours, icons, buttons, background pattern
- `src/app.rs`: the window, tabs, details panel and dialogs
