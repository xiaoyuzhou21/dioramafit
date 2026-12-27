# Security Policy

## Reporting a vulnerability

Please report security issues privately through GitHub's
**Private Vulnerability Reporting**: open the repository's
**Security** tab and choose **Report a vulnerability**.
That keeps the report confidential until a fix is available.
Please do not open a public issue for security problems.

## Supported versions

Only the latest release receives security fixes.

## Security notes

- dioramafit has **zero dependencies** and forbids unsafe code
  (`#![forbid(unsafe_code)]`), which keeps the supply-chain and
  memory-safety surface minimal.
- The MCP server only writes to output paths the caller explicitly
  specifies: the `diorama_generate` tool has no default output
  location and rejects unknown arguments. The CLI, by contrast, has
  documented default outputs — `diorama.glb` plus its `diorama.png`
  preview in the working directory — unless the caller passes
  `-o/--out`, `--preview`, or `--no-preview`.
- All parameters are validated before any file is written, and
  outputs are produced via temporary files renamed into place, so a
  failed or invalid request leaves no partial files.
- Generation is fully deterministic and offline: no network access,
  no telemetry, no timestamps embedded in output files.
