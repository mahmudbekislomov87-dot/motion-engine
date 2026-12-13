"""MCP interface for the local Motion Engine prototype.

Set MOTION_ENGINE_WORKSPACE to the directory in which the agent may read
project/font files and write rendered outputs. The renderer executable must
be built and available on PATH, or configured via MOTION_RENDER_BIN.
"""

import os
import shutil
import subprocess
from pathlib import Path

from mcp.server.fastmcp import FastMCP

mcp = FastMCP(
    "Motion Engine",
    instructions=(
        "You control a local Motion Engine prototype. The current MCP workflow "
        "can render an existing project JSON file to MP4. Project creation and "
        "editing tools are not available yet. Use paths relative to the configured "
        "workspace and never claim that unsupported effects or 3D features exist."
    ),
)

RENDER_TIMEOUT_SECONDS = 30 * 60


def _workspace() -> Path:
    root = Path(os.environ.get("MOTION_ENGINE_WORKSPACE", os.getcwd())).resolve()
    root.mkdir(parents=True, exist_ok=True)
    return root


def _workspace_path(relative_path: str, *, must_exist: bool) -> Path:
    root = _workspace()
    candidate = (root / relative_path).resolve()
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


@mcp.tool()
def engine_status() -> dict[str, str]:
    """Return the current Motion Engine prototype status."""
    return {
        "name": "Motion Engine",
        "version": "0.1.0",
        "status": "early_prototype",
        "core": "Rust 2D scene data model, validation, and keyframe evaluation",
        "renderer": "CPU PNG frame renderer and FFmpeg-backed MP4 export",
        "mcp_integration": "local render_project tool available; scene editing bridge pending",
    }


@mcp.tool()
def engine_capabilities() -> dict[str, list[str]]:
    """List implemented core concepts and capabilities not yet available."""
    return {
        "available": [
            "text layers",
            "rectangle and ellipse shape layers",
            "2D position, scale, rotation, and opacity",
            "linear and eased keyframe interpolation",
            "project validation in the Rust core",
            "CPU frame rendering",
            "local MP4 export through FFmpeg",
            "MCP render_project tool for existing project JSON files",
        ],
        "not_yet_available": [
            "MCP tools to create or edit scenes and keyframes",
            "interactive timeline preview",
            "3D scenes and cameras",
            "VFX, masks, and advanced compositing",
            "audio tracks and audio mixing",
            "GPU rendering",
        ],
    }


@mcp.tool()
def render_project(
    project_path: str,
    output_path: str,
    font_path: str,
    overwrite: bool = False,
) -> dict[str, str]:
    """Render a project JSON file to MP4 using the local Motion Engine.

    All paths must be relative to MOTION_ENGINE_WORKSPACE. The project and font
    must already exist. Output is restricted to the same workspace. Existing
    outputs are not replaced unless overwrite=true is explicitly supplied.
    """
    project = _workspace_path(project_path, must_exist=True)
    font = _workspace_path(font_path, must_exist=True)
    output = _workspace_path(output_path, must_exist=False)

    if project.suffix.lower() != ".json":
        raise ValueError("project_path must point to a .json project file.")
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
            command,
            cwd=_workspace(),
            capture_output=True,
            text=True,
            timeout=RENDER_TIMEOUT_SECONDS,
            check=False,
        )
    except subprocess.TimeoutExpired:
        raise TimeoutError(
            f"Render exceeded the {RENDER_TIMEOUT_SECONDS // 60}-minute time limit."
        )

    if result.returncode != 0:
        details = (result.stderr or result.stdout or "Renderer failed without details")
        raise RuntimeError(details[-4000:])

    return {
        "status": "success",
        "output_path": str(output.relative_to(_workspace())),
        "message": (result.stdout.strip() or "Render completed successfully."),
    }


def main() -> None:
    """Run the MCP server over stdio for local MCP clients."""
    mcp.run()


if __name__ == "__main__":
    main()
