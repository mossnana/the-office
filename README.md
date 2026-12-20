# The Office — Dunder Mifflin Scranton

A small 2D isometric desktop office for Windows and macOS featuring all 27 characters from *The Office (US)* at Dunder Mifflin Scranton Branch. Characters turn red when Claude Code or Codex gives them work, yellow when talking or acting, and green when available.

## Run

```sh
cargo run --release
```

`scripts/package-macos.sh` builds `dist/Paper Office.app`. On Windows, `cargo build --release` makes `paper-office.exe` and `paper-office-hook.exe`; keep them in the same folder.

## Connect an agent

```sh
paper-office-hook install claude
paper-office-hook install codex
paper-office-hook uninstall claude
paper-office-hook status
```

Restart open sessions afterwards. Codex also needs `/hooks` once, to trust the new hooks. The original settings file is kept next to it as `*.paper-office.bak`.

## Controls

| Input | Effect |
|---|---|
| Click a character | Open their menu |
| Drag | Pan |
| Scroll or pinch | Zoom |
| R | Reset the view |
| ▲ ▼ or Page Up / Page Down | Move between locations |
| Esc | Close menus |

Red is working for an agent, yellow is talking or doing an action, green is free.

## Notifications

When an agent session starts or finishes a job, its character pops up in a dialogue box at the bottom of the window. Boxes stack, oldest in front, and each one stays until you press **Got it**. Helper agents do not raise a box.

## Webhook

The server listens on `127.0.0.1` only. The port and token are in `server.json` in the data folder and the token changes at every start. Send it as `Authorization: Bearer <token>`.

| Request | Body |
|---|---|
| `GET /state` | |
| `POST /hook/<tool name>` | a Claude Code style hook event |
| `POST /characters/<id>/say` | `{"text": "Hello"}` |
| `POST /characters/<id>/action` | `{"action": "Do a card trick"}` |
| `POST /characters/<id>/walk` | `{"place": "coffee"}` |

## Data folder

- macOS: `~/Library/Application Support/PaperOffice`
- Windows: `%APPDATA%\PaperOffice`

Put a copy of `assets/cast.json` there to change names, looks, lines and actions without rebuilding.
