"""Frozen-app entry point for the Motion Engine desktop MCP package."""
from __future__ import annotations

import os
import sys
from pathlib import Path


def main() -> None:
    # In a PyInstaller one-folder build, the renderer is shipped beside this
    # executable. In source mode, use the normal PATH lookup.
    if getattr(sys, "frozen", False):
        app_dir = Path(sys.executable).resolve().parent
        renderer_name = "motion-render.exe" if os.name == "nt" else "motion-render"
        renderer = app_dir / renderer_name
        if renderer.is_file():
            os.environ["MOTION_RENDER_BIN"] = str(renderer)

    documents = Path.home() / "Documents"
    default_workspace = documents / "MotionEngine"
    workspace = Path(os.environ.get("MOTION_ENGINE_WORKSPACE", default_workspace))
    workspace.mkdir(parents=True, exist_ok=True)
    os.environ["MOTION_ENGINE_WORKSPACE"] = str(workspace)

    from motion_mcp.server import main as server_main

    server_main()


if __name__ == "__main__":
    main()
