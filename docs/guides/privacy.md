# Privacy policy

Effective 2026-12-14. Applies to the ferraus command-line program, its MCP server, the
`ferraus-plughost-vst3` and `ferraus-engrave` helpers, the official packages and container
images, and this documentation site. ferraus is open-source software maintained by Sunday Ikpe
([djynnius](https://github.com/djynnius)); there is no ferraus service or account.

## The short version

- ferraus runs on your machine. Your audio, MIDI, scores and settings are processed locally
  and are never uploaded, sent to the maintainer, or shared with anyone.
- ferraus has **no telemetry**: no usage statistics, crash reports, analytics, identifiers or
  "phone home" checks.
- It connects to the internet only when you ask it to download something (a model, a sound,
  FFmpeg, a GPU provider, an update). `--offline` turns all of that off.

## What ferraus stores, and where

Everything stays on your disk, in places you choose or that are listed here.

| What | Where | How to remove it |
|---|---|---|
| Output files (audio, MIDI, MusicXML, reports) | the paths you give with `-o` (MCP: inside the `--allow` folders) | delete them |
| Provenance sidecars (`<output>.ferraus.json`) | next to each output | delete them; `--no-sidecar` or `output.sidecar = false` stops writing them |
| Pipeline stage cache (intermediate audio) | the cache folder, `pipeline/` | `ferraus pipeline prune`, or delete the folder |
| Downloaded models, GPU providers, FFmpeg | the cache folder, `models/`, `providers/`, `tools/` | `ferraus models rm` / `models prune`, or delete the folder |
| Installed sounds (instruments, soundfonts) | the data folder, `sounds/` | `ferraus sounds remove` |
| Background job records (`--async`, MCP jobs) | the data folder, `jobs/` | delete the folder |
| Settings and presets | the config folder (`config.toml`, `presets/`) | delete them |

Folders by platform (`ferraus doctor` prints the ones in use; `FERRAUS_HOME` moves cache and
data, `FERRAUS_CONFIG` moves the config file):

| | Config | Cache | Data |
|---|---|---|---|
| macOS | `~/Library/Application Support/ferraus` | `~/Library/Caches/ferraus` | `~/Library/Application Support/ferraus/data` |
| Linux | `$XDG_CONFIG_HOME/ferraus` (`~/.config/ferraus`) | `$XDG_CACHE_HOME/ferraus` (`~/.cache/ferraus`) | `$XDG_DATA_HOME/ferraus` (`~/.local/share/ferraus`) |
| Windows | `%APPDATA%\ferraus` | `%LOCALAPPDATA%\ferraus\cache` | `%LOCALAPPDATA%\ferraus\data` |

**Sidecars** record how a file was made, so it can be replayed and verified: the ferraus
version, the command line and every parameter, the paths, SHA-256 hashes and durations of the
input and output files, the models and plugins used (with their hashes), warnings, the run
time, and the operating system, CPU architecture, compute device and thread count. They do
not record your user name, host name, IP address or any identifier. Because they contain file
paths, check them before sharing a sidecar with others.

**Retention.** ferraus deletes nothing you did not ask it to delete, with one exception: the
model cache is kept under `models.max_cache_gb` by removing the least recently used models.
Uninstalling ferraus does not remove the folders above; delete them to remove everything.

## When ferraus uses the network

Only for these actions, each started by you (or by an agent you have allowed to run ferraus):

| Action | Contacts | Sends |
|---|---|---|
| Model download (`models pull`, or a command run with `-y` / `models.auto_download = true`) | the model registry on GitHub (`djynnius/ferraus-models`) and the hosts it lists for each model (mainly GitHub and Hugging Face) | standard HTTPS requests for the files |
| `ferraus sounds install` | the host listed for that sound in the signed sounds registry (for example GitHub or the instrument's own site) | standard HTTPS requests |
| `ferraus doctor --install-ffmpeg` | GitHub (BtbN FFmpeg builds) or evermeet.cx (macOS) | standard HTTPS requests |
| `ferraus accelerate install` | GitHub (Microsoft's ONNX Runtime releases) | standard HTTPS requests |
| `ferraus update` (and `self-update`) | GitHub releases of `djynnius/ferraus` | standard HTTPS requests |

No audio, file content, file name, path, parameter or identifier is sent in any of these
requests; ferraus only downloads files, then verifies them against pinned or signed SHA-256
hashes. The hosts receive what any web server receives (your IP address, the time, the file
requested, a user agent naming ferraus and its version) and handle it under their own privacy
policies. ferraus never checks for updates or downloads anything on its own, and `--offline`
(or no network) makes every command that would need a download fail with a hint instead.

## The MCP server and AI assistants

- `ferraus mcp serve --allow <folder>` lets an AI assistant run ferraus commands. The server
  reads and writes only inside the folders you pass with `--allow` (plus its own cache, data
  and config folders above); requests for any other path are refused.
- It talks to the assistant over stdio, or with `--http` over the address you choose (keep it
  local, such as `127.0.0.1:8765`); requests that a web page on another site sends from a
  browser are refused.
- ferraus itself sends nothing anywhere. But the assistant receives the results of the tools
  it calls (JSON with file paths, measurements and analysis), and the assistant's provider
  handles that under its own terms. Audio leaves your machine only if your assistant or
  another tool sends it; ferraus does not.

## Plugins

CLAP and VST3 plugins you load run as their own programs, out of process. ferraus does not
control what third-party plugins do; check their makers' policies.

## Documentation site and repository

This site (djynnius.github.io/ferraus) uses no cookies, analytics or trackers; it is served by
GitHub Pages, which keeps its own server logs. The GitHub repository shows GitHub's aggregate
traffic counts (views, clones, referrers) to the maintainer; no personal data is collected
beyond what GitHub provides to every repository owner.

## Children

ferraus collects no personal data from anyone, children included.

## Changes and contact

Changes to this policy are made in the open in the repository
([history](https://github.com/djynnius/ferraus/commits/main/docs/guides/privacy.md)) and noted in
the changelog. Questions: open an issue at https://github.com/djynnius/ferraus/issues.
