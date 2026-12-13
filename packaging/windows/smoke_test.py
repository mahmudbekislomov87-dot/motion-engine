"""Smoke-test the frozen Windows MCP executable through the MCP stdio client."""
from __future__ import annotations

import asyncio
import os
import sys
import tempfile
from pathlib import Path

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client


async def main() -> None:
    executable = Path(sys.argv[1]).resolve()
    if not executable.is_file():
        raise SystemExit(f"MCP executable not found: {executable}")

    with tempfile.TemporaryDirectory(prefix="motion-engine-smoke-") as workspace:
        env = os.environ.copy()
        env["MOTION_ENGINE_WORKSPACE"] = workspace
        env["MOTION_RENDER_BIN"] = str(executable.with_name("motion-render.exe"))

        params = StdioServerParameters(
            command=str(executable),
            args=[],
            env=env,
        )
        async with stdio_client(params) as (read_stream, write_stream):
            async with ClientSession(read_stream, write_stream) as session:
                await session.initialize()
                result = await session.list_tools()
                names = {tool.name for tool in result.tools}
                required = {
                    "engine_status",
                    "engine_capabilities",
                    "create_project",
                    "validate_project",
                    "preview_project",
                    "render_project",
                }
                missing = sorted(required - names)
                if missing:
                    raise SystemExit(
                        "Frozen MCP server is missing expected tools: "
                        + ", ".join(missing)
                    )
                status = await session.call_tool("engine_status", {})
                if status.isError:
                    raise SystemExit("engine_status tool call failed.")
                capabilities = await session.call_tool("engine_capabilities", {})
                if capabilities.isError:
                    raise SystemExit("engine_capabilities tool call failed.")

                created = await session.call_tool(
                    "create_project",
                    {
                        "project_path": "smoke-test.json",
                        "name": "Windows package smoke test",
                        "width": 640,
                        "height": 360,
                        "fps": 30,
                        "duration_seconds": 2,
                    },
                )
                if created.isError:
                    raise SystemExit("create_project tool call failed.")

                validated = await session.call_tool(
                    "validate_project",
                    {"project_path": "smoke-test.json"},
                )
                if validated.isError:
                    raise SystemExit("validate_project tool call failed.")

                print(
                    "MCP smoke test passed: "
                    f"{len(names)} tools discovered; status, capabilities, "
                    "project creation, and validation calls succeeded."
                )


if __name__ == "__main__":
    asyncio.run(main())
