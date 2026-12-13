# Motion Engine for Claude Desktop (Windows)

The goal of this package is a one-time installation: users do not need to install
Python, Rust, or clone the source repository. The packaged MCP server and Rust
renderer run locally; project files are stored in Documents\MotionEngine.

## Maintainer release process

1. Publish a GitHub Release.
2. The `.github/workflows/desktop-release.yml` workflow builds
   `MotionEngine-Windows-x64.zip` and attaches it to that release.
3. The installer downloads that release asset and configures Claude Desktop.

The workflow can also be run manually from Actions. A manual run produces a
downloadable workflow artifact but does not publish a GitHub Release.

## User installation

Run this in PowerShell:

```powershell
irm https://raw.githubusercontent.com/mahmudbekislomov87-dot/motion-engine/main/packaging/windows/install.ps1 | iex
```

Then restart Claude Desktop. The installer adds or replaces only the
`motion-engine` entry under `mcpServers`; other MCP server entries are kept.

To install files without editing Claude Desktop configuration:

```powershell
& .\install.ps1 -SkipClaudeConfig
```

## Runtime requirements and current limitations

- Windows x64.
- Claude Desktop installed.
- FFmpeg installed and available on PATH for MP4 encoding. The installer does
  not download or redistribute FFmpeg.
- A TTF/OTF font file must be available inside the Motion Engine workspace for
  rendering. Supply its workspace-relative path to the render tool.
- This is a local MCP integration, not a cloud service. Rendering uses the
  user's computer.
- The current renderer is an early CPU-based 2D renderer, not an After Effects
  replacement. The package workflow and end-to-end Claude Desktop connection
  must pass real release testing before the package is described as production
  ready.

## Uninstall

Quit Claude Desktop, remove the `motion-engine` entry from
`%APPDATA%\Claude\claude_desktop_config.json`, then delete
`%LOCALAPPDATA%\Programs\MotionEngine` and the
`Documents\MotionEngine` workspace if it is no longer needed.
