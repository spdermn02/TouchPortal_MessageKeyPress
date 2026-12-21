# v3.0.0: Single Rust Plugin Binary + Cross-Platform CI

## Intent

Today the plugin is a Node wrapper packaged with `pkg`. The wrapper
handles the Touch Portal socket, action parsing and the typing queue,
and spawns a separate Rust binary (`MessageKeyPress.exe`) for each
message. The result is a Windows-only build that is about 15 MB and is
built by hand on one PC. `pkg` is archived and tops out at the
end-of-life node18.

v3.0.0 replaces both pieces with **one Rust binary that is the plugin**.
It ships for Windows, macOS and Linux, and GitHub Actions builds all
three `.tpp` files. Users should notice only a much smaller download
and support for Mac and Linux.

## Goals

- One self-contained binary per platform. Node, `pkg` and the child
  process go away.
- Behaviour matches v2.3.0 exactly:
  - the four actions, delay defaults and clamping;
  - the `\n`, `\s\n`, `\c\n` and `\a\n` escapes (combinable), plus the
    `\\` literal rule;
  - the serial queue, Stop All, and the `message_keypress_typing` state.
- Windows, macOS (one universal binary, arm64 + x86_64) and Linux
  (x86_64, X11) are all first-class. The user will test on each.
- GitHub Actions:
  - Every PR and push to main runs the tests and builds all three
    `.tpp` files as workflow artifacts.
  - Pushing a `v*` tag creates a **draft** GitHub release with all
    three attached. The user writes the notes and publishes it.

## Non-goals

- New features. Key tokens, `\t`, and a default-delay setting come
  later.
- Signing or notarizing the macOS build. The v3.0.0 Mac build is
  unsigned.
- Native Wayland input on Linux.
- Windows on ARM, Linux on ARM, and Intel-only Mac builds.

## Anti-goals

- No async runtime (tokio etc.) and no Touch Portal SDK crate. The
  protocol is small enough to own.
- No behaviour drift in the escapes or delays. Any difference from
  v2.3.0 is a bug.
- No hand-run release steps left in the README. CI is the only build
  path.

## Approaches considered

| | Approach | Trade-off |
|---|---|---|
| **A (chosen)** | Our own client on the standard library: a blocking `TcpStream` with serde_json, a socket reader thread, and a typing loop that owns Enigo | We own about 100 lines of protocol code. Fewest dependencies, smallest binary, and easy to unit test. |
| B | The `touchportal-sdk` crate (generates entry.tp and typed structs) | Pulls in tokio. The crate is young (0.x) with a small user base, and it adds macro magic to save about 100 lines. |
| C | Our own client on tokio | Same as A but heavier. One socket and one worker gain nothing from async. |

The user picked A.

## Touch Portal protocol (what we implement)

Source: the `touchportal-api` 3.3.0 Node client currently in use.
`node_modules/touchportal-api/src/client.js` has the exact behaviour
we're replacing. The online API docs now return 404.

- Connect over TCP to `127.0.0.1:12136`. Messages are one JSON object
  per line, ended by `\n`, in UTF-8 both ways. Reads must buffer partial
  lines.
- When connected, send `{"type":"pair","id":"TouchPortal_MessageKeyPress"}`.
- Incoming messages, by `type`:
  - **`info`:** log it, nothing else.
  - **`action`:** fields are `pluginId`, `actionId` and
    `data: [{ "id", "value" }]`. Values are strings. Route it to the
    job builder.
  - **`closePlugin`:** when its `pluginId` matches ours, stop all typing
    and exit 0.
  - Everything else is ignored: `settings`, `listChange`, `broadcast`,
    `up`, `down`, `notificationOptionClicked`, `connectorChange`,
    `shortConnectorIdNotification` and unknown types. Lines that aren't
    valid JSON are logged and skipped.
- Outgoing state messages:
  `{"type":"stateUpdate","id":"message_keypress_typing","value":"true"|"false"}`.
  Send one only when the value changes, as `typer.js` does today.
- When the socket closes or errors, stop typing and exit (0 for a
  clean close, non-zero for an error). The Node client exits the same
  way (`exitOnClose`). There's no reconnect loop.
- Logging goes to stderr, with an ISO time, the plugin id and a level,
  in the same shape as `logIt` today.

## Behaviour to port (binding)

