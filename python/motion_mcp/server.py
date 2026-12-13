"""MCP server entry point for Motion Engine.

The first milestone exposes a health/status tool only. Scene editing tools will
be added when the project format and Rust/Python bridge are implemented.
"""

from mcp.server.fastmcp import FastMCP

mcp = FastMCP(
    "Motion Engine",
    instructions=(
        "You are connected to the early Motion Engine prototype. "
        "Only report capabilities that are actually exposed by its tools."
    ),
)


@mcp.tool()
def engine_status() -> dict[str, str]:
    """Return the current Motion Engine prototype status."""
    return {
        "name": "Motion Engine",
        "version": "0.1.0",
        "status": "prototype",
        "available_capabilities": "project data model and validation are being developed",
        "not_yet_available": "video rendering, 3D rendering, VFX, compositing, audio",
    }


def main() -> None:
    """Run the MCP server over stdio for local MCP clients."""
    mcp.run()


if __name__ == "__main__":
    main()
