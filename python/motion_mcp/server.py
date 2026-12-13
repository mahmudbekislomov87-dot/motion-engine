"""MCP interface for the local Motion Engine prototype.

All project paths are relative to MOTION_ENGINE_WORKSPACE. Project edits are
validated and written atomically; the JSON project remains the source of truth.
"""

import json
import math
import os
import shutil
import subprocess
import tempfile
from pathlib import Path
from typing import Any

from mcp.server.fastmcp import FastMCP

mcp = FastMCP(
    "Motion Engine",
    instructions=(
        "You control a local, model-independent 2D motion design engine. "
        "Create and edit project JSON with the project tools, validate it, "
        "preview frames, then render MP4 when the local renderer and FFmpeg are available. "
        "Use unique layer IDs and workspace-relative paths. "
        "Implemented features include text and rectangle/ellipse shape layers, 2D transforms, "
        "keyframes, cubic Bezier motion paths, linear gradients on shapes, blend modes, "
        "feathered alpha masks, Gaussian blur, outer glow, drop shadows, and track mattes. "
        "The renderer is an early CPU-based 2D prototype. Do not claim 3D, audio, motion blur, "
        "GPU rendering, nested matte graphs, or a full professional VFX pipeline are implemented. "
        "Rendering requires a valid font file inside the configured workspace; MP4 export also "
        "requires FFmpeg to be available on PATH or configured with MOTION_FFMPEG_BIN."
    ),
)

RENDER_TIMEOUT_SECONDS = 30 * 60
SCHEMA_VERSION = "0.2"
CHANNELS = {"x", "y", "scale_x", "scale_y", "rotation_degrees", "opacity"}
EASINGS = {"linear", "ease_in", "ease_out", "ease_in_out"}
BLEND_MODES = {"normal", "multiply", "screen", "add", "overlay"}


def _workspace() -> Path:
    root = Path(os.environ.get("MOTION_ENGINE_WORKSPACE", os.getcwd())).resolve()
    root.mkdir(parents=True, exist_ok=True)
    return root


def _workspace_path(relative_path: str, *, must_exist: bool) -> Path:
    if not isinstance(relative_path, str) or not relative_path.strip():
        raise ValueError("Path must be a non-empty workspace-relative string.")
    supplied = Path(relative_path)
    if supplied.is_absolute():
        raise ValueError("Absolute paths are not allowed; use a workspace-relative path.")
    root = _workspace()
    candidate = (root / supplied).resolve()
    if not candidate.is_relative_to(root):
        raise ValueError("Path must stay inside MOTION_ENGINE_WORKSPACE.")
    if must_exist and not candidate.is_file():
        raise FileNotFoundError(f"File not found inside workspace: {relative_path}")
    return candidate


def _renderer_executable() -> str:
    configured = os.environ.get("MOTION_RENDER_BIN")
    if configured:
        candidate = Path(configured).expanduser()
        if candidate.is_file():
            return str(candidate.resolve())
        located = shutil.which(configured)
        if located:
            return located
        raise FileNotFoundError(
            "MOTION_RENDER_BIN is set but the renderer executable was not found."
        )
    located = shutil.which("motion-render")
    if not located:
        raise FileNotFoundError(
            "motion-render was not found. Build it with "
            "'cargo build --release -p motion-renderer' and add the binary to PATH, "
            "or set MOTION_RENDER_BIN to its full path."
        )
    return located


def _finite_number(value: Any, field: str) -> float:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise ValueError(f"{field} must be a number.")
    number = float(value)
    if not math.isfinite(number):
        raise ValueError(f"{field} must be finite.")
    return number


