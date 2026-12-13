"""MCP server entry point for Motion Engine.

The server currently reports prototype capabilities. Editing and rendering tools
will be enabled after the Python-to-Rust engine bridge is implemented.
"""

from mcp.server.fastmcp import FastMCP

mcp = FastMCP(
    "Motion Engine",
    instructions=(
        "You are connected to the early Motion Engine prototype. "
        "Do not claim that scene editing or rendering tools are available "
        "unless they are explicitly exposed by this server."
    ),
)


@mcp.tool()
def engine_status() -> dict[str, str]:
    """Return the current Motion Engine prototype status."""
    return {
        "name": "Motion Engine",
        "version": "0.1.0",
        "status": "early_prototype",
        "core": "Rust 2D scene data model and keyframe evaluation are implemented",
        "mcp_integration": "status reporting only; engine editing bridge is pending",
        "rendering": "not implemented",
    }


@mcp.tool()
def engine_capabilities() -> dict[str, list[str]]:
    """List implemented core concepts and capabilities not yet available."""
    return {
        "core_model": [
            "text layers",
            "rectangle and ellipse shape layers",
            "2D position, scale, rotation, and opacity",
            "scalar keyframes",
            "linear and eased interpolation",
            "project validation",
            "JSON serialization data model",
        ],
        "not_yet_available": [
            "visual preview renderer",
            "MP4 or MOV rendering",
            "3D scenes and cameras",
            "VFX and compositing",
            "MCP scene editing tools",
        ],
    }


def main() -> None:
    """Run the MCP server over stdio for local MCP clients."""
    mcp.run()


if __name__ == "__main__":
    main()