| Today (file) | v3.0.0 |
|---|---|
| `applyEscapes` (`src/actions.js`) | A Rust function with the same grammar. It emits `Piece::Enter(Mods)` directly instead of a PUA char, so U+E000–U+E007 in a message become ordinary text. |
| `buildJob`, `toMs`, `DEFAULTS {delay:50,min:30,max:150}`, `MAX_DELAY 5000` | Same mapping from action id and data id to a job. Blank, non-numeric or negative input falls back to the default, and values are clamped to 5000. `parseInt` semantics apply: a leading integer is taken, so `"12abc"` gives 12. Unknown action ids are logged and dropped. An empty message is dropped. |
| `parse_args` min > max swap (`lib.rs`) | Kept: Random's `min`/`max` are ordered. The CLI parsing itself goes away. |
| `chunks`, `next_delay`, `Mods`, `Piece` (`lib.rs`) | Kept, with tests. One change: Instant-mode text runs are split into pieces of **at most 32 chars** so Stop can cancel between them. Typed output is unchanged. |
| `press_enter` (`main.rs`) | Kept as is: presses Shift, Control, Alt in order, clicks Return only if all presses succeeded, always releases in reverse, returns the first error. |
| Serial queue + Stop All (`src/typer.js`) | One job types at a time, in FIFO order. Stop All clears the queue, cancels the active job between pieces (and during inter-piece sleeps, see below), and sets typing to false. The typing state goes true when a job starts and false when the queue drains or on Stop. A job that fails to type is logged and the queue moves on. |
| CR/LF normalisation (`chunks`) | Kept. |

Cancellation inside a delay: sleeps between pieces have to wake up
when Stop is pressed, because a 5000 ms delay must not leave Stop
hanging. Wait on the channel or condvar with a timeout rather than
calling `thread::sleep`.

## Architecture

- A single Cargo crate at the **repo root**: `Cargo.toml` and `src/`.
  - `lib.rs` (or a few modules under it) holds the pure logic: escapes,
    job building, chunking, delays, the protocol encode/decode, and the
    queue/cancel state machine. All of it is unit-testable without a
    socket or a keyboard.
  - `main.rs` wires the socket and Enigo together.
- Threads:
  - **The main thread owns Enigo and runs the typing loop.** It is
    created and used on the main thread because enigo has a history of
    macOS main-thread problems, and this layout makes that a non-issue.
  - **Enigo is created lazily and retried per job (designer's call,
    for v2.3.0 parity).** Today each job spawns a fresh process that
    calls `Enigo::new`, so a failure costs that one job only.
    - Hold Enigo as `Option<Enigo>`. Create it when a job starts if it's
      `None`.
    - If creation fails, log it, drop the job and move on. The plugin
      stays connected.
    - If any enigo call returns an error during a job, log it, abandon
      the rest of that job, and drop the Enigo so the next job
      re-creates it.
    - Typical causes are Linux with no reachable X display, macOS
      before Accessibility is granted, and a broken X connection.
    - The fake-keyboard trait needs a fallible constructor (or factory)
      so this path can be tested.
  - **A spawned reader thread** owns the socket's read half, parses
    lines, and sends commands (job, stop, close) to the main thread over
    an `mpsc` channel.
  - The write half (a `try_clone` of the stream behind a `Mutex`) is
    used to send `pair` and `stateUpdate`.
  - Stop and close must take effect mid-job, so the typing loop checks
    for them between pieces and during delays without blocking the
    reader. A shared `AtomicBool` cancel flag plus the channel is enough.
    The exact mechanism is the builder's call, but it needs tests.
- Dependencies: `enigo = "0.6.1"` with default features (Linux backend
  = x11rb), `rand = "0.9"` and `serde_json`. Nothing else
  without a reason.
- Binary name: `touchportal_messagekeypress` (`.exe` on Windows), so
  the plugin folder looks the same as before.
- Windows console: the current pkg exe is a console-subsystem app
  launched by Touch Portal. Keep the default subsystem unless the
  Windows test shows a console window flashing. If it does, use
  `#![windows_subsystem = "windows"]` (stderr logging is then
  discarded, which is acceptable).

## Packaging

- A single source of truth for the manifest:
  `package/entry.tp.template`, holding the current entry.tp content
  with `{{VERSION_CODE}}`, `{{VERSION}}` and `{{START_CMD}}`
  placeholders. The build fills them in per platform. Version code
  format: `3.0.0` gives `3000`, matching the existing 2300 scheme
  (major\*1000 + minor\*100 + patch).
- Start commands:
  - **Windows:** `"%TP_PLUGIN_FOLDER%TPMessageKeyPress\\touchportal_messagekeypress.exe"`
    (as today).
  - **macOS and Linux:** `sh %TP_PLUGIN_FOLDER%TPMessageKeyPress/start.sh`
    (unquoted, the common Touch Portal plugin convention).
    `start.sh` sits next to the binary. It sets the executable bit
    (zip extraction drops it), on macOS removes the quarantine
    attribute (`xattr -d com.apple.quarantine`, ignoring errors), then
    `exec`s the binary.
- `.tpp` layout, unchanged in shape: a zip containing a top-level
  `TPMessageKeyPress/` folder with `entry.tp`, `tp-message-keypress.png`,
  the binary, and `start.sh` on Mac/Linux.
- Asset names: `TPMessageKeyPress-Win.tpp`, `TPMessageKeyPress-Mac.tpp`
  and `TPMessageKeyPress-Linux.tpp`. The Windows name matches past
  releases.