def _validate_project(project: Any) -> None:
    if not isinstance(project, dict):
        raise ValueError("Project root must be a JSON object.")
    if project.get("schema_version") != SCHEMA_VERSION:
        raise ValueError(f"schema_version must be '{SCHEMA_VERSION}'.")
    if not isinstance(project.get("name"), str) or not project["name"].strip():
        raise ValueError("Project name must be a non-empty string.")
    comp = project.get("composition")
    if not isinstance(comp, dict):
        raise ValueError("composition must be an object.")
    for key in ("width", "height"):
        value = comp.get(key)
        if isinstance(value, bool) or not isinstance(value, int) or value <= 0:
            raise ValueError(f"composition.{key} must be a positive integer.")
    fps = _finite_number(comp.get("fps"), "composition.fps")
    duration = _finite_number(comp.get("duration_seconds"), "composition.duration_seconds")
    if fps <= 0 or duration <= 0:
        raise ValueError("composition fps and duration_seconds must be greater than zero.")
    layers = comp.get("layers")
    if not isinstance(layers, list):
        raise ValueError("composition.layers must be an array.")

    ids: set[str] = set()
    for index, layer in enumerate(layers):
        prefix = f"layers[{index}]"
        if not isinstance(layer, dict):
            raise ValueError(f"{prefix} must be an object.")
        kind = layer.get("kind")
        if kind not in {"text", "shape"}:
            raise ValueError(f"{prefix}.kind must be 'text' or 'shape'.")
        layer_id = layer.get("id")
        if not isinstance(layer_id, str) or not layer_id.strip():
            raise ValueError(f"{prefix}.id must be a non-empty string.")
        if layer_id in ids:
            raise ValueError(f"Duplicate layer ID: {layer_id}")
        ids.add(layer_id)

        start = _finite_number(layer.get("start_seconds"), f"{prefix}.start_seconds")
        end = _finite_number(layer.get("end_seconds"), f"{prefix}.end_seconds")
        if start < 0 or end <= start or end > duration:
            raise ValueError(f"{prefix} timing must be within the composition duration.")

        blend_mode = layer.get("blend_mode", "normal")
        if blend_mode not in BLEND_MODES:
            raise ValueError(f"{prefix}.blend_mode must be one of: {', '.join(sorted(BLEND_MODES))}.")

        blur_radius = _finite_number(layer.get("blur_radius", 0.0), f"{prefix}.blur_radius")
        if not 0.0 <= blur_radius <= 64.0:
            raise ValueError(f"{prefix}.blur_radius must be between 0 and 64 pixels.")
        glow_radius = _finite_number(layer.get("glow_radius", 0.0), f"{prefix}.glow_radius")
        if not 0.0 <= glow_radius <= 64.0:
            raise ValueError(f"{prefix}.glow_radius must be between 0 and 64 pixels.")

        drop_shadow = layer.get("drop_shadow")
        if drop_shadow is not None:
            if not isinstance(drop_shadow, dict):
                raise ValueError(f"{prefix}.drop_shadow must be an object.")
            shadow_color = drop_shadow.get("color")
            if not isinstance(shadow_color, dict):
                raise ValueError(f"{prefix}.drop_shadow.color must be an RGBA object.")
            for channel in ("r", "g", "b", "a"):
                value = _finite_number(shadow_color.get(channel), f"{prefix}.drop_shadow.color.{channel}")
                if not 0 <= value <= 1:
                    raise ValueError(f"{prefix}.drop_shadow.color.{channel} must be between 0 and 1.")
            for offset in ("offset_x", "offset_y"):
                value = _finite_number(drop_shadow.get(offset), f"{prefix}.drop_shadow.{offset}")
                if abs(value) > 10_000:
                    raise ValueError(f"{prefix}.drop_shadow.{offset} must be within -10000..10000 pixels.")
            shadow_blur = _finite_number(drop_shadow.get("blur_radius"), f"{prefix}.drop_shadow.blur_radius")
            if not 0 <= shadow_blur <= 64:
                raise ValueError(f"{prefix}.drop_shadow.blur_radius must be between 0 and 64 pixels.")

        mask = layer.get("mask")
        if mask is not None:
            if not isinstance(mask, dict):
                raise ValueError(f"{prefix}.mask must be an object.")
            if mask.get("shape") not in {"rectangle", "ellipse"}:
                raise ValueError(f"{prefix}.mask.shape must be rectangle or ellipse.")
            for coordinate in ("x", "y"):
                _finite_number(mask.get(coordinate), f"{prefix}.mask.{coordinate}")
            for dimension in ("width", "height"):
                value = _finite_number(mask.get(dimension), f"{prefix}.mask.{dimension}")
                if value <= 0:
                    raise ValueError(f"{prefix}.mask.{dimension} must be greater than zero.")
            if not isinstance(mask.get("inverted", False), bool):
                raise ValueError(f"{prefix}.mask.inverted must be a boolean.")
            feather = _finite_number(mask.get("feather", 0.0), f"{prefix}.mask.feather")
            if not 0 <= feather <= 256:
                raise ValueError(f"{prefix}.mask.feather must be between 0 and 256 pixels.")

        fill = layer.get("fill")
        if not isinstance(fill, dict):
            raise ValueError(f"{prefix}.fill must be an RGBA object.")
        for channel in ("r", "g", "b", "a"):
            value = _finite_number(fill.get(channel), f"{prefix}.fill.{channel}")
            if not 0 <= value <= 1:
                raise ValueError(f"{prefix}.fill.{channel} must be between 0 and 1.")

        transform = layer.get("transform")
        if not isinstance(transform, dict):
            raise ValueError(f"{prefix}.transform must be an object.")
        for channel in CHANNELS:
            value = _finite_number(transform.get(channel), f"{prefix}.transform.{channel}")
            if channel == "opacity" and not 0 <= value <= 1:
                raise ValueError(f"{prefix}.transform.opacity must be between 0 and 1.")

        if kind == "text":
            if not isinstance(layer.get("text"), str):
                raise ValueError(f"{prefix}.text must be a string.")
            if not isinstance(layer.get("font_family"), str):
                raise ValueError(f"{prefix}.font_family must be a string.")
            if _finite_number(layer.get("font_size"), f"{prefix}.font_size") <= 0:
                raise ValueError(f"{prefix}.font_size must be greater than zero.")
        else:
            if layer.get("shape") not in {"rectangle", "ellipse"}:
                raise ValueError(f"{prefix}.shape must be rectangle or ellipse.")
            for dimension in ("width", "height"):
                if _finite_number(layer.get(dimension), f"{prefix}.{dimension}") <= 0:
                    raise ValueError(f"{prefix}.{dimension} must be greater than zero.")
            gradient = layer.get("gradient")
            if gradient is not None:
                if not isinstance(gradient, dict):
                    raise ValueError(f"{prefix}.gradient must be an object.")
                _finite_number(gradient.get("angle_degrees"), f"{prefix}.gradient.angle_degrees")
                for stop_name in ("start", "end"):
                    stop = gradient.get(stop_name)
                    if not isinstance(stop, dict):
                        raise ValueError(f"{prefix}.gradient.{stop_name} must be an RGBA object.")
                    for channel in ("r", "g", "b", "a"):
                        value = _finite_number(stop.get(channel), f"{prefix}.gradient.{stop_name}.{channel}")
                        if not 0 <= value <= 1:
                            raise ValueError(f"{prefix}.gradient.{stop_name}.{channel} must be between 0 and 1.")

        motion_path = layer.get("motion_path")
        if motion_path is not None:
            if not isinstance(motion_path, dict):
                raise ValueError(f"{prefix}.motion_path must be an object.")
            segments = motion_path.get("segments")
            if not isinstance(segments, list) or not segments:
                raise ValueError(f"{prefix}.motion_path.segments must be a non-empty array.")
            previous_end_time = None
            previous_end_point = None
            for segment_index, segment in enumerate(segments):
                path_prefix = f"{prefix}.motion_path.segments[{segment_index}]"
                if not isinstance(segment, dict):
                    raise ValueError(f"{path_prefix} must be an object.")
                segment_start = _finite_number(segment.get("start_seconds"), f"{path_prefix}.start_seconds")
                segment_end = _finite_number(segment.get("end_seconds"), f"{path_prefix}.end_seconds")
                if segment_start < 0 or segment_end <= segment_start or segment_end > duration:
                    raise ValueError(f"{path_prefix} time range is invalid.")
                if segment.get("easing", "linear") not in EASINGS:
                    raise ValueError(f"{path_prefix}.easing is unsupported.")
                points = {}
                for point_name in ("start", "control1", "control2", "end"):
                    point = segment.get(point_name)
                    if not isinstance(point, dict):
                        raise ValueError(f"{path_prefix}.{point_name} must be an object.")
                    points[point_name] = {
                        axis: _finite_number(point.get(axis), f"{path_prefix}.{point_name}.{axis}")
                        for axis in ("x", "y")
                    }
                if previous_end_time is not None:
                    if abs(previous_end_time - segment_start) > 1e-9:
                        raise ValueError("Bezier motion path segments must be time-contiguous.")
                    if (
                        abs(previous_end_point["x"] - points["start"]["x"]) > 1e-6
                        or abs(previous_end_point["y"] - points["start"]["y"]) > 1e-6
                    ):
                        raise ValueError("Bezier motion path segments must be position-contiguous.")
                previous_end_time = segment_end
                previous_end_point = points["end"]

        animation = layer.get("animation", {})
        if not isinstance(animation, dict):
            raise ValueError(f"{prefix}.animation must be an object.")
        for channel, track in animation.items():
            if channel not in CHANNELS or not isinstance(track, dict):
                raise ValueError(f"{prefix}.animation contains an unsupported channel.")
            frames = track.get("keyframes", [])
            if not isinstance(frames, list):
                raise ValueError(f"{prefix}.animation.{channel}.keyframes must be an array.")
            previous = -math.inf
            for frame_index, frame in enumerate(frames):
                if not isinstance(frame, dict):
                    raise ValueError(f"{prefix} keyframe {frame_index} must be an object.")
                time = _finite_number(frame.get("time_seconds"), "keyframe.time_seconds")
                value = _finite_number(frame.get("value"), "keyframe.value")
                if time < 0 or time > duration:
                    raise ValueError("Keyframe time must be within the composition duration.")
                if time <= previous:
                    raise ValueError("Keyframe times must be strictly increasing.")
                if frame.get("easing", "linear") not in EASINGS:
                    raise ValueError("Unsupported keyframe easing.")
                if channel == "opacity" and not 0 <= value <= 1:
                    raise ValueError("Opacity keyframe values must be between 0 and 1.")
                previous = time

    for index, layer in enumerate(layers):
        matte = layer.get("track_matte")
        if matte is None:
            continue
        prefix = f"layers[{index}].track_matte"
        if not isinstance(matte, dict):
            raise ValueError(f"{prefix} must be an object.")
        source_id = matte.get("source_layer_id")
        if not isinstance(source_id, str) or not source_id.strip():
            raise ValueError(f"{prefix}.source_layer_id must be a non-empty layer ID.")
        if source_id == layer["id"] or source_id not in ids:
            raise ValueError(f"{prefix}.source_layer_id must reference a different existing layer.")
        if matte.get("mode", "alpha") not in {"alpha", "alpha_inverted", "luma", "luma_inverted"}:
            raise ValueError(f"{prefix}.mode must be alpha, alpha_inverted, luma, or luma_inverted.")


