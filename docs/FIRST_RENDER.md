# First 2D Render

This guide uses the local CPU renderer to export a project JSON file to MP4.

## Requirements

- Rust toolchain (stable)
- FFmpeg installed and available on PATH, or pass its executable path
- A TrueType/OpenType font file (.ttf/.otf)

The renderer currently supports text, solid-color rectangles and ellipses, optional linear gradients on shape layers, cubic Bezier motion paths for text and shape layers, Normal/Multiply/Screen/Add/Overlay layer blending, local-space rectangle/ellipse alpha masks with inversion, per-layer Gaussian blur, 2D position/scale/rotation/opacity, and the core keyframe easing modes. It is a basic CPU renderer, not a full After Effects replacement.

## Build

From the repository root:

```bash
cargo build --release -p motion-renderer
```

## Render the example

Windows PowerShell example (replace the font path with a font installed on your machine):

```powershell
cargo run --release -p motion-renderer --bin motion-render -- --project examples/first-render.json --output output/first-render.mp4 --font "C:/Windows/Fonts/arial.ttf"
```

If the output file already exists, the command stops rather than overwriting it. Add `--overwrite` to replace it intentionally.

On macOS/Linux, pass the path to a .ttf/.otf font file available on your system.

## Renderer behavior

- The composition's x/y coordinates describe the layer's center/anchor.
- Text uses the supplied font file; `font_family` remains descriptive metadata in the project.
- Shape and text fills use normalized RGBA channels (0.0 to 1.0).
- The renderer creates temporary PNG frames, then asks FFmpeg to encode H.264 MP4.
- FFmpeg is invoked directly as a process; command strings are not passed through a shell.
- Audio, masks, blend modes, motion blur, GPU acceleration, radial gradients, and advanced typography are not supported yet.

## Use through MCP

Build the renderer binary:

```powershell
cargo build --release -p motion-renderer
```

Install the Python MCP package from the repository's `python` directory:

```powershell
pip install -e .\python
```

Configure these environment variables before starting the MCP server:

- `MOTION_ENGINE_WORKSPACE`: a dedicated folder containing project JSON files and fonts, and where output MP4 files may be written.
- `MOTION_RENDER_BIN`: full path to `motion-render.exe` (for example, `C:\path\to\motion-engine\target\release\motion-render.exe`). If omitted, `motion-render` must be available on PATH.
- `MOTION_FFMPEG_BIN`: optional full path to FFmpeg. If omitted, the renderer looks for `ffmpeg` on PATH.

Available MCP tools include `create_project`, `add_text_layer`, `add_shape_layer`, `set_linear_gradient`, `clear_gradient`, `set_blend_mode`, `set_alpha_mask`, `clear_alpha_mask`, `set_gaussian_blur`, `set_bezier_motion_path`, `clear_motion_path`, `set_transform`, `set_keyframe`, `remove_layer`, `reorder_layer`, `validate_project`, `preview_project`, and `render_project`. Project, font, preview, and output paths are relative to the configured workspace. Paths that escape the workspace are rejected. Existing project, preview, and video files are not overwritten unless the relevant `overwrite=true` option is explicitly requested.

The project-editing bridge currently validates the 0.2 JSON schema in Python before atomic writes; the Rust core independently validates projects before rendering. PNG preview uses the Rust CPU renderer at a requested timeline time. This remains an early 2D prototype, not a complete professional editor.
