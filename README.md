# ems-solver

A small tray app: copy a question or take a screenshot, press a hotkey, and the answer is
pasted where your cursor is. Answers come from Claude through an ems-solver server, or
directly from Gemini with your own free key, or both (Gemini then takes over when the
server is unreachable).

## Install

Download the newest release from the [Releases page](../../releases/latest).

- **Windows:** run `ems-solver_x.y.z_x64-setup.exe`. Windows may warn about an unknown
  publisher; choose **More info → Run anyway**. No admin rights are needed.
- **Ubuntu / Debian:** `sudo apt install ./ems-solver_x.y.z_amd64.deb`
- **Other Linux:** download the `.AppImage`, `chmod +x` it and run it.
- **macOS** (Apple Silicon and Intel): open the `.dmg` and drag **ems-solver** into
  **Applications**. The app isn't notarized by Apple, so the first launch is blocked.
  Run this once in Terminal, then open it normally:

  ```
  xattr -dr com.apple.quarantine /Applications/ems-solver.app
  ```

  (Without Terminal: try to open it, then go to **System Settings → Privacy & Security**
  and click **Open Anyway**.) See [macOS](#macos) for the permission it needs to paste.

ems-solver updates itself: when a new version is out, it tells you, and you install it
from the tray menu or the settings window.

## Set up

The settings window opens on first start (later: tray icon → **Settings and status…**).
Fill in one or both of:

- **Your server (Claude):** server URL, client ID and client secret. Ask whoever runs
  the server.
- **Gemini:** an API key from [aistudio.google.com](https://aistudio.google.com/apikey)
  (free). Use it alone, or as a fallback for when the server is down.

Use the **Test** buttons, then **Save**. Secrets go into your system's credential store.

## Use

| Action | Default hotkey | What it does |
|---|---|---|
| Snip | `Ctrl+Alt+Shift+D` | Drag a box around a question on screen; it's sent when you let go |
| Add | `Ctrl+Alt+Shift+A` | Adds the clipboard (text or a screenshot) to the buffer |
| Send | `Ctrl+Alt+Shift+S` | Sends the buffer, or just the clipboard if the buffer is empty |
| Clear | `Ctrl+Alt+Shift+X` | Empties the buffer |

Typical uses:

- **A question on screen:** press **Snip**, drag a box around it, let go. Nothing is
  dimmed; you only see a thin outline. Hold **Shift** while letting go to add the region
  to the buffer instead of sending it. **Esc** or a right-click cancels. (Windows and
  macOS; on Linux, use your desktop's screenshot tool and **Send**.)
- **One question:** copy it (or screenshot it with `Win+Shift+S`), press **Send**.
- **Several pieces:** copy/screenshot each piece and press **Add** after each one, then
  **Send**. When there are several questions, the last one is answered and the rest are
  used as context.

The tray icon shows what's happening: blue dot = something in the buffer, amber = waiting
for the answer, red = the last request failed (hover for details), grey = not set up.

The tray menu also switches the **mode** (full solution, answer only with no working, a
hint, or check my work), **Think harder** (slower answers from a stronger model, for
difficult problems), and where answers go: **pasted at the cursor**, or **copied** for you
to paste yourself.

**Background for every question** (Settings → Answers) is sent along with each question.
Use it for things that change how questions should be read, for example: *Finance course
using McDonald's Derivatives Markets; "payoff" excludes premiums and interest.*

### Ubuntu (and other Wayland desktops)

Wayland doesn't let apps register global hotkeys, so add them yourself:
**Settings → Keyboard → View and Customize Shortcuts → Custom Shortcuts → +**, once for
each of these commands:

```
ems-solver add
ems-solver send
ems-solver clear
```

GNOME on Wayland also doesn't allow apps to type into other windows, so answers are put on
the clipboard and you paste them with `Ctrl+V`. To get automatic pasting, log in with
**Ubuntu on Xorg** (gear icon on the login screen), or install `ydotool` and run its
daemon. **Settings → This system** shows what works on your machine and how to fix the rest.

### macOS

ems-solver lives in the menu bar (there's no Dock icon). The default hotkeys are
`⌃⌥⇧A` / `⌃⌥⇧S` / `⌃⌥⇧X` (Control+Option+Shift); you can record ⌘ combinations in
Settings instead. To screenshot straight to the clipboard, use `⌃⇧⌘4` (plain `⇧⌘4`
saves a file instead).

The built-in snipper (`⌃⌥⇧D`) needs the **Screen Recording** permission: macOS asks the
first time you snip. Turn ems-solver on in **System Settings → Privacy & Security →
Screen Recording**, then restart it.

To paste answers at the cursor, ems-solver needs the **Accessibility** permission. macOS
asks for it the first time an answer would be pasted; turn ems-solver on in **System
Settings → Privacy & Security → Accessibility**. Until then answers are copied, and
you paste them with `⌘V`.

Because the app isn't signed with an Apple Developer ID, macOS sees each update as a new
app:

- If pasting stops working after an update even though ems-solver is still switched on
  under Accessibility, select it there, remove it with **−**, and add it again (or
  just send again and allow it when asked).
- The first time an updated version reads its saved secrets, macOS may ask to allow
  access to the keychain; choose **Always Allow**.

### From a terminal

```
ems-solver ask "What is 17 * 23?"            # prints the answer
ems-solver ask --image shot.png "Solve this"  # with a screenshot
ems-solver think hard                         # stronger model from now on (think normal to undo)
ems-solver set context "Finance course"       # background sent with every question
ems-solver capabilities                       # what this system supports
ems-solver test                               # check the server and Gemini settings
ems-solver help                               # everything else
```

On macOS the command is inside the app bundle:
`alias ems-solver=/Applications/ems-solver.app/Contents/MacOS/ems-solver`.

## Troubleshooting

- **Nothing happens on a hotkey:** another app may own that combination. Settings shows
  hotkeys that couldn't be registered; record different ones.
- **"No answer":** hover over the tray icon or check the log (Settings → Files →
  **Open folder**, file `ems-solver.log`).
- **Pasted text looks wrong in a terminal:** terminals paste with `Ctrl+Shift+V`; switch
  the output to **Copy to the clipboard** while you work there.

---

## Development

```
server/   FastAPI service that calls Claude (Python 3.12)
client/   Tauri v2 desktop app (Rust + a plain HTML settings page)
docs/     api.md: the server API and request signing
legacy/   the original Espanso-based version
```

**Server:** `cd server`, `pip install -r requirements-dev.txt`, `pytest`. Run locally with
`uvicorn ems_solver.main:app --port 8011` and a `.env` based on `.env.example`.
`scripts/smoke.py` sends signed test requests.

**Client:** `cd client && npm ci && npx tauri dev`, or `cargo test` in `client/src-tauri`.
Linux needs `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev`.

**Prompt:** `server/ems_solver/system_prompt.md` is used by the server and, for the Gemini
path, compiled into the client.

### Deploying the server

Pushes to `main` that touch `server/` run the tests and then deploy from a GitHub-hosted
runner: SSH through Cloudflare Access to `deploy@` the host, sync `server/` into
`/opt/apps/ems-solver/app`, install requirements and restart the `ems-solver` service. The host
is prepared once with `server/deploy/setup-server.sh` (usage is at the top of the file). The service listens on `127.0.0.1:8011`; frp and the VPS publish it as
`solver.ems-place.com`. Settings live in `/opt/apps/ems-solver/.env` on the host.

Repository secrets: `CF_ACCESS_CLIENT_ID`, `CF_ACCESS_CLIENT_SECRET`, `DEPLOY_SSH_KEY`,
`DEPLOY_KNOWN_HOSTS`, `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
Repository variable: `DEPLOY_HOST`.

Adding a client: append `id:secret` to `CLIENT_SECRETS` in the host's `.env`
(generate a secret with `python -c "import secrets; print(secrets.token_hex(32))"`) and
restart the service.

Models: `ANTHROPIC_MODEL` / `ANTHROPIC_EFFORT` (default `claude-sonnet-5-5`, `medium`) answer
normal requests; **Think harder** requests use `ANTHROPIC_HARD_MODEL` / `ANTHROPIC_HARD_EFFORT`
(default `claude-opus-5-5`, `high`), which costs about twice as much per token.

### Releasing the app

```
node client/scripts/version.mjs set 0.4.0
git commit -am "Release 0.4.0" && git tag v0.4.0 && git push && git push --tags
```

The Release workflow builds the Windows installer, the Linux `.deb`/`.AppImage` and a
universal macOS `.dmg` (plus the `.app.tar.gz` the updater uses). When all three builds
succeed and `latest.json` lists every platform, it publishes the release as the latest
one, and installed apps start offering the update. If a build fails, the release stays a
draft; fix the problem and push a new tag (or re-run the failed jobs). Don't mark a
release as a pre-release by hand: GitHub's "latest" link, which the updater reads, skips
pre-releases.

The Mac app is signed ad hoc (`signingIdentity: "-"`), not with a Developer ID, so it isn't
notarized; see the macOS install note above. Updates are signed: keep a backup of the
updater signing key, because without it you can't ship updates to existing installs.