def _read_project(project_path: str) -> tuple[Path, dict[str, Any]]:
    path = _workspace_path(project_path, must_exist=True)
    if path.suffix.lower() != ".json":
        raise ValueError("project_path must point to a .json file.")
    try:
        project = json.loads(path.read_text(encoding="utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise ValueError(f"Could not read project JSON: {exc}") from exc
    _validate_project(project)
    return path, project


def _write_project(path: Path, project: dict[str, Any]) -> None:
    _validate_project(project)
    path.parent.mkdir(parents=True, exist_ok=True)
    payload = json.dumps(project, ensure_ascii=False, indent=2) + "\n"
    temp_name = None
    try:
        with tempfile.NamedTemporaryFile(
            mode="w", encoding="utf-8", dir=path.parent,
            prefix=f".{path.name}.", suffix=".tmp", delete=False
        ) as handle:
            temp_name = handle.name
            handle.write(payload)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(temp_name, path)
    finally:
        if temp_name and os.path.exists(temp_name):
            os.unlink(temp_name)


def _default_transform(x: float, y: float) -> dict[str, float]:
    return {
        "x": x, "y": y, "scale_x": 1.0, "scale_y": 1.0,
        "rotation_degrees": 0.0, "opacity": 1.0,
    }


def _default_fill(r: float, g: float, b: float, a: float) -> dict[str, float]:
    return {"r": r, "g": g, "b": b, "a": a}


@mcp.tool()
def engine_status() -> dict[str, str]:
    """Return the current Motion Engine prototype status."""
    return {
        "name": "Motion Engine",
        "version": "0.1.0",
        "status": "early_prototype",
        "core": "Rust 2D scene data model, validation, and keyframe evaluation",
        "renderer": "CPU PNG frame renderer and FFmpeg-backed MP4 export",
        "mcp_integration": "project creation, layer editing, keyframe editing, validation, and MP4 rendering",
    }


@mcp.tool()
def engine_capabilities() -> dict[str, list[str]]:
    """List implemented core concepts and capabilities not yet available."""
    return {
        "available": [
            "create project JSON with composition settings",
            "add text layers",
            "add rectangle and ellipse layers",
            "set and clear cubic Bezier motion paths",
            "set normal, multiply, screen, add, and overlay layer blending",
            "set and clear rectangle or ellipse alpha masks with adjustable feathering on layers",
            "set per-layer Gaussian blur radius",
            "set and clear per-layer additive outer glow",
            "set and clear colored offset drop shadows on text and shape layers",
            "set and clear alpha, inverted alpha, luma, and inverted luma track mattes using another layer",
            "apply and clear linear gradients on shape layers",
            "set and replace transform-channel keyframes",
            "update static layer transforms",
            "remove layers by unique ID",
            "reorder layers in the composition stack",
            "render a single PNG preview frame",
            "validate schema, timing, colors, transforms, masks, and unique layer IDs",
            "text and shape layers",
            "2D position, scale, rotation, and opacity",
            "linear and eased keyframe interpolation",
            "CPU frame rendering",
            "local MP4 export through FFmpeg",
            "MCP tools for project creation and editing",
        ],
        "not_yet_available": [
            "interactive timeline preview",
            "reorder layers",
            "3D scenes and cameras",
            "color correction, particles, nested track matte dependencies, and advanced compositing",
            "audio tracks and audio mixing",
            "GPU rendering",
        ],
    }


@mcp.tool()
def create_project(
    project_path: str,
    name: str,
    width: int = 1920,
    height: int = 1080,
    fps: float = 30.0,
    duration_seconds: float = 5.0,
    overwrite: bool = False,
) -> dict[str, str]:
    """Create a new empty project JSON file inside the workspace.

    Existing files are never replaced unless overwrite=true is explicitly set.
    """
    path = _workspace_path(project_path, must_exist=False)
    if path.suffix.lower() != ".json":
        raise ValueError("project_path must use the .json extension.")
    if path.exists() and not overwrite:
        raise FileExistsError(f"Project already exists: {project_path}")
    project = {
        "schema_version": SCHEMA_VERSION,
        "name": name,
        "composition": {
            "width": width, "height": height, "fps": fps,
            "duration_seconds": duration_seconds, "layers": [],
        },
    }
    _validate_project(project)
    _write_project(path, project)
    return {"status": "success", "project_path": str(path.relative_to(_workspace()))}


@mcp.tool()
def add_text_layer(
    project_path: str,
    layer_id: str,
    text: str,
    x: float,
    y: float,
    font_size: float = 72.0,
    font_family: str = "Arial",
    start_seconds: float = 0.0,
    end_seconds: float | None = None,
    r: float = 1.0,
    g: float = 1.0,
    b: float = 1.0,
    a: float = 1.0,
) -> dict[str, str]:
    """Add a text layer. Position x/y is the text origin in composition pixels."""
    path, project = _read_project(project_path)
    duration = project["composition"]["duration_seconds"]
    layer = {
        "kind": "text", "id": layer_id, "text": text,
        "font_family": font_family, "font_size": font_size,
        "fill": _default_fill(r, g, b, a),
        "start_seconds": start_seconds,
        "end_seconds": duration if end_seconds is None else end_seconds,
        "transform": _default_transform(x, y), "animation": {},
    }
    project["composition"]["layers"].append(layer)
    _write_project(path, project)
    return {"status": "success", "layer_id": layer_id}


@mcp.tool()
def add_shape_layer(
    project_path: str,
    layer_id: str,
    shape: str,
    x: float,
    y: float,
    width: float,
    height: float,
    start_seconds: float = 0.0,
    end_seconds: float | None = None,
    r: float = 1.0,
    g: float = 1.0,
    b: float = 1.0,
    a: float = 1.0,
) -> dict[str, str]:
    """Add a rectangle or ellipse. x/y is its center in composition pixels."""
    if shape not in {"rectangle", "ellipse"}:
        raise ValueError("shape must be 'rectangle' or 'ellipse'.")
    path, project = _read_project(project_path)
    duration = project["composition"]["duration_seconds"]
    layer = {
        "kind": "shape", "id": layer_id, "shape": shape,
        "width": width, "height": height,
        "fill": _default_fill(r, g, b, a),
        "start_seconds": start_seconds,
        "end_seconds": duration if end_seconds is None else end_seconds,
        "transform": _default_transform(x, y), "animation": {},
    }
    project["composition"]["layers"].append(layer)
    _write_project(path, project)
    return {"status": "success", "layer_id": layer_id}


@mcp.tool()
def set_linear_gradient(
    project_path: str,
    layer_id: str,
    start_r: float,
    start_g: float,
    start_b: float,
    end_r: float,
    end_g: float,
    end_b: float,
    angle_degrees: float = 0.0,
    start_a: float = 1.0,
    end_a: float = 1.0,
) -> dict[str, str]:
    """Apply a linear gradient to a rectangle or ellipse layer.

    Color channels are normalized from 0 to 1. Angle 0 is left-to-right;
    90 is top-to-bottom. Existing solid fill is retained as the fallback.
    """
    path, project = _read_project(project_path)
    layer = next(
        (item for item in project["composition"]["layers"] if item["id"] == layer_id),
        None,
    )
    if layer is None:
        raise ValueError(f"Layer not found: {layer_id}")
    if layer["kind"] != "shape":
        raise ValueError("Linear gradients are currently supported only on shape layers.")
    layer["gradient"] = {
        "start": _default_fill(start_r, start_g, start_b, start_a),
        "end": _default_fill(end_r, end_g, end_b, end_a),
        "angle_degrees": _finite_number(angle_degrees, "angle_degrees"),
    }
    _write_project(path, project)
    return {"status": "success", "layer_id": layer_id, "gradient": "linear"}


@mcp.tool()
def clear_gradient(project_path: str, layer_id: str) -> dict[str, str]:
    """Remove a shape layer's gradient and return it to its solid fill."""
    path, project = _read_project(project_path)
    layer = next(
        (item for item in project["composition"]["layers"] if item["id"] == layer_id),
        None,
    )
    if layer is None:
        raise ValueError(f"Layer not found: {layer_id}")
    if layer["kind"] != "shape":
        raise ValueError("Gradients are currently supported only on shape layers.")
    layer.pop("gradient", None)
    _write_project(path, project)
    return {"status": "success", "layer_id": layer_id, "gradient": "cleared"}


@mcp.tool()
def set_blend_mode(
    project_path: str,
    layer_id: str,
    blend_mode: str,
) -> dict[str, str]:
    """Set a layer blend mode: normal, multiply, screen, add, or overlay."""
    if blend_mode not in BLEND_MODES:
        raise ValueError(f"blend_mode must be one of: {', '.join(sorted(BLEND_MODES))}.")
    path, project = _read_project(project_path)
    layer = next(
        (item for item in project["composition"]["layers"] if item["id"] == layer_id),
        None,
    )
    if layer is None:
        raise ValueError(f"Layer not found: {layer_id}")
    layer["blend_mode"] = blend_mode
    _write_project(path, project)
    return {"status": "success", "layer_id": layer_id, "blend_mode": blend_mode}


@mcp.tool()
def set_track_matte(
    project_path: str,
    layer_id: str,
    source_layer_id: str,
    mode: str = "alpha",
) -> dict[str, Any]:
    """Use another layer as an alpha or luminance matte for this layer.

    Supported modes: alpha, alpha_inverted, luma, and luma_inverted.
    The matte source is used as a control layer and is hidden from final output.
    """
    if mode not in {"alpha", "alpha_inverted", "luma", "luma_inverted"}:
        raise ValueError("mode must be alpha, alpha_inverted, luma, or luma_inverted.")
    if not isinstance(source_layer_id, str) or not source_layer_id.strip():
        raise ValueError("source_layer_id must be a non-empty layer ID.")
    path, project = _read_project(project_path)
    layers = project["composition"]["layers"]
    target = next((item for item in layers if item["id"] == layer_id), None)
    source = next((item for item in layers if item["id"] == source_layer_id), None)
    if target is None:
        raise ValueError(f"Target layer not found: {layer_id}")
    if source is None:
        raise ValueError(f"Matte source layer not found: {source_layer_id}")
    if layer_id == source_layer_id:
        raise ValueError("A layer cannot use itself as its track matte.")
    target["track_matte"] = {"source_layer_id": source_layer_id, "mode": mode}
    _write_project(path, project)
    return {"status": "success", "layer_id": layer_id, "track_matte": target["track_matte"]}


@mcp.tool()
def clear_track_matte(project_path: str, layer_id: str) -> dict[str, str]:
    """Remove the track matte reference from a text or shape layer."""
    path, project = _read_project(project_path)
    target = next(
        (item for item in project["composition"]["layers"] if item["id"] == layer_id),
        None,
    )
    if target is None:
        raise ValueError(f"Layer not found: {layer_id}")
    target.pop("track_matte", None)
    _write_project(path, project)
    return {"status": "success", "layer_id": layer_id, "track_matte": "cleared"}


@mcp.tool()
def set_drop_shadow(
    project_path: str,
    layer_id: str,
    offset_x: float = 8.0,
    offset_y: float = 8.0,
    blur_radius: float = 8.0,
    r: float = 0.0,
    g: float = 0.0,
    b: float = 0.0,
    a: float = 0.65,
) -> dict[str, Any]:
    """Set a colored drop shadow with pixel offsets and Gaussian blur.

    Shadow offsets must be within -10000..10000 pixels; blur radius is 0..64.
    Color channels are normalized RGBA values from 0 to 1.
    """
    numeric_x = _finite_number(offset_x, "offset_x")
    numeric_y = _finite_number(offset_y, "offset_y")
    numeric_blur = _finite_number(blur_radius, "blur_radius")
    if abs(numeric_x) > 10_000 or abs(numeric_y) > 10_000:
        raise ValueError("Shadow offsets must be within -10000..10000 pixels.")
    if not 0.0 <= numeric_blur <= 64.0:
        raise ValueError("blur_radius must be between 0 and 64 pixels.")
    color = {channel: _finite_number(value, channel) for channel, value in
             (("r", r), ("g", g), ("b", b), ("a", a))}
    if any(not 0.0 <= value <= 1.0 for value in color.values()):
        raise ValueError("Shadow color channels must be between 0 and 1.")
    path, project = _read_project(project_path)
    layer = next(
        (item for item in project["composition"]["layers"] if item["id"] == layer_id),
        None,
    )
    if layer is None:
        raise ValueError(f"Layer not found: {layer_id}")
    layer["drop_shadow"] = {
        "color": color,
        "offset_x": numeric_x,
        "offset_y": numeric_y,
        "blur_radius": numeric_blur,
    }
    _write_project(path, project)
    return {"status": "success", "layer_id": layer_id, "drop_shadow": layer["drop_shadow"]}


@mcp.tool()
def clear_drop_shadow(project_path: str, layer_id: str) -> dict[str, str]:
    """Remove the drop shadow from a text or shape layer."""
    path, project = _read_project(project_path)
    layer = next(
        (item for item in project["composition"]["layers"] if item["id"] == layer_id),
        None,
    )
    if layer is None:
        raise ValueError(f"Layer not found: {layer_id}")
    layer.pop("drop_shadow", None)
    _write_project(path, project)
    return {"status": "success", "layer_id": layer_id, "drop_shadow": "cleared"}


@mcp.tool()
def set_glow(
    project_path: str,
    layer_id: str,
    radius: float,
) -> dict[str, Any]:
    """Set an additive outer glow radius in pixels; use 0 to disable it.

    Glow inherits the layer's fill/gradient colors and is generated from its
    alpha silhouette. Radius must be between 0 and 64 pixels.
    """
    numeric_radius = _finite_number(radius, "radius")
    if not 0.0 <= numeric_radius <= 64.0:
        raise ValueError("radius must be between 0 and 64 pixels.")
    path, project = _read_project(project_path)
    layer = next(
        (item for item in project["composition"]["layers"] if item["id"] == layer_id),
        None,
    )
    if layer is None:
        raise ValueError(f"Layer not found: {layer_id}")
    layer["glow_radius"] = numeric_radius
    _write_project(path, project)
    return {"status": "success", "layer_id": layer_id, "glow_radius": numeric_radius}


@mcp.tool()
def clear_glow(project_path: str, layer_id: str) -> dict[str, str]:
    """Remove the outer glow from a text or shape layer."""
    path, project = _read_project(project_path)
    layer = next(
        (item for item in project["composition"]["layers"] if item["id"] == layer_id),
        None,
    )
    if layer is None:
        raise ValueError(f"Layer not found: {layer_id}")
    layer.pop("glow_radius", None)
    _write_project(path, project)
    return {"status": "success", "layer_id": layer_id, "glow": "cleared"}


@mcp.tool()
def set_gaussian_blur(
    project_path: str,
    layer_id: str,
    radius: float,
) -> dict[str, Any]:
    """Set a layer's Gaussian blur sigma in pixels; use 0 to disable blur."""
    numeric_radius = _finite_number(radius, "radius")
    if not 0.0 <= numeric_radius <= 64.0:
        raise ValueError("radius must be between 0 and 64 pixels.")
    path, project = _read_project(project_path)
    layer = next(
        (item for item in project["composition"]["layers"] if item["id"] == layer_id),
        None,
    )
    if layer is None:
        raise ValueError(f"Layer not found: {layer_id}")
    layer["blur_radius"] = numeric_radius
    _write_project(path, project)
    return {
        "status": "success",
        "layer_id": layer_id,
        "blur_radius": numeric_radius,
    }


@mcp.tool()
def set_alpha_mask(
    project_path: str,
    layer_id: str,
    mask_shape: str,
    x: float,
    y: float,
    width: float,
    height: float,
    inverted: bool = False,
    feather: float = 0.0,
) -> dict[str, Any]:
    """Set a rectangle or ellipse alpha mask in layer-local coordinates.

    Pixels inside the mask are visible; set inverted=true to keep pixels
    outside the mask. Feather softens the edge from 0 to 256 local pixels.
    The mask follows the layer's transform and animation.
    """
    if mask_shape not in {"rectangle", "ellipse"}:
        raise ValueError("mask_shape must be rectangle or ellipse.")
    if not isinstance(inverted, bool):
        raise ValueError("inverted must be a boolean.")
    mask = {
        "shape": mask_shape,
        "x": _finite_number(x, "x"),
        "y": _finite_number(y, "y"),
        "width": _finite_number(width, "width"),
        "height": _finite_number(height, "height"),
        "inverted": inverted,
        "feather": _finite_number(feather, "feather"),
    }
    if mask["width"] <= 0 or mask["height"] <= 0:
        raise ValueError("mask width and height must be greater than zero.")
    if not 0 <= mask["feather"] <= 256:
        raise ValueError("feather must be between 0 and 256 pixels.")
    path, project = _read_project(project_path)
    layer = next(
        (item for item in project["composition"]["layers"] if item["id"] == layer_id),
        None,
    )
    if layer is None:
        raise ValueError(f"Layer not found: {layer_id}")
    layer["mask"] = mask
    _write_project(path, project)
    return {"status": "success", "layer_id": layer_id, "mask": mask}


@mcp.tool()
def clear_alpha_mask(project_path: str, layer_id: str) -> dict[str, str]:
    """Remove the alpha mask from a text or shape layer."""
    path, project = _read_project(project_path)
    layer = next(
        (item for item in project["composition"]["layers"] if item["id"] == layer_id),
        None,
    )
    if layer is None:
        raise ValueError(f"Layer not found: {layer_id}")
    layer.pop("mask", None)
    _write_project(path, project)
    return {"status": "success", "layer_id": layer_id, "mask": "cleared"}


@mcp.tool()
def set_bezier_motion_path(
    project_path: str,
    layer_id: str,
    segments: list[dict[str, Any]],
) -> dict[str, Any]:
    """Set one or more continuous cubic Bezier segments on a text or shape layer.

    Each segment has start_seconds, end_seconds, start, control1, control2,
    end, and optional easing. Each point is an object with x and y pixel
    coordinates. Adjacent segments must meet in both time and position.
    The path controls layer position and takes precedence over x/y keyframes.
    """
    path, project = _read_project(project_path)
    layer = next(
        (item for item in project["composition"]["layers"] if item["id"] == layer_id),
        None,
    )
    if layer is None:
        raise ValueError(f"Layer not found: {layer_id}")
    layer["motion_path"] = {"segments": segments}
    _write_project(path, project)
    return {
        "status": "success",
        "layer_id": layer_id,
        "segment_count": len(segments),
    }


@mcp.tool()
def clear_motion_path(project_path: str, layer_id: str) -> dict[str, str]:
    """Remove a layer's Bezier motion path and restore its regular x/y animation."""
    path, project = _read_project(project_path)
    layer = next(
        (item for item in project["composition"]["layers"] if item["id"] == layer_id),
        None,
    )
    if layer is None:
        raise ValueError(f"Layer not found: {layer_id}")
    layer.pop("motion_path", None)
    _write_project(path, project)
    return {"status": "success", "layer_id": layer_id, "motion_path": "cleared"}


@mcp.tool()
def set_keyframe(
    project_path: str,
    layer_id: str,
    channel: str,
    time_seconds: float,
    value: float,
    easing: str = "linear",
) -> dict[str, str]:
    """Insert or replace one transform keyframe for a layer and channel.

    Channels: x, y, scale_x, scale_y, rotation_degrees, opacity.
    A keyframe at the same time is replaced; other keyframes are preserved.
    """
    if channel not in CHANNELS:
        raise ValueError(f"channel must be one of: {', '.join(sorted(CHANNELS))}")
    if easing not in EASINGS:
        raise ValueError(f"easing must be one of: {', '.join(sorted(EASINGS))}")
    path, project = _read_project(project_path)
    layer = next(
        (item for item in project["composition"]["layers"] if item["id"] == layer_id),
        None,
    )
    if layer is None:
        raise ValueError(f"Layer not found: {layer_id}")
    animation = layer.setdefault("animation", {})
    track = animation.setdefault(channel, {"keyframes": []})
    frames = track.setdefault("keyframes", [])
    target_time = _finite_number(time_seconds, "time_seconds")
    replacement = {
        "time_seconds": target_time,
        "value": value,
        "easing": easing,
    }
    for index, frame in enumerate(frames):
        if frame.get("time_seconds") == target_time:
            frames[index] = replacement
            break
    else:
        frames.append(replacement)
    frames.sort(key=lambda frame: frame["time_seconds"])
    _write_project(path, project)
    return {
        "status": "success", "layer_id": layer_id,
        "channel": channel, "time_seconds": str(target_time),
    }


@mcp.tool()
def validate_project(project_path: str) -> dict[str, Any]:
    """Validate a project JSON file without changing it."""
    path, project = _read_project(project_path)
    return {
        "status": "valid",
        "project_path": str(path.relative_to(_workspace())),
        "layer_count": len(project["composition"]["layers"]),
        "schema_version": project["schema_version"],
    }


@mcp.tool()
def set_transform(
    project_path: str,
    layer_id: str,
    channel: str,
    value: float,
) -> dict[str, str]:
    """Set a layer's base transform value (not its animated keyframes)."""
    if channel not in CHANNELS:
        raise ValueError(f"channel must be one of: {', '.join(sorted(CHANNELS))}")
    numeric_value = _finite_number(value, "value")
    if channel == "opacity" and not 0 <= numeric_value <= 1:
        raise ValueError("opacity must be between 0 and 1.")
    path, project = _read_project(project_path)
    layer = next((item for item in project["composition"]["layers"] if item["id"] == layer_id), None)
    if layer is None:
        raise ValueError(f"Layer not found: {layer_id}")
    layer["transform"][channel] = numeric_value
    _write_project(path, project)
    return {"status": "success", "layer_id": layer_id, "channel": channel}


def _reorder_layer(project: dict[str, Any], layer_id: str, target_index: int) -> None:
    """Move a layer to a zero-based composition stack index."""
    layers = project["composition"]["layers"]
    if isinstance(target_index, bool) or not isinstance(target_index, int):
        raise ValueError("target_index must be an integer.")
    if target_index < 0 or target_index >= len(layers):
        raise ValueError(f"target_index must be between 0 and {len(layers) - 1}.")
    source_index = next(
        (index for index, layer in enumerate(layers) if layer["id"] == layer_id),
        None,
    )
    if source_index is None:
        raise ValueError(f"Layer not found: {layer_id}")
    layer = layers.pop(source_index)
    layers.insert(target_index, layer)


@mcp.tool()
def reorder_layer(project_path: str, layer_id: str, target_index: int) -> dict[str, Any]:
    """Move a layer within the composition stack; index 0 is the backmost layer."""
    path, project = _read_project(project_path)
    _reorder_layer(project, layer_id, target_index)
    _write_project(path, project)
    return {
        "status": "success",
        "layer_id": layer_id,
        "target_index": target_index,
        "layer_order": [layer["id"] for layer in project["composition"]["layers"]],
    }


@mcp.tool()
def remove_layer(project_path: str, layer_id: str) -> dict[str, str]:
    """Remove a layer by its unique ID. This edit is permanent in the project file."""
    path, project = _read_project(project_path)
    layers = project["composition"]["layers"]
    remaining = [layer for layer in layers if layer["id"] != layer_id]
    if len(remaining) == len(layers):
        raise ValueError(f"Layer not found: {layer_id}")
    project["composition"]["layers"] = remaining
    _write_project(path, project)
    return {"status": "success", "removed_layer_id": layer_id}


@mcp.tool()
def preview_project(
    project_path: str,
    output_path: str,
    font_path: str,
    time_seconds: float = 0.0,
    overwrite: bool = False,
) -> dict[str, str]:
    """Render one frame from a project to PNG for visual inspection."""
    project_path_obj, data = _read_project(project_path)
    font = _workspace_path(font_path, must_exist=True)
    output = _workspace_path(output_path, must_exist=False)
    if output.suffix.lower() != ".png":
        raise ValueError("output_path must use the .png extension.")
    if output in (project_path_obj, font):
        raise ValueError("Output path must be different from project and font files.")
    if output.exists() and not overwrite:
        raise FileExistsError(f"Preview already exists: {output_path}")
    time_value = _finite_number(time_seconds, "time_seconds")
    duration = data["composition"]["duration_seconds"]
    if time_value < 0 or time_value >= duration:
        raise ValueError("time_seconds must be within the composition duration.")
    output.parent.mkdir(parents=True, exist_ok=True)
    command = [
        _renderer_executable(), "--project", str(project_path_obj),
        "--output", str(output), "--font", str(font),
        "--preview", "--time", str(time_value),
    ]
    if overwrite:
        command.append("--overwrite")
    try:
        result = subprocess.run(
            command, cwd=_workspace(), capture_output=True,
            text=True, timeout=RENDER_TIMEOUT_SECONDS, check=False,
        )
    except subprocess.TimeoutExpired:
        raise TimeoutError("PNG preview exceeded the render time limit.")
    if result.returncode != 0:
        details = result.stderr or result.stdout or "Preview renderer failed without details"
        raise RuntimeError(details[-4000:])
    return {
        "status": "success",
        "output_path": str(output.relative_to(_workspace())),
        "time_seconds": str(time_value),
        "message": result.stdout.strip() or "Preview rendered successfully.",
    }


@mcp.tool()
def render_project(
    project_path: str,
    output_path: str,
    font_path: str,
    overwrite: bool = False,
) -> dict[str, str]:
    """Render a validated project JSON file to MP4 using the local Motion Engine.

    All paths must be relative to MOTION_ENGINE_WORKSPACE. The project and font
    must already exist. Output is restricted to the same workspace. Existing
    outputs are not replaced unless overwrite=true is explicitly supplied.
    """
    project, _data = _read_project(project_path)
    font = _workspace_path(font_path, must_exist=True)
    output = _workspace_path(output_path, must_exist=False)
    if output.suffix.lower() != ".mp4":
        raise ValueError("output_path must use the .mp4 extension.")
    if output in (project, font):
        raise ValueError("Output path must be different from project and font files.")
    output.parent.mkdir(parents=True, exist_ok=True)

    command = [
        _renderer_executable(),
        "--project", str(project),
        "--output", str(output),
        "--font", str(font),
    ]
    ffmpeg = os.environ.get("MOTION_FFMPEG_BIN")
    if ffmpeg:
        command.extend(["--ffmpeg", ffmpeg])
    if overwrite:
        command.append("--overwrite")

    try:
        result = subprocess.run(
            command, cwd=_workspace(), capture_output=True,
            text=True, timeout=RENDER_TIMEOUT_SECONDS, check=False,
        )
    except subprocess.TimeoutExpired:
        raise TimeoutError(
            f"Render exceeded the {RENDER_TIMEOUT_SECONDS // 60}-minute time limit."
        )
    if result.returncode != 0:
        details = result.stderr or result.stdout or "Renderer failed without details"
        raise RuntimeError(details[-4000:])
    return {
        "status": "success",
        "output_path": str(output.relative_to(_workspace())),
        "message": result.stdout.strip() or "Render completed successfully.",
    }


def main() -> None:
    """Run the MCP server over stdio for local MCP clients."""
    mcp.run()


if __name__ == "__main__":
    main()
