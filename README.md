# RuBlend

A lightweight, offline 3D scene editor and animator for Android, with a built-in **MCP server** so an AI assistant can build scenes on your phone.

[![release](https://github.com/NexVior-arch/RuBlend/actions/workflows/release.yml/badge.svg)](https://github.com/NexVior-arch/RuBlend/actions/workflows/release.yml)
![license](https://img.shields.io/badge/license-MIT-blue)

**[Download the latest APK](https://github.com/NexVior-arch/RuBlend/releases/latest)** · Android 5.0+ · arm64-v8a and armeabi-v7a

> RuBlend is an early-stage project (v0.41). It is not affiliated with Blender or the Blender Foundation. The in-app text is partly in Indonesian.

## Preview

Rendered on a desktop build of the same Rust interface.

![Editor](docs/editor.png)

| Project dashboard | Effect studio |
|---|---|
| ![Dashboard](docs/dashboard.png) | ![Effect studio](docs/studio.png) |

## Features

- **Dashboard**: project cards with preview images; continue, rename, duplicate, delete
- **Modeling**: primitives, edit mode (faces, edges, vertices: drag, extrude, inset, scale, subdivide, delete, loop cut, merge, fill), array and mirror, groups
- **Library**: 260+ CC0 models and 48 photo textures ([ASSETS.md](ASSETS.md))
- **Materials**: presets, roughness, metallic, tiling, saved materials
- **Animation**: keyframes with smooth ease curves, auto-key, timeline and playback
- **Rigging**: up to 2,000 bones, humanoid preset, rigid binding and automatic smooth skinning; the AI can build and pose skeletons through MCP
- **Viewport**: solid by default, textured on demand, wireframe, sun light, camera
- **Files**: import OBJ (parts stay separate), GLB and `.m3d`; export `.m3d`, GLB (with textures), OBJ, Blender script and PNG
- **Effect studio** and a built-in **MCP server**

## Solid and textured viewport

The viewport is **solid** by default to stay fast. Switch to textures with the half-filled circle button. PNG renders and GLB export include textures in either mode.

## Effect studio

A layered 2D canvas (960×540) for visual effects: brush, shapes, gradients, lightning, particles, smoke, blur, glow and noise, with blend modes. Every action is a saved step that can be replayed. MCP tools (`fx_help`, `fx_draw`, `fx_view`, `fx_undo`, `fx_clear`) let an AI draw step by step. Export as PNG.

## MCP server

Open **MCP Server**, turn it on with a project open, and add the shown URL to an MCP client that can reach it.

| Tool | Description |
|---|---|
| `batch` | Run up to 200 actions in one call; one undo, all-or-nothing |
| `list_scene` | List objects, transforms, colours and keyframes |
| `add_object` | Add a primitive |
| `list_library`, `add_asset` | Ready-made assets: tree, house, sword, character, table, lamp |
| `set_transform`, `set_material` | Edit an object |
| `list_materials`, `apply_material` | Material presets and textures |
| `create_material` | Generate a new texture (noise, stripes, checker, bricks, dots, waves) from two colours and a scale; saving is optional |
| `set_tiling`, `save_material`, `delete_material` | Tune tiling and manage saved materials |
| `set_keyframe`, `delete_keyframe` | Animate an object |
| `duplicate_object`, `delete_object`, `undo` | Manage the scene |

**Local:** leave the relay domain empty. The server listens on `http://127.0.0.1:8742/mcp/<token>`.

**Remote (Cloudflare Worker relay):**
1. Create a D1 database and run `relay/tabel.sql`.
2. Deploy `relay/worker.js` with the D1 binding named `DB`.
3. Copy the token from the app into a Worker secret named `TOKEN`.
4. Enter your Worker domain in the app and turn the server on.

The app must stay open while the AI works. **Treat the token and URL like a password.**

## Architecture

| Part | Language | Role |
|---|---|---|
| `core/` | Rust | Interface (egui), scene, edit mode, rendering, import/export, effect studio, MCP server |
| `src/` | Java | Android glue: file pickers, dialogs, relay client, migration of old projects |
| `relay/` | JavaScript / SQL | Optional Cloudflare Worker relay |
| `tools/` | Shell / Node.js | Native library build and asset packing |

The relay domain defaults to the author's (`mcp.rublend.my.id`); change it in the MCP window, or clear it to use a local server.

## Build

Requirements (Ubuntu 24.04): Rust with `rustup`, Android NDK, a JDK, and:

```bash
sudo apt-get install aapt apksigner zipalign dalvik-exchange android-sdk-platform-23
keytool -genkeypair -keystore debug.keystore -storepass android -keypass android \
  -alias key -keyalg RSA -keysize 2048 -validity 10000 -dname CN=RuBlend
export ANDROID_NDK_HOME=/path/to/ndk
bash build.sh   # output: out/RuBlend.apk
```

GitHub Actions builds every push to `main`. It expects a `KEYSTORE_B64` secret with your base64-encoded keystore (store password `android`). Try the interface on desktop with `cargo run --example desktop_ui` inside `core/`.

## Contributing

Issues and pull requests are welcome. Run `cargo test --manifest-path core/Cargo.toml` before submitting core changes.

## License

Code: [MIT](LICENSE). Bundled models and textures are CC0 from third parties; see [ASSETS.md](ASSETS.md).
