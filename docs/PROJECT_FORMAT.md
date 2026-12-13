# Project Format 0.2

This document describes the initial JSON project schema implemented by `motion-core`.

## Composition

A project contains a schema version, a name, and a composition. The composition defines pixel dimensions, frames per second, duration, and ordered layers.

## Layers

Supported layer kinds are `text`, `shape`, `image`, `video`, and `audio`. Shapes currently include `rectangle` and `ellipse`. Text and shape layers carry fill data; image and video layers reference imported media by safe project-relative `source` paths and define display `width` and `height`. Both media layer types support active intervals, transforms, transform keyframes, and blend modes. Video layers additionally define `source_in_seconds` (default `0`) and `playback_rate` (default `1`, supported range `0.05`–`8.0`). Audio layers define `source_in_seconds` (default `0`), `volume` (default `1`, range `0`–`4`), `playback_rate` (default `1`, range `0.05`–`8`), `fade_in_seconds`, and `fade_out_seconds` (both default `0` and cannot exceed the clip duration). Media paths cannot be absolute or escape the project directory. Video frames and audio mixdown use a locally selected FFmpeg executable.

## Transform channels

- `x`, `y`: position in composition pixels
- `scale_x`, `scale_y`: scale factors
- `rotation_degrees`: clockwise rotation in degrees
- `opacity`: normalized from 0.0 to 1.0

## Keyframes

Each scalar track contains an ordered `keyframes` array. A keyframe has `time_seconds`, `value`, and optional `easing`. Easing applies from that keyframe to the next. Supported values are `linear`, `ease_in`, `ease_out`, and `ease_in_out`. Outside the keyed range, the nearest endpoint value is held. An empty track uses the layer's base transform value.

## Example

The following example animates a title from the left toward the center while fading it in:

```json
{
  "schema_version": "0.2",
  "name": "Kinetic Title",
  "composition": {
    "width": 1920,
    "height": 1080,
    "fps": 30.0,
    "duration_seconds": 4.0,
    "layers": [
      {
        "kind": "text",
        "id": "main-title",
        "text": "MOTION ENGINE",
        "font_family": "Arial",
        "font_size": 96.0,
        "fill": { "r": 1.0, "g": 1.0, "b": 1.0, "a": 1.0 },
        "start_seconds": 0.0,
        "end_seconds": 4.0,
        "transform": {
          "x": 300.0,
          "y": 540.0,
          "scale_x": 1.0,
          "scale_y": 1.0,
          "rotation_degrees": 0.0,
          "opacity": 1.0
        },
        "animation": {
          "x": {
            "keyframes": [
              { "time_seconds": 0.0, "value": 300.0, "easing": "ease_out" },
              { "time_seconds": 1.2, "value": 960.0, "easing": "linear" }
            ]
          },
          "opacity": {
            "keyframes": [
              { "time_seconds": 0.0, "value": 0.0, "easing": "ease_in" },
              { "time_seconds": 0.8, "value": 1.0, "easing": "linear" }
            ]
          }
        }
      }
    ]
  }
}
```

## Validation

Before rendering or editing, validate the project. The current core accepts schema version `0.2` only and rejects unsupported versions, duplicate or empty layer IDs, invalid composition dimensions or frame rate, invalid layer intervals, invalid colors or transforms, non-positive font/shape sizes, and invalid or unsorted keyframes. Layer IDs must be unique across text, shape, image, video, and audio layers so that AI tools can address layers unambiguously. Image sources are resolved relative to the `.motionproj` file, and the renderer canonicalizes paths to prevent symlink/path escapes. Still-image decoding supports PNG, JPEG, WebP, BMP, GIF (first frame), and TIFF; decoded images are cached during MP4 export.

This is an early schema and may evolve. The `schema_version` field exists so future versions can be migrated explicitly.
