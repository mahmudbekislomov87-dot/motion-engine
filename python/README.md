# Motion Engine MCP

Python MCP server for the local Motion Engine.

Install from the repository root with:

```powershell
pip install -e .\python
```

The MCP server exposes project creation, text and shape layer editing, transform
and keyframe editing, validation, PNG preview, and MP4 rendering. The Rust
renderer executable must be built separately and configured through
`MOTION_RENDER_BIN` or available on PATH.

See the repository-level README and `docs/FIRST_RENDER.md` for architecture,
build instructions, workspace configuration, and current feature limitations.
