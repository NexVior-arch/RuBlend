# RuBlend

A lightweight, offline 3D scene editor and animator for Android, with a built-in **MCP server** so an AI assistant can build scenes on your phone.

[![release](https://github.com/NexVior-arch/RuBlend/actions/workflows/release.yml/badge.svg)](https://github.com/NexVior-arch/RuBlend/actions/workflows/release.yml)
![license](https://img.shields.io/badge/license-MIT-blue)

**[Download the latest APK](https://github.com/NexVior-arch/RuBlend/releases/latest)** · Android 5.0+ · arm64-v8a and armeabi-v7a

> RuBlend is an early-stage project (v0.39). It is not affiliated with Blender or the Blender Foundation. Parts of the interface are design previews, clearly marked below. The in-app text is partly in Indonesian.

## Preview

Rendered on a desktop browser from the app's UI source, not captured on a phone.

![3D editor](docs/landscape_3d_editor.png)

### Materials and textures

Rendered by the editor running on the Rust core.

![Materials](docs/materials.png)

| Home | MCP server |
|---|---|
| ![Home](docs/home_dashboard.png) | ![MCP](docs/mcp_server_settings.png) |

| Edit mode (preview) | Sculpt mode (preview) |
|---|---|
| ![Edit](docs/edit_mode.png) | ![Sculpt](docs/sculpt_mode.png) |

| UV editor (preview) | Texture paint (preview) | Rigging (preview) |
|---|---|---|
| ![UV](docs/split_screen_uv_editor.png) | ![Paint](docs/texture_paint_editor.png) | ![Rig](docs/rigging_weight_paint.png) |

## Features

### Working
- **Projects**: create, rename, delete, import and export `.m3d` files
- **Primitives**: cube, sphere, cylinder, cone, torus, plane
- **3D library**: 260+ CC0 models by Quaternius and Kenney (furniture, nature, vehicles, buildings, food, weapons, characters)
- **Transform**: move, rotate and scale by touch; orbit and pinch to zoom
- **Outliner**: select and hide objects; duplicate and delete
- **Materials**: photo textures from ambientCG (CC0) and plain metals and plastics, with roughness, metallic and tiling controls
- **Custom textures**: the AI can generate procedural patterns through MCP
- **Animation**: keyframes, timeline scrubbing, playback at 24 fps
- **Undo / redo**
- **Edit mode** (Object menu, then Edit mesh): drag faces, edges and vertices with a finger, multi-select, X/Y/Z axis lock, extrude, inset, scale, subdivide, delete, loop cut, merge and fill
- **Modifiers**: array and mirror along X
- **OBJ and GLB import** (geometry only, up to 5,000 faces; compressed GLB is not supported)
- **GPU viewport** (WebGL): smooth shading, roughness and metallic, mipmapped textures; geometry comes from Rust, with a 2D canvas fallback
- **Typed transform values**, groups (move, scale, duplicate, delete)
- **Sun light and camera**
- **Export**: `.m3d`, OBJ, Blender Python script, PNG render
- **MCP server**: local or through your own Cloudflare relay

### Classic native editor
Long-press the logo and choose *OK* to open the OpenGL ES 2 editor. It adds sun and camera objects, groups, templates, and export to `.obj`, a Blender Python script, or a `.blend` build script for Colab.

### Design previews (not functional yet)
Edit mode, sculpt mode, UV editor, texture paint and rigging screens.

## Native UI

The app starts in an egui interface written in Rust: a project dashboard with preview cards, and an editor with viewport, edit mode, outliner, transform, materials, modifiers, library, timeline, import/export and MCP. The previous HTML editor is still available from the dashboard. Projects from earlier versions are copied over with **Ambil project lama**. Try it on desktop with `cargo run --example desktop_ui` inside `core/` (Android dialogs are not available there).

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
| `core/` | Rust | Scene model, `.m3d` format, undo/redo, asset library, materials and textures, MCP server, preview and OBJ rendering; called through JNI |
| `src/` | Java | Android activities, relay client, native OpenGL editor |
| `design/` | HTML / JavaScript | Interface shown in a WebView |
| `relay/` | JavaScript / SQL | Optional Cloudflare Worker relay |
| `tools/` | Node.js / shell | Asset and native library build |

The native editor keeps its own scene in Java and does not use the Rust core.

## Build

Requirements (Ubuntu 24.04): Node.js, Rust with `rustup`, Android NDK, a JDK, and:

```bash
sudo apt-get install aapt apksigner zipalign dalvik-exchange android-sdk-platform-23
keytool -genkeypair -keystore debug.keystore -storepass android -keypass android \
  -alias key -keyalg RSA -keysize 2048 -validity 10000 -dname CN=RuBlend
export ANDROID_NDK_HOME=/path/to/ndk
bash build.sh   # output: out/RuBlend.apk
```

GitHub Actions builds every push to `main` and publishes the APK to Releases. It expects a `KEYSTORE_B64` secret containing your base64-encoded keystore (store password `android`).

## Contributing

Issues and pull requests are welcome. Run `cargo test --manifest-path core/Cargo.toml` before submitting core changes.

## License

Code: [MIT](LICENSE). Bundled models and textures are CC0 from third parties; see [ASSETS.md](ASSETS.md).
