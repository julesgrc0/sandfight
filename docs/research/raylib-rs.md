# raylib-rs for Sand Fight: verified research notes

Scope: the Rust bindings of raylib (crates `raylib` 6.0.0 and `raylib-sys` 6.0.0) on desktop and on the web (`wasm32-unknown-emscripten`), including raygui. Every statement below was read in the crate sources (`~/.cargo/registry/src/index.crates.io-*/raylib-6.0.0` and `raylib-sys-6.0.0`) or observed in experiments run on 2026-12-13 (builds plus runs in headless Chrome). What could not be verified is listed in section 12.

## 0. Key facts

- Dependency: `raylib = { version = "6.0.0", features = ["raygui", "SUPPORT_IMAGE_GENERATION"] }`, default features kept on desktop (the project's web and mobile builds list their features, section 2.4).
- Web build works with emsdk (emcc 7.0.5 tested). Required: `EMCC_CFLAGS` defined (empty is fine), the bindgen sysroot variable, and the link argument `-sUSE_GLFW=3`. Recommended: `-sALLOW_MEMORY_GROWTH=1` and `-sSTACK_SIZE=1048576`.
- Web main loop: `emscripten_set_main_loop_arg(callback, leaked_box_ptr, 0, false)`. Never loop on `window_should_close()` and never call `set_target_fps` on the web. `simulate_infinite_loop` must be `false`: `true` corrupted the app state in release builds with `panic = "unwind"`.
- Web renderer: OpenGL ES 2 over WebGL 1 with the default features, so shaders are GLSL 100 and non power of two textures have no mipmaps and no repeat wrap. The project enables `opengl_es_30` (WebGL 2) instead.
- `get_clipboard_text()` aborts the app on the web (observed, section 9). `set_clipboard_text` works.
- Web audio starts suspended and is unlocked only by a `click` or `touchend` on the page.
- `Color::DARKGRAY`, `Color::RED` and most other inherent color constants are CSS colors, not the raylib palette (section 7.11).
- The verified desktop plus web example is in section 6; it builds with the project lints (`-D unsafe_code`, clippy clean) and the project rustfmt config.

## 1. Versions and environment

| Item | Value |
|---|---|
| `raylib` crate | 6.0.0, edition 2024, rust-version 1.88, license Zlib |
| `raylib-sys` crate | 6.0.0, `links = "raylib"` |
| raylib C (vendored) | 6.0 |
| raygui (vendored, `binding/raygui.h`) | RAYGUI_VERSION "5.0-dev" (major 4, minor 5, patch 0) |
| build dependencies of raylib-sys | bindgen 0.72.1, cmake crate 0.1.58, cc 1.14.0 |
| Test machine | macOS (Darwin 27.2.0), Apple M4 |
| Toolchain | Rust 1.100.1 (project `rust-toolchain.toml`), cmake 4.5.1 |
| Web toolchain | emsdk in `~/emsdk`, emcc 7.0.5, node 24.19.0 |
| Browser | Chrome 158 headless through the Playwright MCP |

## 2. Cargo features

### 2.1 Features of the raylib crate

`default = ["raylib-sys/default"]`, `raygui`, `log` (adds `RaylibBuilder::log_to_rust()`), `serde`, `glam`, `mint`, `nightly`, `full`, `INCLUDE_EVERYTHING`, every `SUPPORT_*` flag of raylib (forwarded to raylib-sys), `USE_AUDIO`, `USE_EXTERNAL_GLFW`, `GLFW_BUILD_X11`, `GLFW_BUILD_WAYLAND`, `wayland`, `drm`, `sdl`, `legacy_rpi`, `software_renderer`, `opengl_11`, `opengl_21`, `opengl_33`, `opengl_43`, `opengl_es_20`, `opengl_es_30`, `BUILD_SHARED_LIBS`, `WITH_PIC`, `ENABLE_ASAN`, `ENABLE_MSAN`, `ENABLE_UBSAN`, `min_size_rel`, `release_with_debug_info`, `nobindgen`, `nobuild`.

### 2.2 Default features of raylib-sys

`GLFW_BUILD_X11`, `USE_AUDIO`, modules `SUPPORT_MODULE_RSHAPES`, `SUPPORT_MODULE_RTEXTURES`, `SUPPORT_MODULE_RTEXT`, `SUPPORT_MODULE_RMODELS`, `SUPPORT_MODULE_RAUDIO`, and `SUPPORT_CAMERA_SYSTEM`, `SUPPORT_GESTURES_SYSTEM`, `SUPPORT_RPRAND_GENERATOR`, `SUPPORT_MOUSE_GESTURES`, `SUPPORT_SSH_KEYBOARD_RPI`, `SUPPORT_WINMM_HIGHRES_TIMER`, `SUPPORT_SCREEN_CAPTURE`, `SUPPORT_COMPRESSION_API`, `SUPPORT_AUTOMATION_EVENTS`, `SUPPORT_CLIPBOARD_IMAGE`, `SUPPORT_QUADS_DRAW_MODE`, file formats PNG, GIF, QOI, DDS, TTF, FNT, OBJ, MTL, IQM, GLTF, VOX, M3D, WAV, OGG, MP3, QOA, XM, MOD (`SUPPORT_FILEFORMAT_*`), `SUPPORT_IMAGE_EXPORT`, `SUPPORT_IMAGE_GENERATION`, `SUPPORT_MESH_GENERATION`, `SUPPORT_TRACELOG`.

### 2.3 Rust API hidden behind raylib crate features

The raylib-sys defaults switch on the C code, but some Rust methods also need the raylib crate feature of the same name (they are behind `#[cfg(feature = ...)]` in `raylib-6.0.0/src`):

- `SUPPORT_IMAGE_GENERATION`: `Image::gen_image_color`, `gen_image_perlin_noise`, `gen_image_gradient_radial`, `gen_image_gradient_linear`, `gen_image_gradient_square`, `gen_image_checked`, `gen_image_text`, `gen_image_white_noise`, `gen_image_cellular`. Without the feature: error E0599 "no function or associated item named gen_image_color".
- `SUPPORT_CUSTOM_FRAME_CONTROL`: `swap_screen_buffer(&self)`, `poll_input_events(&self)`, `wait_time(&self, seconds: f64)`. The feature is forwarded to raylib-sys, and then the C `EndDrawing` no longer swaps buffers, waits or polls input (rcore.c `#if !SUPPORT_CUSTOM_FRAME_CONTROL`). Do not enable it unless the frame is driven by hand.
- `SUPPORT_FILEFORMAT_PNG`: only gates a unit test.

### 2.4 Recommended dependency line

The workspace declares `raylib = { version = "6.0.0", default-features = false }` and `crates/sf-app/Cargo.toml` picks the features per target. Native desktop keeps the defaults:

```toml
raylib = { workspace = true, features = ["default", "raygui", "SUPPORT_IMAGE_GENERATION"] }
```

The web and the mobile targets list only the C modules and file formats the game calls (`opengl_es_30` plus the `SUPPORT_*` modules), which is what trims the wasm. Optional: sf-app already depends on `log`; the raylib `log` feature plus `.log_to_rust()` on the builder routes raylib's TraceLog into it (not tested).

## 3. Native build (desktop)

- Needs cmake, a C compiler and libclang (bindgen) on the machine. On macOS the Xcode Command Line Tools provide clang and libclang. The first build compiles raylib C through CMake: about 12 s on the M4 (dev and release alike).
- The C build type follows the build script: `Debug` when the build script has `debug_assertions` (dev), `Release` otherwise; the features `release_with_debug_info` and `min_size_rel` force `RelWithDebInfo` and `MinSizeRel`.
- Libraries linked by `build.rs` besides the static `raylib`: macOS frameworks OpenGL, Cocoa, IOKit, CoreFoundation, CoreVideo; Windows winmm, gdi32, user32, shell32; Linux X11 by default (with feature `wayland`: wayland-client and a system glfw).
- `RaylibBuilder::build()` panics with "Attempting to create window failed!" when no display is available. In the agent sandbox GLFW printed "Failed to determine Monitor to center Window" and "SYSTEM: Failed to initialize platform". Unit tests and CI must not open a window: keep simulation and game logic in crates that do not depend on raylib.
- HiDPI on macOS (`rcore_desktop_glfw.c`): with `.highdpi()` (FLAG_WINDOW_HIGHDPI) raylib sets GLFW_SCALE_TO_MONITOR and, on Apple, GLFW_SCALE_FRAMEBUFFER, makes the render size the screen size times `get_window_scale_dpi()` and applies the matching screen scale matrix: drawing code keeps screen (logical) coordinates while the framebuffer has full resolution. Without the flag both hints are off and the framebuffer has the logical size.

## 4. Web build (wasm32-unknown-emscripten)

### 4.1 Prerequisites

- emsdk installed and activated in the shell: `source ~/emsdk/emsdk_env.sh` (emcc 7.0.5 tested).
- `rustup target add wasm32-unknown-emscripten` (the project `rust-toolchain.toml` already lists the target).

### 4.2 Environment variables

- `EMCC_CFLAGS` must exist. raylib-sys `build.rs` panics on the emscripten target when it is unset ("You must have to set EMCC_CFLAGS yourself to compile for WASM"). Any value works, an empty string included, so it can live in `.cargo/config.toml`.
- bindgen must see the emscripten sysroot, otherwise it fails with "fatal error: 'math.h' file not found":

```sh
export BINDGEN_EXTRA_CLANG_ARGS_wasm32_unknown_emscripten="--sysroot=$(em-config CACHE)/sysroot"
```

`em-config CACHE` printed `~/emsdk/upstream/emscripten/cache`. The path is machine specific: `cargo xtask web` computes it from `EMSDK` or `~/emsdk` (`tools/xtask/src/web.rs`); by hand, set it in the shell.

### 4.3 .cargo/config.toml

```toml
[env]
EMCC_CFLAGS = ""

[target.wasm32-unknown-emscripten]
rustflags = [
    "-C", "link-arg=-sUSE_GLFW=3",
    "-C", "link-arg=-sALLOW_MEMORY_GROWTH=1",
    "-C", "link-arg=-sSTACK_SIZE=1048576",
]
```

- `-sUSE_GLFW=3` is required. Without it the final link fails: "wasm-ld: error: ... libraylib_sys-*.rlib(rcore.c.o): undefined symbol: glfwSetWindowSize" (then glfwCreateWindow, glfwWindowHint, ...). raylib's CMake has `target_link_options(-sUSE_GLFW=3 -sEXPORTED_RUNTIME_METHODS=ccall)` for PLATFORM=Web, but the final link is done by rustc calling emcc, so these options never reach it.
- Emscripten defaults otherwise: STACK_SIZE 64 KiB, INITIAL_HEAP 16 MiB, ALLOW_MEMORY_GROWTH false. A 64 KiB stack is small for Rust; a sand grid plus pixel buffers can outgrow 16 MiB. rustc passes `-sABORTING_MALLOC=0`, so an exhausted heap makes the Rust allocator abort the app.
- The `RUSTFLAGS` environment variable replaces `target.<triple>.rustflags` from the config entirely. A script that sets `RUSTFLAGS` silently drops `-sUSE_GLFW=3` (this is how the failure above was reproduced).
- The project `.cargo/config.toml` holds the `xtask` alias and both sections above.

### 4.4 What the build does for the web

- `build.rs` picks PLATFORM=Web when the target contains "wasm". The cmake crate wraps CMake with emcmake/emmake. raylib compiles `rcore_web.c` (the GLFW API is provided by emscripten's JS library) with GRAPHICS_API_OPENGL_ES2, which means WebGL 1.
- `build.rs` emits `rustc-link-lib=glfw` and the static raylib. The `raygui` feature compiles `binding/rgui_wrapper.c` (works on the web).
- Link line produced by rustc 1.100.1 (observed): `emcc -s EXPORTED_FUNCTIONS=["_main","_custom_trace_log_callback"] ... -l glfw --target=wasm32-unknown-emscripten -fwasm-exceptions ... -O3 -g0 <rustflags link args> -sABORTING_MALLOC=0 -sWASM_BIGINT`. The emcc warning "WASM_BIGINT is deprecated" comes from these defaults and is harmless.
- The `opengl_es_20` and `opengl_es_30` features also emit `GLESv2` and `GLdispatch` link libraries. Not tested on the web: do not enable them there.

### 4.5 Build commands

```sh
source ~/emsdk/emsdk_env.sh
export BINDGEN_EXTRA_CLANG_ARGS_wasm32_unknown_emscripten="--sysroot=$(em-config CACHE)/sysroot"
cargo build --release --target wasm32-unknown-emscripten
```

The project release profile (`lto = "thin"`, `codegen-units = 1`, `panic = "abort"`) was tested too and works. A custom profile such as the project `web` profile writes to `target/wasm32-unknown-emscripten/web/`. Clean build of the section 6 example, raylib C included: about 12 s; relink after a Rust change: about 1.5 s.

### 4.6 Produced files and sizes

`target/wasm32-unknown-emscripten/<profile>/<bin>.js`, `<bin>.wasm` and `<bin>.d`. The JS loader fetches `<bin>.wasm` next to the page. There is no `.data` file when assets are embedded with `include_bytes!`.

| Build | .js bytes | .wasm bytes |
|---|---|---|
| minimal app (clear, rectangle, text), dev | 375,860 | 5,919,401 |
| minimal app, release, opt-level 3, no LTO | 156,862 | 171,163 |
| API check app with raygui, release, opt-level "s", fat LTO | 166,830 | 493,827 |
| same, `panic = "abort"` | 165,884 | 488,998 |
| same, no LTO | 166,830 | 503,652 |
| same, dev | 389,512 | 6,997,594 |
| section 6 example, release, opt-level 3, no LTO | 167,075 | 456,242 |
| section 6 example, project profile (thin LTO, 1 CGU, abort) | 166,174 | 449,759 |

`gzip -9` of the section 6 example with the project profile: wasm 197,061 bytes, js 42,271 bytes.

### 4.7 index.html

```html
<!doctype html>
<html lang="fr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>rldoc</title>
<style>
html, body { margin: 0; height: 100%; background: #000; overflow: hidden; }
canvas#canvas { display: block; image-rendering: pixelated; }
</style>
</head>
<body>
<canvas id="canvas" oncontextmenu="event.preventDefault()" tabindex="-1"></canvas>
<script>
var Module = {
  canvas: document.getElementById('canvas'),
  print: function (text) { console.log(text); },
  printErr: function (text) { console.error(text); }
};
</script>
<script src="rldoc.js"></script>
</body>
</html>
```

- `Module.canvas` must be set before the generated script loads. rcore_web.c builds its CSS selector as `"#" + Module.canvas.id`, so the canvas needs an id.
- The window title given to `.title()` replaces `document.title` (the page title became "Sand Fight").
- `image-rendering: pixelated` keeps pixel art sharp if the browser scales the canvas.
- Rust `println!` and raylib logs arrive through `Module.print`, i.e. `console.log`.

### 4.8 Serving

From the directory holding `index.html`, `<bin>.js` and `<bin>.wasm`:

```sh
python3 -m http.server 8765 --bind 127.0.0.1
```

Every test was done over HTTP (`http://127.0.0.1:8765/`).

### 4.9 Headless check with the Playwright MCP

1. `browser_navigate` to the page, wait about 3 s.
2. `browser_console_messages` with `level: "info"`. A healthy run shows exactly: "WARNING: GL: NPOT textures extension not found, limited NPOT support (no-mipmaps, no-repeat)", "The ScriptProcessorNode is deprecated. Use AudioWorkletNode instead.", "The AudioContext was not allowed to start. It must be resumed (or created) after a user gesture on the page." and a 404 on `/favicon.ico` when the site has none. `Aborted()`, `RuntimeError` or WebGL `INVALID_OPERATION` mean a bug.
3. Two `browser_take_screenshot` calls 0.6 s apart must give different files (the frame loop runs). The MCP only writes files under the project root (allowed roots: the project and `.playwright-mcp`); move screenshots out afterwards. It also writes console logs and page snapshots into `.playwright-mcp/` at the project root, which `.gitignore` does not list: delete that folder after a session or ignore it.
4. Mouse input for raygui: synthetic events dispatched on the canvas through `browser_evaluate` work (raygui buttons react on release, so hold the button for a few frames):

```js
async () => {
  const c = document.getElementById('canvas');
  const r = c.getBoundingClientRect();
  const wait = ms => new Promise(res => setTimeout(res, ms));
  const opts = {clientX: r.left + 140, clientY: r.top + 102, bubbles: true, cancelable: true, button: 0, buttons: 1, view: window};
  c.dispatchEvent(new MouseEvent('mousemove', opts));
  await wait(150);
  c.dispatchEvent(new MouseEvent('mousedown', opts));
  await wait(150);
  c.dispatchEvent(new MouseEvent('mouseup', Object.assign({}, opts, {buttons: 0})));
  await wait(400);
  return 'clicked';
}
```

5. Synthetic events do not unlock audio: use `browser_click` (a trusted click) for that. Keys must stay down at least one frame for `is_key_pressed`. `browser_press_key` rejects "é" ("Unknown key"); `window.dispatchEvent(new KeyboardEvent('keypress', {charCode: 233}))` reaches `get_char_pressed`.

## 5. Main loop pattern

### 5.1 Desktop

```rust
app.rl.set_target_fps(60);
while !app.rl.window_should_close() {
    app.frame();
}
```

### 5.2 Web

```rust
#[cfg(target_os = "emscripten")]
#[allow(unsafe_code)]
mod web {
    use std::os::raw::{c_int, c_void};

    unsafe extern "C" {
        fn emscripten_set_main_loop_arg(
            func: unsafe extern "C" fn(*mut c_void),
            arg: *mut c_void,
            fps: c_int,
            simulate_infinite_loop: bool,
        );
    }

    unsafe extern "C" fn frame_trampoline(arg: *mut c_void) {
        let app = unsafe { &mut *(arg as *mut super::App) };
        app.frame();
    }

    pub fn run(app: super::App) {
        let arg = Box::into_raw(Box::new(app)) as *mut c_void;
        unsafe { emscripten_set_main_loop_arg(frame_trampoline, arg, 0, false) };
    }
}
```

C side, from emscripten: `void emscripten_set_main_loop_arg(em_arg_callback_func func, void *arg, int fps, bool simulate_infinite_loop);` and `void emscripten_cancel_main_loop(void);` (to stop the loop).

Rules:

- `fps = 0`: the browser paces frames with requestAnimationFrame.
- `simulate_infinite_loop = false`: `main` returns right after scheduling the loop, the `App` lives in the leaked box and is never dropped. Evidence: with `true` and `panic = "unwind"`, the "unwind" exception emscripten throws to leave `main` ran the Rust landing pads (a probe local in `main` logged its `Drop`, in dev and release builds); in the release build the leaked state was garbage on the first frame (frame counter 7845084185485072), followed by WebGL errors ("INVALID_OPERATION: drawElements: no valid shader program in use") and a hung tab. `false` works with both panic strategies; `true` only worked with `panic = "abort"`.
- Never call `window_should_close()` on the web: rcore_web.c implements it as `emscripten_sleep(12); return false;`, which needs ASYNCIFY (not enabled here).
- Never call `set_target_fps` on the web: `EndDrawing` then calls `WaitTime`, which for `__EMSCRIPTEN__` uses `nanosleep`, a synchronous wait inside the frame callback, while the browser already paces the loop.
- The workspace lints deny `unsafe_code`: the FFI module needs `#[allow(unsafe_code)]` (accepted with `-D unsafe_code`).

### 5.3 Ownership and drop order

- One `App` struct owns everything. Declare GPU and audio resources first and `rl: RaylibHandle` then `thread: RaylibThread` last: Rust drops fields in declaration order, so textures, fonts, shaders and sounds are unloaded before `RaylibHandle`'s `Drop` calls `CloseWindow` (which runs `UnloadFontDefault`, `rlglClose` and `ClosePlatform`).
- Disjoint field borrows work inside `frame(&mut self)`: `self.rl.begin_texture_mode(&self.thread, &mut self.target)` and `d.begin_shader_mode(&mut self.shader)` while `d` borrows `self.rl`.

## 6. Verified example (desktop and web)

Files: `Cargo.toml`, `.cargo/config.toml` (section 4.3), `index.html` (section 4.7), `assets/font.ttf` and `assets/style.rgs`, `src/main.rs`. The assets come from the raylib-sys crate: `raygui-examples/styles/dark/PixelOperator.ttf` ("Pixel Operator" by Jayvee Enaguas, CC0 1.0 Universal per `font_LICENSE.txt`) and `raygui-examples/styles/dark/style_dark.rgs` (binary raygui style with its font data).

What it exercises: builder flags, exit key off, TTF font from memory with ASCII plus French accents and point filtering, a 320x180 RGBA texture rewritten every frame with `update_texture`, a render texture drawn through `begin_texture_mode` and `begin_mode2D`, a GLSL fragment shader with a time uniform (GLSL 330 on desktop, 100 on the web), integer scaling with `draw_texture_pro` and a flipped source rectangle, `draw_text_ex` with accents, a generated WAV played on click, the char queue, the wheel, touches, the clipboard (paste only on desktop), raygui with the dark style, an icon, a panel, a button, a toggle group, a slider bar, a check box, a text box and a dropdown.

Verified: `cargo build` (native and web), `cargo clippy -- -D unsafe_code -D unused_must_use -W clippy::all` clean on both targets, formatted with the project `rustfmt.toml`. In headless Chrome (release with unwind and with the project profile): rendering correct (accents, dark style, icon, scaled sand texture), frames advancing, the raygui button clicked by the section 4.9 helper printed "play pressed, typed 0 chars" in the console, and the console held only the expected warnings. The native binary was built but could not be run (no display in the sandbox).

`Cargo.toml`:

```toml
[package]
name = "rldoc"
version = "0.1.0"
edition = "2024"

[dependencies]
raylib = { version = "=6.0.0", features = ["raygui", "SUPPORT_IMAGE_GENERATION"] }
```

`src/main.rs`:

```rust
use raylib::prelude::*;

const FONT_TTF: &[u8] = include_bytes!("../assets/font.ttf");
const STYLE_RGS: &[u8] = include_bytes!("../assets/style.rgs");
const FRENCH_ACCENTS: &str = "éèêëàâäùûüîïôöçÉÈÊËÀÂÄÙÛÜÎÏÔÖÇ";
const SIM_W: i32 = 320;
const SIM_H: i32 = 180;

#[cfg(not(target_os = "emscripten"))]
const TINT_FS: &str = "#version 330
in vec2 fragTexCoord;
in vec4 fragColor;
uniform sampler2D texture0;
uniform vec4 colDiffuse;
uniform float u_time;
out vec4 finalColor;
void main() {
    vec4 texel = texture(texture0, fragTexCoord);
    finalColor = texel * colDiffuse * fragColor * (0.75 + 0.25 * sin(u_time));
}
";

#[cfg(target_os = "emscripten")]
const TINT_FS: &str = "#version 100
precision mediump float;
varying vec2 fragTexCoord;
varying vec4 fragColor;
uniform sampler2D texture0;
uniform vec4 colDiffuse;
uniform float u_time;
void main() {
    vec4 texel = texture2D(texture0, fragTexCoord);
    gl_FragColor = texel * colDiffuse * fragColor * (0.75 + 0.25 * sin(u_time));
}
";

fn sine_wav(sample_rate: u32, frequency: f32, seconds: f32) -> Vec<u8> {
    let sample_count = (sample_rate as f32 * seconds) as u32;
    let data_len = sample_count * 2;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for index in 0..sample_count {
        let time = index as f32 / sample_rate as f32;
        let sample = (time * frequency * std::f32::consts::TAU).sin() * 0.3;
        bytes.extend_from_slice(&((sample * i16::MAX as f32) as i16).to_le_bytes());
    }
    bytes
}

struct Menu {
    players: i32,
    wind: f32,
    sand_only: bool,
    code: String,
    code_edit: bool,
    map_size: i32,
    map_size_edit: bool,
}

struct App {
    frame: u64,
    pixels: Vec<u8>,
    typed: String,
    menu: Menu,
    camera: Camera2D,
    click: Sound<'static>,
    shader: Shader,
    time_loc: i32,
    font: Font,
    sand: Texture2D,
    target: RenderTexture2D,
    rl: RaylibHandle,
    thread: RaylibThread,
}

impl App {
    fn new() -> App {
        let (mut rl, thread) = raylib::init()
            .size(960, 540)
            .title("Sand Fight")
            .resizable()
            .msaa_4x()
            .vsync()
            .highdpi()
            .log_level(TraceLogLevel::LOG_WARNING)
            .build();
        rl.set_exit_key(None);

        let codepoints: String = (32u8..=126)
            .map(char::from)
            .chain(FRENCH_ACCENTS.chars())
            .collect();
        let font = rl
            .load_font_from_memory(&thread, ".ttf", FONT_TTF, 32, Some(&codepoints))
            .expect("font");
        font.texture()
            .set_texture_filter(&thread, TextureFilter::TEXTURE_FILTER_POINT);

        let image = Image::gen_image_color(SIM_W, SIM_H, Color::BLANK);
        let sand = rl
            .load_texture_from_image(&thread, &image)
            .expect("texture");
        sand.set_texture_filter(&thread, TextureFilter::TEXTURE_FILTER_POINT);
        let target = rl
            .load_render_texture(&thread, SIM_W as u32, SIM_H as u32)
            .expect("render texture");
        target
            .texture()
            .set_texture_filter(&thread, TextureFilter::TEXTURE_FILTER_POINT);

        let mut shader = rl.load_shader_from_memory(&thread, None, Some(TINT_FS));
        assert!(shader.is_shader_valid());
        let time_loc = shader.get_shader_location("u_time");
        shader.set_shader_value(time_loc, 0.0f32);

        let audio: &'static RaylibAudio =
            Box::leak(Box::new(RaylibAudio::init_audio_device().expect("audio")));
        let wave = audio
            .new_wave_from_memory(".wav", &sine_wav(44100, 440.0, 0.1))
            .expect("wave");
        let click = audio.new_sound_from_wave(&wave).expect("sound");
        click.set_volume(0.5);

        rl.gui_load_style_from_memory(STYLE_RGS).expect("style");
        rl.gui_set_font(&font);
        rl.gui_set_style(GuiControl::DEFAULT, GuiDefaultProperty::TEXT_SIZE, 16);

        App {
            frame: 0,
            pixels: vec![0; (SIM_W * SIM_H * 4) as usize],
            typed: String::new(),
            menu: Menu {
                players: 0,
                wind: 0.5,
                sand_only: false,
                code: String::with_capacity(32),
                code_edit: false,
                map_size: 1,
                map_size_edit: false,
            },
            camera: Camera2D {
                offset: Vector2::zero(),
                target: Vector2::zero(),
                rotation: 0.0,
                zoom: 1.0,
            },
            click,
            shader,
            time_loc,
            font,
            sand,
            target,
            rl,
            thread,
        }
    }

    fn frame(&mut self) {
        self.frame += 1;
        while let Some(character) = self.rl.get_char_pressed() {
            self.typed.push(character);
        }
        let wheel = self.rl.get_mouse_wheel_move();
        self.camera.zoom = (self.camera.zoom + wheel * 0.1).clamp(0.5, 8.0);
        let touches: Vec<Vector2> = (0..self.rl.get_touch_point_count())
            .map(|index| self.rl.get_touch_position(index))
            .collect();
        if self
            .rl
            .is_mouse_button_pressed(MouseButton::MOUSE_BUTTON_LEFT)
        {
            self.click.play();
        }
        let ctrl = self.rl.is_key_down(KeyboardKey::KEY_LEFT_CONTROL)
            || self.rl.is_key_down(KeyboardKey::KEY_LEFT_SUPER);
        if ctrl && self.rl.is_key_pressed(KeyboardKey::KEY_C) {
            let _ = self.rl.set_clipboard_text(&self.menu.code);
        }
        #[cfg(not(target_os = "emscripten"))]
        if ctrl
            && self.rl.is_key_pressed(KeyboardKey::KEY_V)
            && let Ok(text) = self.rl.get_clipboard_text()
        {
            self.menu.code.clear();
            self.menu.code.extend(text.chars().take(31));
        }

        let shift = self.frame as usize;
        let (pixels, _) = self.pixels.as_chunks_mut::<4>();
        for (index, pixel) in pixels.iter_mut().enumerate() {
            *pixel = [((index + shift) % 256) as u8, 180, 90, 255];
        }
        self.sand
            .update_texture(&self.pixels)
            .expect("update_texture");
        let time = self.rl.get_time() as f32;
        self.shader.set_shader_value(self.time_loc, time);

        {
            let mut texture_mode = self.rl.begin_texture_mode(&self.thread, &mut self.target);
            texture_mode.clear_background(Color::BLACK);
            let mut world = texture_mode.begin_mode2D(self.camera);
            world.draw_texture(&self.sand, 0, 0, Color::WHITE);
        }

        let screen_w = self.rl.get_screen_width() as f32;
        let screen_h = self.rl.get_screen_height() as f32;
        let scale = (screen_w / SIM_W as f32)
            .min(screen_h / SIM_H as f32)
            .floor()
            .max(1.0);
        let dest = Rectangle::new(
            (screen_w - SIM_W as f32 * scale) / 2.0,
            (screen_h - SIM_H as f32 * scale) / 2.0,
            SIM_W as f32 * scale,
            SIM_H as f32 * scale,
        );
        let title = "Sable chaud : été, garçon, Noël";
        let title_size = self.font.measure_text(title, 32.0, 1.0);

        let mut d = self.rl.begin_drawing(&self.thread);
        d.clear_background(Color::DARKGRAY);
        {
            let mut shaded = d.begin_shader_mode(&mut self.shader);
            shaded.draw_texture_pro(
                &self.target,
                Rectangle::new(0.0, 0.0, SIM_W as f32, -(SIM_H as f32)),
                dest,
                Vector2::zero(),
                0.0,
                Color::WHITE,
            );
        }
        d.draw_text_ex(
            &self.font,
            title,
            Vector2::new((screen_w - title_size.x) / 2.0, 12.0),
            32.0,
            1.0,
            Color::WHITE,
        );
        for touch in &touches {
            d.draw_circle_v(*touch, 12.0, Color::YELLOW);
        }

        let menu = &mut self.menu;
        let play = d.gui_icon_text(GuiIconName::ICON_PLAYER_PLAY, "Jouer");
        d.gui_panel(Rectangle::new(20.0, 60.0, 240.0, 220.0), Some("Réglages"));
        if d.gui_button(Rectangle::new(30.0, 90.0, 220.0, 24.0), &play) {
            println!("play pressed, typed {} chars", self.typed.chars().count());
        }
        d.gui_toggle_group(
            Rectangle::new(30.0, 150.0, 72.0, 24.0),
            "2;3;4",
            &mut menu.players,
        );
        d.gui_slider_bar(
            Rectangle::new(80.0, 180.0, 170.0, 16.0),
            "Vent",
            "",
            &mut menu.wind,
            0.0,
            1.0,
        );
        d.gui_check_box(
            Rectangle::new(30.0, 204.0, 20.0, 20.0),
            "Sable seul",
            &mut menu.sand_only,
        );
        if d.gui_text_box(
            Rectangle::new(30.0, 236.0, 220.0, 24.0),
            &mut menu.code,
            menu.code_edit,
        ) {
            menu.code_edit = !menu.code_edit;
        }
        if d.gui_dropdown_box(
            Rectangle::new(30.0, 120.0, 220.0, 24.0),
            "Petite;Moyenne;Grande",
            &mut menu.map_size,
            menu.map_size_edit,
        ) {
            menu.map_size_edit = !menu.map_size_edit;
        }
    }
}

#[cfg(target_os = "emscripten")]
#[allow(unsafe_code)]
mod web {
    use std::os::raw::{c_int, c_void};

    unsafe extern "C" {
        fn emscripten_set_main_loop_arg(
            func: unsafe extern "C" fn(*mut c_void),
            arg: *mut c_void,
            fps: c_int,
            simulate_infinite_loop: bool,
        );
    }

    unsafe extern "C" fn frame_trampoline(arg: *mut c_void) {
        let app = unsafe { &mut *(arg as *mut super::App) };
        app.frame();
    }

    pub fn run(app: super::App) {
        let arg = Box::into_raw(Box::new(app)) as *mut c_void;
        unsafe { emscripten_set_main_loop_arg(frame_trampoline, arg, 0, false) };
    }
}

fn main() {
    let app = App::new();

    #[cfg(target_os = "emscripten")]
    web::run(app);

    #[cfg(not(target_os = "emscripten"))]
    {
        let mut app = app;
        app.rl.set_target_fps(60);
        while !app.rl.window_should_close() {
            app.frame();
        }
    }
}
```

## 7. API reference (raylib 6.0.0, read from the sources)

Short forms: `color` and `tint` are `impl Into<ffi::Color>`, `texture` is `impl AsRef<ffi::Texture2D>`, `thread` is `&RaylibThread`. Everything is reachable through `use raylib::prelude::*;` (without it the draw methods are not in scope: E0599 on `clear_background`).

### 7.1 Init, handle and thread

```rust
pub fn init<'a>() -> RaylibBuilder<'a>
pub const fn size(&mut self, w: i32, h: i32) -> &mut Self
pub const fn title(&mut self, text: &'a str) -> &mut Self
pub const fn resizable(&mut self) -> &mut Self
pub const fn msaa_4x(&mut self) -> &mut Self
pub const fn vsync(&mut self) -> &mut Self
pub const fn highdpi(&mut self) -> &mut Self
pub const fn hidden(&mut self) -> &mut Self
pub const fn undecorated(&mut self) -> &mut Self
pub const fn fullscreen(&mut self) -> &mut Self
pub const fn log_level(&mut self, level: TraceLogLevel) -> &mut Self
pub const fn log_to_rust(&mut self) -> &mut Self
pub fn build(&self) -> (RaylibHandle, RaylibThread)
```

- `log_to_rust` exists only with the `log` feature. The default `TraceLogLevel` is `LOG_INFO`; `TraceLogLevel::LOG_WARNING` hides the INFO lines (verified on the web). At run time: `raylib::set_trace_log(types: TraceLogLevel)`.
- `RaylibHandle(())`: its `Drop` calls `CloseWindow` if `IsWindowReady`. `RaylibThread(PhantomData<*const ()>)`: a token proving main-thread access, needed by loaders and `begin_drawing`.

### 7.2 Window and timing (RaylibHandle)

```rust
pub fn set_target_fps(&mut self, fps: u32)
pub fn get_fps(&self) -> u32
pub fn get_frame_time(&self) -> f32
pub fn get_time(&self) -> f64
pub fn window_should_close(&self) -> bool
pub fn is_window_resized(&self) -> bool
pub fn is_window_focused(&self) -> bool
pub fn get_screen_width(&self) -> i32
pub fn get_screen_height(&self) -> i32
pub fn get_render_width(&self) -> i32
pub fn get_render_height(&self) -> i32
pub fn get_window_scale_dpi(&self) -> Vector2
pub fn set_window_title(&self, _: &RaylibThread, title: &str)
pub fn set_window_size(&mut self, width: i32, height: i32)
pub fn set_window_min_size(&mut self, width: i32, height: i32)
pub fn toggle_fullscreen(&mut self)
pub fn set_exit_key(&mut self, key: Option<KeyboardKey>)
pub fn get_clipboard_text(&self) -> Result<String, std::str::Utf8Error>
pub fn set_clipboard_text(&mut self, text: &str) -> Result<(), NulError>
```

### 7.3 Drawing handles and modes

```rust
pub fn begin_drawing<'a>(&'a mut self, _: &RaylibThread) -> RaylibDrawHandle<'a>
fn begin_texture_mode<'a, 'b>(&'a mut self, _: &RaylibThread, framebuffer: &'b mut ffi::RenderTexture2D) -> RaylibTextureMode<'a, 'b, Self>
fn begin_mode2D(&mut self, camera: impl Into<ffi::Camera2D>) -> RaylibMode2D<'_, Self>
fn begin_shader_mode<'a, 'b>(&'a mut self, shader: &'b mut Shader) -> RaylibShaderMode<'a, 'b, Self>
fn begin_blend_mode(&mut self, blend_mode: BlendMode) -> RaylibBlendMode<'_, Self>
fn begin_scissor_mode(&mut self, x: i32, y: i32, width: i32, height: i32) -> RaylibScissorMode<'_, Self>
```

- All are RAII guards: dropping `RaylibDrawHandle` calls `EndDrawing`, the mode guards call the matching `End*`. Scope them with blocks.
- `begin_texture_mode` comes from the `RaylibTextureModeExt` trait, implemented for `RaylibHandle` and `RaylibDrawHandle`; `&mut RenderTexture2D` is accepted (deref to the ffi type). The other modes are methods of `RaylibDraw`, implemented by the draw handle and every guard, so modes nest.

### 7.4 Drawing (trait RaylibDraw)

```rust
fn clear_background(&mut self, color: impl Into<ffi::Color>)
fn draw_pixel(&mut self, x: i32, y: i32, color: impl Into<ffi::Color>)
fn draw_line(&mut self, start_pos_x: i32, start_pos_y: i32, end_pos_x: i32, end_pos_y: i32, color: impl Into<ffi::Color>)
fn draw_rectangle(&mut self, x: i32, y: i32, width: i32, height: i32, color: impl Into<ffi::Color>)
fn draw_rectangle_rec(&mut self, rec: impl Into<ffi::Rectangle>, color: impl Into<ffi::Color>)
fn draw_rectangle_lines(&mut self, x: i32, y: i32, width: i32, height: i32, color: impl Into<ffi::Color>)
fn draw_circle_v(&mut self, center: impl Into<Vector2>, radius: f32, color: impl Into<ffi::Color>)
fn draw_texture(&mut self, texture: impl AsRef<ffi::Texture2D>, x: i32, y: i32, tint: impl Into<ffi::Color>)
fn draw_texture_rec(&mut self, texture: impl AsRef<ffi::Texture2D>, source_rec: impl Into<ffi::Rectangle>, position: impl Into<Vector2>, tint: impl Into<ffi::Color>)
fn draw_texture_pro(&mut self, texture: impl AsRef<ffi::Texture2D>, source_rec: impl Into<ffi::Rectangle>, dest_rec: impl Into<ffi::Rectangle>, origin: impl Into<Vector2>, rotation: f32, tint: impl Into<ffi::Color>)
fn draw_text(&mut self, text: &str, x: i32, y: i32, font_size: i32, color: impl Into<ffi::Color>)
fn draw_text_ex(&mut self, font: impl AsRef<ffi::Font>, text: &str, position: impl Into<Vector2>, font_size: f32, spacing: f32, tint: impl Into<ffi::Color>)
fn draw_fps(&mut self, x: i32, y: i32)
```

- `draw_text` builds a `CString` on every call (`CString::new(text).unwrap()`): a NUL byte in the text panics.
- `Image` has its own `draw_*` methods with other types (for example `Image::draw_circle_v` takes `radius: i32`).
- `(u8, u8, u8, u8)` converts into `Color`.

### 7.5 Images and textures

```rust
pub fn gen_image_color(width: i32, height: i32, color: impl Into<ffi::Color>) -> Image
pub fn load_image_from_mem(filetype: &str, bytes: &[u8]) -> Result<Image, InvalidImageError>
pub fn load_texture(&mut self, _: &RaylibThread, filename: &str) -> Result<Texture2D, LoadTextureError>
pub fn load_texture_from_image(&mut self, _: &RaylibThread, image: &Image) -> Result<Texture2D, LoadTextureError>
fn update_texture(&mut self, pixels: &[u8]) -> Result<(), UpdateTextureError>
fn update_texture_rec(&mut self, rec: impl Into<ffi::Rectangle>, pixels: &[u8]) -> Result<(), UpdateTextureError>
fn set_texture_filter(&self, _: &RaylibThread, filter_mode: TextureFilter)
```

- `gen_image_color` and `load_image_from_mem` are associated functions of `Image` (`filetype` like `".png"`). `update_texture`, `update_texture_rec` and `set_texture_filter` belong to the `RaylibTexture2D` trait.
- `update_texture` checks that the slice length equals the texture data size (width * height * 4 for the RGBA8 image made by `gen_image_color`). `update_texture_rec` rejects a rectangle outside the texture: Err "destination rectangle cannot exceed texture bounds" (verified).
- `Image::from_raw` (generated by the crate's `make_thin_wrapper` macro) is `unsafe`. The safe route used here: create the texture once from `gen_image_color`, then `update_texture` every frame (verified at 320x180 every frame).

### 7.6 Render textures

```rust
pub fn load_render_texture(&mut self, _: &RaylibThread, width: u32, height: u32) -> Result<RenderTexture2D, LoadTextureError>
fn texture(&self) -> &WeakTexture2D
```

- `RenderTexture2D` implements `AsRef<ffi::Texture2D>`: pass it straight to `draw_texture_pro`. Its texture is upside down when drawn: use a source rectangle with a negative height (section 6).

### 7.7 Fonts

```rust
pub fn load_font(&mut self, _: &RaylibThread, filename: &str) -> Result<Font, LoadFontError>
pub fn load_font_from_memory(&mut self, _: &RaylibThread, file_type: &str, file_data: &[u8], font_size: i32, chars: Option<&str>) -> Result<Font, LoadFontError>
pub fn get_font_default(&self) -> WeakFont
pub fn measure_text(&self, text: &str, font_size: i32) -> i32
fn measure_text(&self, text: &str, font_size: f32, spacing: f32) -> Vector2
fn texture(&self) -> &Texture2D
```

- `Some(chars)` replaces the default set: the font is built for exactly those codepoints. With `None` raylib loads its default 95 glyphs (ASCII 32..126, rtext.c). ASCII 32..=126 plus the 30 French accents gave `base_size` 32 and 125 glyphs with PixelOperator (95 + 30).
- The second `measure_text` (MeasureTextEx) and `texture` belong to the `RaylibFont` trait, with `base_size`, `chars() -> &[GlyphInfo]`, `is_font_valid` and `get_glyph_info(char)`. The first one uses the default font (verified: `measure_text("Hello", 20)` is 48).

### 7.8 Shaders

```rust
pub fn load_shader_from_memory(&mut self, _: &RaylibThread, vs_code: Option<&str>, fs_code: Option<&str>) -> Shader
pub fn is_shader_valid(&self) -> bool
fn get_shader_location(&self, uniform_name: &str) -> i32
pub fn set_shader_value<S: ShaderV>(&mut self, uniform_loc: i32, value: S)
```

- No `Result`: check `is_shader_valid()`. With `None` for the vertex shader, raylib's default vertex shader feeds `fragTexCoord` and `fragColor`; the uniforms `texture0` and `colDiffuse` are set by raylib.
- Web (GLSL 100): `#version 100`, `precision mediump float;`, `varying`, `texture2D`, `gl_FragColor`. Desktop GL 3.3: `#version 330`, `in`/`out`, `texture`. The web shader of section 6 passes `is_shader_valid()` at run time (the example asserts it; the API check app found `u_time` at location 2). The GLSL 330 variant is compiled into the desktop binary but was not run.

### 7.9 Audio

```rust
pub fn init_audio_device() -> Result<RaylibAudio, AudioInitError>
pub fn is_audio_device_ready(&self) -> bool
pub fn set_master_volume(&self, volume: f32)
pub fn new_sound<'aud>(&'aud self, filename: &str) -> Result<Sound<'aud>, LoadSoundError>
pub fn new_wave_from_memory<'aud>(&'aud self, filetype: &str, bytes: &[u8]) -> Result<Wave<'aud>, LoadSoundError>
pub fn new_sound_from_wave<'aud>(&'aud self, wave: &Wave) -> Result<Sound<'aud>, LoadSoundError>
pub fn new_music_from_memory<'aud>(&'aud self, filetype: &str, bytes: &[u8]) -> Result<Music<'aud>, LoadSoundError>
pub fn play(&self)
pub fn set_volume(&self, volume: f32)
```

- `#[derive(Debug, Clone)] pub struct RaylibAudio(PhantomData<()>)` whose `Drop` calls `CloseAudioDevice`. Sounds borrow it (`'aud`). To keep sounds in the `App`, leak it: `let audio: &'static RaylibAudio = Box::leak(Box::new(RaylibAudio::init_audio_device()?));` then store `Sound<'static>`.
- `Sound` also has `is_playing()` and `frame_count()`; `Wave` has `frame_count()`. A generated 16-bit mono WAV loaded with `new_wave_from_memory(".wav", ...)` plays on the web.

### 7.10 Input (RaylibHandle)

```rust
pub fn is_key_pressed(&self, key: KeyboardKey) -> bool
pub fn is_key_down(&self, key: KeyboardKey) -> bool
pub fn is_key_released(&self, key: KeyboardKey) -> bool
pub fn get_key_pressed(&mut self) -> Option<KeyboardKey>
pub fn get_char_pressed(&mut self) -> Option<char>
pub fn get_mouse_position(&self) -> Vector2
pub fn get_mouse_wheel_move(&self) -> f32
pub fn is_mouse_button_pressed(&self, button: MouseButton) -> bool
pub fn is_mouse_button_down(&self, button: MouseButton) -> bool
pub fn is_mouse_button_released(&self, button: MouseButton) -> bool
pub fn get_touch_point_count(&self) -> u32
pub fn get_touch_position(&self, index: u32) -> Vector2
```

- `get_key_pressed` and `get_char_pressed` are queues: drain them with `while let`. Verified on the web: "é" and "Ç" through `get_char_pressed`, `KEY_A` through `get_key_pressed`, a wheel `deltaY` of -100 gave `get_mouse_wheel_move() == 1.0`.

### 7.11 Camera2D, math types and Color

- `Camera2D` (raylib `core/camera.rs`, `#[repr(C)]`, fields `offset`, `target`, `rotation`, `zoom`) derives `Default`, so `Camera2D::default()` has `zoom: 0.0`, which draws nothing: always set `zoom: 1.0`. `begin_mode2D` takes `impl Into<ffi::Camera2D>`.
- `Vector2` is the raylib-sys type (raylib `core/math.rs`: `pub use crate::ffi::{Matrix, Quaternion, Vector2, Vector3, Vector4};`). Constructors used by the section 6 example (so verified to compile): `Vector2::zero`, `Rectangle::new`, `Vector2::new`.
- `Color` comes from raylib-sys (`src/color.rs`), which also implements `From<(u8, u8, u8, u8)>`. Its methods:

```rust
pub fn from_hex(color_hex_str: &str) -> Result<Color, core::num::ParseIntError>
pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Color
pub fn color_to_int(&self) -> i32
pub fn color_normalize(&self) -> Vector4
pub fn color_from_hsv(hue: f32, saturation: f32, value: f32) -> Color
pub fn color_from_normalized(normalized: Vector4) -> Color
pub fn get_color(hex_value: u32) -> Color
pub fn tint(&self, color: Self) -> Self
pub fn brightness(&self, factor: f32) -> Self
pub fn contrast(&self, factor: f32) -> Self
pub fn alpha(&self, alpha: f32) -> Self
pub fn fade(&self, alpha: f32) -> Self
pub fn color_alpha_blend(dst: &Color, src: &Color, tint: &Color) -> Color
pub fn lerp(&self, rhs: Color, factor: f32) -> Color
```

`fade` is marked `#[deprecated]`; use `alpha`.

- The inherent constants (`Color::RED` ...) mostly carry CSS values. The raylib palette is `<Color as raylib::ffi::RaylibPalette>::NAME` and the CSS one `<Color as raylib::ffi::CSSPalette>::NAME` (neither trait is in the prelude). Verified: `Color::DARKGRAY` is (169, 169, 169) while `<Color as RaylibPalette>::DARKGRAY` is (80, 80, 80).

| Name | inherent `Color::NAME` | raylib palette |
|---|---|---|
| LIGHTGRAY | 211,211,211 | 200,200,200 |
| GRAY | 128,128,128 | 130,130,130 |
| DARKGRAY | 169,169,169 | 80,80,80 |
| YELLOW | 255,255,0 | 253,249,0 |
| GOLD | 255,215,0 | 255,203,0 |
| ORANGE | 255,165,0 | 255,161,0 |
| PINK | 255,192,203 | 255,109,194 |
| RED | 255,0,0 | 230,41,55 |
| MAROON | 128,0,0 | 190,33,55 |
| GREEN | 0,128,0 | 0,228,48 |
| LIME | 0,255,0 | 0,158,47 |
| DARKGREEN | 0,100,0 | 0,117,44 |
| SKYBLUE | 135,206,235 | 102,191,255 |
| BLUE | 0,0,255 | 0,121,241 |
| DARKBLUE | 0,0,139 | 0,82,172 |
| PURPLE | 128,0,128 | 200,122,255 |
| VIOLET | 238,130,238 | 135,60,190 |
| BEIGE | 245,245,220 | 211,176,131 |
| BROWN | 165,42,42 | 127,106,79 |

Identical in both: WHITE, BLACK, BLANK (alpha 0), MAGENTA, RAYWHITE, DARKPURPLE, DARKBROWN. The project should define its own palette constants with `Color::new`.

### 7.12 Thread safety (compile-time probes)

- `Send + Sync`: `RaylibHandle`, `RaylibAudio`. `Send` (Sync not probed): `Texture2D`, `RenderTexture2D`.
- Neither `Send` nor `Sync`: `RaylibThread`. Not `Send`: `Font`, `Shader`, `Image`, `Sound`, `Wave`, `Music`.
- Consequence: every raylib call stays on the main thread; simulation or network threads exchange plain data (pixel buffers, events) with it.

## 8. raygui (feature "raygui", module raylib::rgui)

### 8.1 Access

- Traits `RaylibGuiState`, `RaylibGuiContainers`, `RaylibGuiControls`, `RaylibGuiAdvanced`, `RaylibGuiIcons` and the umbrella `RaylibDrawGui`, all implemented for every `D: RaylibDraw` (the draw handle and every mode guard). `RaylibHandle` implements only `RaylibGuiState` and `RaylibGuiIcons`: style and font can be set at init, widgets are drawn inside `begin_drawing`. The prelude re-exports the module.
- Text parameters are `impl AsRef<str>`, copied into a thread-local scratch buffer. Lists use ";" (`"2;3;4"`, `"Petite;Moyenne;Grande"`). Immediate mode: the state lives in your own variables passed as `&mut`.

### 8.2 Signatures

```rust
fn gui_enable(&mut self)
fn gui_disable(&mut self)
fn gui_lock(&mut self)
fn gui_unlock(&mut self)
fn gui_is_locked(&mut self) -> bool
fn gui_set_alpha(&mut self, alpha: f32)
fn gui_set_state(&mut self, state: GuiState)
fn gui_get_state(&self) -> GuiState
fn gui_set_font(&mut self, font: impl AsRef<ffi::Font>)
fn gui_get_font(&mut self) -> WeakFont
fn gui_set_style(&mut self, control: GuiControl, property: impl GuiProperty, value: i32)
fn gui_get_style(&self, control: GuiControl, property: impl GuiProperty) -> i32
fn gui_load_style(&mut self, filename: impl AsRef<str>)
fn gui_load_style_default(&mut self)
fn gui_load_style_from_memory(&mut self, data: &[u8]) -> Result<(), LoadStyleFromMemoryError>
fn gui_enable_tooltip(&mut self)
fn gui_disable_tooltip(&mut self)
fn gui_set_tooltip(&mut self, tooltip: impl AsRef<str>)
fn gui_label(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>) -> bool
fn gui_button(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>) -> bool
fn gui_label_button(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>) -> bool
fn gui_toggle(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, active: &mut bool) -> bool
fn gui_toggle_group(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, active: &mut i32) -> i32
fn gui_toggle_slider(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, active: &mut i32) -> bool
fn gui_check_box(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, checked: &mut bool) -> bool
fn gui_combo_box(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, active: &mut i32) -> i32
fn gui_dropdown_box(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, active: &mut i32, edit_mode: bool) -> bool
fn gui_spinner(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, value: &mut i32, min_value: i32, max_value: i32, edit_mode: bool) -> bool
fn gui_value_box(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, value: &mut i32, min_value: i32, max_value: i32, edit_mode: bool) -> bool
fn gui_slider(&mut self, bounds: impl Into<Rectangle>, text_left: impl AsRef<str>, text_right: impl AsRef<str>, value: &mut f32, min_value: f32, max_value: f32) -> bool
fn gui_slider_bar(&mut self, bounds: impl Into<Rectangle>, text_left: impl AsRef<str>, text_right: impl AsRef<str>, value: &mut f32, min_value: f32, max_value: f32) -> bool
fn gui_progress_bar(&mut self, bounds: impl Into<Rectangle>, text_left: impl AsRef<str>, text_right: impl AsRef<str>, value: &mut f32, min_value: f32, max_value: f32) -> bool
fn gui_status_bar(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>) -> bool
fn gui_dummy_rec(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>) -> bool
fn gui_grid(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, spacing: f32, subdivs: i32) -> (bool, Vector2)
fn gui_text_box(&mut self, bounds: impl Into<Rectangle>, buffer: &mut String, edit_mode: bool) -> bool
fn gui_value_box_float(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, text_value: &mut String, value: &mut f32, edit_mode: bool) -> bool
fn gui_list_view(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, scroll_index: &mut i32, active: &mut i32) -> i32
fn gui_list_view_ex(&mut self, bounds: impl Into<Rectangle>, text: &[impl AsRef<str>], focus: &mut i32, scroll_index: &mut i32, active: &mut i32) -> i32
fn gui_message_box(&mut self, bounds: impl Into<Rectangle>, title: impl AsRef<str>, message: impl AsRef<str>, buttons: impl AsRef<str>) -> i32
fn gui_text_input_box(&mut self, bounds: impl Into<Rectangle>, title: impl AsRef<str>, message: impl AsRef<str>, buttons: impl AsRef<str>, text: &mut String, text_max_size: i32, secret_view_active: &mut bool) -> i32
fn gui_color_picker(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, color: &mut Color) -> i32
fn gui_color_panel(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, color: &mut Color) -> i32
fn gui_color_picker_hsv(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, color_hsv: &mut Vector3) -> i32
fn gui_color_panel_hsv(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, color_hsv: &mut Vector3) -> i32
fn gui_color_bar_alpha(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, alpha: &mut f32) -> bool
fn gui_color_bar_hue(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>, value: &mut f32) -> bool
fn gui_window_box(&mut self, bounds: impl Into<Rectangle>, title: impl AsRef<str>) -> bool
fn gui_group_box(&mut self, bounds: impl Into<Rectangle>, text: impl AsRef<str>) -> bool
fn gui_line(&mut self, bounds: impl Into<Rectangle>, text: Option<impl AsRef<str>>) -> bool
fn gui_panel(&mut self, bounds: impl Into<Rectangle>, text: Option<impl AsRef<str>>) -> bool
fn gui_scroll_panel(&mut self, bounds: impl Into<Rectangle>, text: Option<impl AsRef<str>>, content: impl Into<Rectangle>, scroll: impl Into<Vector2>, view: impl Into<Rectangle>) -> (bool, Rectangle, Vector2)
fn gui_tab_bar(&mut self, bounds: impl Into<Rectangle>, text: &[impl AsRef<str>], active: &mut i32) -> i32
fn gui_icon_text(&mut self, icon_id: GuiIconName, text: impl AsRef<str>) -> String
fn gui_set_icon_scale(&mut self, scale: i32)
fn gui_draw_icon(&mut self, icon_id: GuiIconName, pos_x: i32, pos_y: i32, pixel_size: i32, color: impl Into<Color>)
fn gui_get_icons(&self) -> &[[u32; RAYGUI_ICON_DATA_ELEMENTS]; RAYGUI_ICON_MAX_ICONS]
fn gui_get_icons_mut(&mut self) -> &mut [[u32; RAYGUI_ICON_DATA_ELEMENTS]; RAYGUI_ICON_MAX_ICONS]
fn gui_load_icons_from_memory(&mut self, data: &[u8]) -> Result<(), LoadIconsError>
fn gui_load_icons_from_memory_with_names(&mut self, data: &[u8]) -> Result<Vec<String>, LoadIconsError>
fn gui_load_icons(&mut self, path: impl AsRef<std::path::Path>) -> Result<(), LoadIconsError>
fn gui_load_icons_with_names(&mut self, path: impl AsRef<std::path::Path>) -> Result<Vec<String>, LoadIconsError>
```

### 8.3 Behaviour notes

- `gui_button` returns true when the mouse button is released over it (verified with synthetic events 150 ms apart).
- `gui_text_box(bounds, &mut String, edit_mode)` returns true when edit mode should flip: a click inside while not editing, Enter (single line) or a click outside while editing. Pattern: `if d.gui_text_box(rect, &mut text, editing) { editing = !editing; }`. The `String` capacity bounds the text length: create it with `String::with_capacity(n)`.
- `gui_value_box` and `gui_spinner` (which returns the value box result) flip the same way (Enter, keypad Enter or a click outside to stop). `gui_dropdown_box` returns true on the click that opens it, on an item selection and on a click outside while open. raygui draws in call order: draw the dropdown last so its open list covers the widgets below.
- `gui_message_box` returns -1 while no button is pressed, 0 for the close button of the window box, 1..n for the buttons (`GuiMessageBox` in `binding/raygui.h`).
- `gui_scroll_panel` returns `(bool, Rectangle, Vector2)` and `gui_grid` returns `(bool, Vector2)`: raygui's result plus the values its C function writes through pointers (`view` and `scroll` for `GuiScrollPanel`, `mouseCell` for `GuiGrid`).

### 8.4 Style, font and icons

- `gui_load_style_from_memory(&[u8])` takes a binary `.rgs` (style_dark.rgs works). It also loads the font embedded in the style and calls `GuiSetFont` (189 glyphs after loading the dark style): call `gui_set_font(&font)` afterwards to use your own font.
- `gui_set_style(GuiControl::DEFAULT, GuiDefaultProperty::TEXT_SIZE, 16)` then `gui_get_style` returned 16. Colors in styles are RGBA ints: `gui_set_style(GuiControl::BUTTON, GuiControlProperty::BASE_COLOR_NORMAL, color.color_to_int())`.
- `GuiProperty` is implemented for `GuiControlProperty`, `GuiDefaultProperty` and the per-control property enums.
- Enum values: `GuiControl` DEFAULT = 0, LABEL = 1, BUTTON = 2, ... STATUSBAR = 15; `GuiControlProperty` BORDER_COLOR_NORMAL = 0 ... TEXT_ALIGNMENT = 14; `GuiDefaultProperty` starts at TEXT_SIZE = 16. Icons: ICON_PLAYER_PLAY = 131, ICON_GEAR = 141, ICON_EXIT = 159, ICON_INFO = 191.
- `gui_icon_text(GuiIconName::ICON_PLAYER_PLAY, "Jouer")` returns the raygui icon prefix plus the text; the icon rendered in the button (section 6).

## 9. Verified web runtime results (Chrome 158 headless)

- API check app (release, simulate_infinite_loop false): font valid, base size 32, 125 glyphs, 30 accent glyphs; shader valid, `u_time` location 2; audio device ready; generated wave and sound 11025 frames; out-of-bounds `update_texture_rec` returned the expected Err; raygui text size 16; style font 189 glyphs.
- AudioContext "suspended" before the first trusted click, "running" after; `Sound::play` then `is_playing() == true`.
- Keyboard: "é" and "Ç" through `get_char_pressed`; `KEY_A` through `get_key_pressed`. Wheel `deltaY` -100 gave 1.0.
- Resize: with `.resizable()` the canvas is sized to `window.innerWidth` x `window.innerHeight` at startup and on every browser resize (rcore_web.c `EmscriptenResizeCallback`); the requested 960x540 became 1200x1223 in a 1200x1223 viewport. The API check app logged screen = render = 1200x1279 (the viewport) on its first frame, and screen = render = 900x600 with `get_window_scale_dpi()` = (1, 1) after the viewport was resized to 900x600 (devicePixelRatio 1).
- Screenshots: accents correct in `draw_text_ex` and raygui, dark style, custom button color, icon, render texture plus shader.
- Clipboard: `set_clipboard_text` returned Ok (`navigator.clipboard.writeText`). `get_clipboard_text` aborted the app: "panic in a function that cannot unwind", "Aborted()", "RuntimeError: unreachable". In rcore_web.c `GetClipboardText` calls `RequestClipboardData()` then `GetLastPastedText()`; the cause of the abort was not investigated further.
- Section 6 example: as described in section 6, with both panic strategies.

## 10. Pitfalls

1. `EMCC_CFLAGS` unset: build.rs panic on the emscripten target. Set it, even empty.
2. bindgen "'math.h' file not found": set `BINDGEN_EXTRA_CLANG_ARGS_wasm32_unknown_emscripten` to the emscripten sysroot.
3. Missing `-sUSE_GLFW=3`: undefined `glfw*` symbols at link time. `RUSTFLAGS` in the environment silently replaces the config rustflags.
4. `simulate_infinite_loop = true`: state corruption and a frozen tab in release builds with unwinding. Use `false`.
5. `window_should_close()` and `set_target_fps` on the web: `emscripten_sleep` without ASYNCIFY and a synchronous `nanosleep` in the frame. Use the section 5.2 loop.
6. `get_clipboard_text()` on the web aborts the app: keep it behind `#[cfg(not(target_os = "emscripten"))]`. A web paste would need a JS paste event bridge (not built here).
7. Web audio unlocks only on a `click` or `touchend` on the document (miniaudio's resume listeners); keys do not unlock it. Start the web build with a "click to start" screen. miniaudio uses ScriptProcessorNode (deprecation warning, no AudioWorklet).
8. A press and release inside the same frame is invisible to `is_key_pressed`, `is_mouse_button_pressed` and raygui buttons; the `get_key_pressed`/`get_char_pressed` queues still get it. Automated tests must hold keys and buttons for at least one frame (150 ms used).
9. `Camera2D::default()` has zoom 0.0: nothing is drawn.
10. `load_font_from_memory` with `None` loads only the default ASCII set: pass every codepoint needed (ASCII 32..=126 plus `éèêëàâäùûüîïôöçÉÈÊËÀÂÄÙÛÜÎÏÔÖÇ`). Use `TEXTURE_FILTER_POINT` on pixel font textures and draw them at their base size or integer multiples.
11. `gui_load_style_from_memory` replaces the raygui font: call `gui_set_font` after it.
12. `gui_text_box`: the `String` capacity is the maximum length.
13. Shaders: GLSL 100 on the web, GLSL 330 on desktop; `load_shader_from_memory` never fails, check `is_shader_valid()`.
14. WebGL 1 has limited non power of two support (no mipmaps, no repeat wrap); point-filtered, clamped NPOT textures such as 320x180 render fine.
15. `SUPPORT_SCREEN_CAPTURE` is a default feature: F12 calls `TakeScreenshot` inside `EndDrawing` (rcore.c). Untested on the web; do not bind F12. ESC closes the desktop window unless `set_exit_key(None)`.
16. `Color::DARKGRAY` and friends are CSS colors (table in 7.11).
17. `RaylibAudio` is `Clone` and every clone's `Drop` closes the audio device: never clone it; leak one instance for `'static` sounds.
18. Drop order: resources before `rl`, `thread` last, or the GL context is gone when they unload.
19. `RaylibThread`, `Font`, `Shader`, `Image`, `Sound` are not `Send`: raylib stays on the main thread.
20. `build()` panics without a display: no window in tests or CI.
21. `Image::gen_image_*` need the raylib crate feature `SUPPORT_IMAGE_GENERATION` even though the C side is on by default.
22. `SUPPORT_CUSTOM_FRAME_CONTROL` removes swap, wait and input polling from `EndDrawing`.
23. HiDPI differs per platform. On macOS desktop `.highdpi()` scales the framebuffer (section 3). On the web rcore_web.c sets render size = screen size at init, `.highdpi()` only registers GLFW's content scale callback, and `get_window_scale_dpi()` returns `window.devicePixelRatio`; behaviour at devicePixelRatio > 1 was not tested.
24. With `.resizable()` the web canvas always takes the browser window size; layout must follow `get_screen_width()` and `get_screen_height()` every frame.
25. `opengl_es_20`/`opengl_es_30` add `GLESv2` and `GLdispatch` link libraries: untested on the web, leave them off.
26. The workspace denies `unsafe_code`: the emscripten FFI module needs `#[allow(unsafe_code)]`.
27. Without `-sALLOW_MEMORY_GROWTH=1` the heap is fixed at 16 MiB; with rustc's `-sABORTING_MALLOC=0` an allocation failure aborts the Rust program.
28. The Playwright MCP writes `.playwright-mcp/` (logs, snapshots, screenshots) into the project root; it is not in `.gitignore`.

## 11. Recommendations for Sand Fight

- Sand grid: one RGBA8 `Texture2D` created once (`gen_image_color` plus `load_texture_from_image`) and refreshed with `update_texture` from the simulation buffer every frame; draw it into a fixed low resolution `RenderTexture2D`, then blit with an integer scale and point filtering (section 6 does exactly this at 320x180).
- UI: raygui at screen resolution (outside the low resolution target) with the pixel font and point filtering; set the style once at init on `RaylibHandle`.
- Assets: embed with `include_bytes!` (works on desktop and web, no virtual file system needed).
- Web: section 4.3 config, section 5.2 loop, a click-to-start screen for audio, no clipboard read.
- Keep game state and simulation in crates without raylib so they can be tested without a display.

## 12. Not verified

- Running the native app (no display in the sandbox): window, input and audio on desktop were not exercised, only built and linked on macOS arm64.
- Windows and Linux builds (link libraries taken from build.rs only), iOS and Android.
- WebGL 2 (`opengl_es_30`), ASYNCIFY builds (untested; whether they fix `get_clipboard_text` is unknown), the `nobindgen` feature (needs `RAYLIB_BINDGEN_LOCATION` with pre-generated bindings).
- Real touch input (`get_touch_point_count`/`get_touch_position` compiled only), Firefox and Safari.
- F12 screenshot behaviour on the web.
- Web rendering at devicePixelRatio > 1, with or without `.highdpi()`.
