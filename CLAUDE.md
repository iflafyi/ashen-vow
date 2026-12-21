# Ashen Vow — project notes

Original low-poly 3D dark-fantasy action game (soulslike genre) for phones.
Rust + macroquad 0.4, compiled to WebAssembly; all 3D models made in Blender.

Live build: the claude.ai artifact "Ashen Vow" (slug 0793467c-767f-4390-a8d8-c0d65c783f06).
Republish it from `web/` with publish_files (index.html, game.wasm, mq_js_bundle.js, sapp_jsutils.js, quad-storage.js).

## Build
- `./build.sh` → builds `wasm32-unknown-unknown` release and copies to `web/game.wasm`.
- `.cargo/config.toml` passes `--import-undefined` (needed for quad-storage JS imports).
- Native test build: `cargo build --release` (window, keyboard: WASD, arrows = look (first person), J attack, I heavy, K roll, L flask, Q lock, E rest, Esc pause, V (in pause) = toggle view; 8 = jump to boss gate, 9 = skip area). Mouse: drag on the right half (or right button) to look.
- Test in headless Chromium: serve `web/` (python3 -m http.server) and use Playwright with `--use-angle=swiftshader`.

## Models (Blender 4.0)
- `blender -b --python blender/make_models.py -- assets` regenerates all OBJ+MTL in `assets/`.
- `blender/render_title.py` → `assets/title.png` (then `blender/quantize_title.py` to shrink it); `blender/render_preview.py` → grid preview.
- Conventions: +Z up, front = +Y in Blender (exports -Z forward, Y up), 1 unit = 1 m, origin at feet.
  Characters keep separate objects `body, head, arm_l, arm_r, leg_l, leg_r` (+ `weapon`), posed by the game around the bbox top (limbs) / bottom (head).
  Materials named `ember`, `eye`, `glow*` render unlit (emissive). Sword blade runs along -Z from the grip.

## Code map (src/)
- `main.rs` — loop, camera, input (touch positions divided by `screen_dpi_scale()`!), poses/animation, dynamic draw, HUD, menus.
- `game.rs` — simulation: player actions, foes AI (husk, archer, brute), bosses (Warden, Abbot, King, 2 phases), projectiles, hazards, progression.
- `level.rs` — 3 ASCII maps (legend in file), collision (`push_out`), baking static geometry into chunk meshes.
- `gfx.rs` — custom GLSL material: sun + up to 10 point lights, fog, lava pulse, wall cut-away near player (flag in normal.w).
- `model.rs` — OBJ/MTL loader with named parts and `Pose`.
- `audio.rs` — synthesised SFX/music. `save.rs` — localStorage save (key `ashen_vow_save_v1`).

## First-person view (default)
- `fp` flag in `main.rs` (pause menu toggles first person / top-down, stored in localStorage key `ashen_vow_view`).
- Camera: eye `EYE`=50 units, yaw 0 looks along -Z; `yaw_dir`/`dir_yaw` convert. Head bob from `p.walk`, roll dips, death falls/tilts.
- Movement is rotated by yaw in `main.rs`; `Input.aim` makes `game.rs` face the camera direction. Lock-on steers yaw/pitch.
- Touch: left half = floating stick, right half (not on a button) = look drag. On spawn/teleport the view turns to the most open line (`open_yaw`).
- View model: knight arms (`Model::emit_arms`) + sword drawn after a depth clear, posed by `fp_pose`; shader cut-away disabled by passing a far-away player position.

## Gotchas learned
- `web/index.html` must declare `var register_plugin;` before `mq_js_bundle.js` (bundled quad_net plugin assigns it in strict mode).
- Top-down camera z_near 30 / z_far 2600, otherwise floor z-fights (first person uses 3 / 2000; no z-fight seen in tests).
- Player is pushed out of foes first, walls last (else bosses shove the player into closed arena doors).

## Status / ideas for next steps
- Done: 3 areas + 3 bosses, level-up at shrines, ash drop/recover, flask shards, ember sword upgrades, saves, portrait + landscape touch UI.
- Not yet verified on a real phone; not fully play-tested end to end; audio untested in browser.
- Ideas: damage-direction indicator and sky for first person, balance pass, more enemy variety, settings (sensitivity, volume), Android APK build.