- A packaging script (`scripts/package.sh`, bash, run in CI on every OS
  including Windows' Git Bash) renders entry.tp, stages the folder and
  zips it. It also runs locally for test builds.

## CI (`.github/workflows/`)

- Triggers: `pull_request`, `push` to `main`, and `push` of tags `v*`.
- Jobs:
  - **test (ubuntu):** `cargo fmt --check`, `cargo clippy -D warnings`
    and `cargo test`. Install `libxkbcommon-dev` and
    `libxkbcommon-x11-dev`.
  - **build matrix:**
    - `windows-latest` builds `x86_64-pc-windows-msvc`.
    - `macos-latest` builds both `aarch64-apple-darwin` and
      `x86_64-apple-darwin`, then `lipo -create` makes the universal
      binary.
    - `ubuntu-22.04` builds `x86_64-unknown-linux-gnu`, on the older
      glibc for compatibility, with the xkbcommon dev packages
      installed.
    - Each runs the packaging script and uploads its `.tpp` as an
      artifact.
  - **release (tags only):**
    - Check that the tag `vX.Y.Z` equals the `Cargo.toml` version, and
      fail otherwise.
    - Create a **draft** release named `vX.Y.Z` (the user retitles it to
      the usual `vX.Y.Z - Title` when publishing) with the three `.tpp`
      files attached, using `gh release create --draft` with
      `GITHUB_TOKEN` and `contents: write` on that job only.
- Pin actions to major versions, and cache cargo.
- Workflows take no untrusted input: there are no
  `pull_request_target` triggers and no PR titles or bodies are
  interpolated into shell.

## Repo changes

- Delete:
  - Node: `src/*.js`, `test/` (both test files, once ported), `package.json`, `package-lock.json`,
    `.npmrc` and the empty tracked `node` file.
  - The old binary: `src/MessageKeyPress.exe`.
  - The old crate: `lib/RustKeyPress/` (it moves to the root).
  - `base/` (replaced by `package/`).
- Move the icon to `package/tp-message-keypress.png`.
- Update `.gitignore`: add `target/` and drop the Node-specific
  entries.
- Rewrite the README's build and install sections:
  - per-platform install steps;
  - **macOS:** grant Touch Portal Accessibility permission (System
    Settings → Privacy & Security → Accessibility), and what to do if
    Gatekeeper complains;
  - **Linux:** X11 sessions only, and typing into native Wayland
    windows is not supported;
  - a v3.0.0 changelog entry;
  - building locally with `cargo` plus the packaging script.
- Version 3.0.0 in `Cargo.toml`. It is the single version source; CI
  derives entry.tp from it.

## Testing

- Port every case in `test/actions.test.js` to Rust tests, covering
  escapes, job building, defaults and clamping. Use the cases in
  `test/typer.test.js` as the starting point for the queue/cancel
  tests.
- Existing Rust tests in `lib.rs`:
  - The `parse_args` CLI tests go away with the CLI. The min > max swap
    test is re-pointed at job building.
  - Tests that feed PUA chars into `chunks` are rewritten to build
    `Enter(Mods)` from escapes.
  - `out_of_range_private_use_is_text` becomes "any U+E000–U+E007 in a
    message is typed as text".
  - Everything else is kept.
- New unit tests:
  - protocol: decode `action`, `closePlugin`, `info` and unknown
    messages; split partial lines; reject garbage lines; encode `pair`
    and `stateUpdate`;
  - queue/cancel: FIFO order, Stop during a delay returns promptly,
    Stop clears pending jobs, typing state transitions, and a failed job
    doesn't stall the queue;
  - Instant chunking at 32 chars.
  Use a fake keyboard trait so the typing loop is testable without
  Enigo.
- Manual checks, done by the user on each OS:
  - each action types correctly;
  - `\s\n` works in Discord;
  - Stop All interrupts a long delayed message;
  - the typing state toggles;
  - closing Touch Portal kills the plugin.

## Left to the builder

- Module layout inside the crate, and the exact queue/cancel mechanism
  (it has to satisfy the tests above).
- How the fake keyboard trait is shaped.
- Workflow file split: one file or several.
- Exact log wording.

## Risks

- **macOS Accessibility:** without the permission, enigo prompts and
  keystrokes may silently not land. The permission belongs to Touch
  Portal, the parent process. This needs documenting and checking on a
  real Mac.
- **macOS long `text()` calls:** no limit is documented. The 32-char
  Instant chunking also reduces this risk.
- **Linux under Wayland:** typing works only into XWayland windows.
  This is documented, not fixed.
- **Platform start-command keys:** Touch Portal may support
  `plugin_start_cmd_windows`, `_mac` and `_linux` in one entry.tp. We
  don't rely on that: each platform's `.tpp` carries its own rendered
  `plugin_start_cmd`.
