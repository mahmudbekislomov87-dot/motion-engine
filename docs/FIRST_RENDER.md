# First 2D Render

This guide uses the local CPU renderer to export a project JSON file to MP4.

## Requirements

- Rust toolchain (stable)
- FFmpeg installed and available on PATH, or pass its executable path
- A TrueType/OpenType font file (.ttf/.otf)

The renderer currently supports text, solid-color rectangles and ellipses, 2D position/scale/rotation/opacity, and the core keyframe easing modes. It is a basic CPU renderer, not a full After Effects replacement.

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
- Audio, masks, gradients, blend modes, motion blur, GPU acceleration, and advanced typography are not supported yet.
