# Newline Escape (`\n`) — Design

## Intent
Users want to type multi-line text from a Touch Portal button. Touch Portal's text action fields
flatten real line breaks (pasting multi-line text from Notepad becomes one line), and the plugin
currently types `\n` literally. So the only way to express a new line is an escape in the text.

## Goals
- `\n` in any typing action's message presses Enter, in all three typing actions (instant, fixed
  delay, random delay).
- Each new line is exactly one Enter press in every app.

## Non-goals
- Other escapes (`\t`, `\r`, `{ENTER}`-style tokens) *(Claude's call: only newline was asked for;
  easy to add later)*.
- An on/off switch — `\n` is always on (user's decision: real users would type `/n`, not `\n`).

## Approaches considered
- **A. `\n` always means Enter** — *picked by user*. Simplest; changes existing buttons that contain
  a literal `\n`, which is accepted as rare.
- B. Opt-in "Convert \n to Enter" switch per action — rejected: extra field for a rare collision.
- C. A token like `{ENTER}` — rejected: less familiar than `\n`.

## Design

### Escape rules (Node, `src/actions.js`)
Applied to the message of all three typing actions before it is queued:
- `\n` → newline character.
- `\\n` → literal `\n` (escape hatch for the rare user who needs it) *(Claude's call)*.
- Every other backslash is left alone, so `C:\folder`, `\\server\share` and `\t` type exactly as
  today *(Claude's call: a general `\\` → `\` rule would break UNC paths)*.

### Typing newlines (Rust, `lib/RustKeyPress`)
enigo 0.6.1's Windows `text()` sends Enter **plus** a raw U+000A character for `\n`, and sends `\r`
as a raw U+000D character — some apps would get two or three line breaks.
- Normalize `\r\n` and lone `\r` to `\n` *(covers newlines arriving from TP values set by other
  plugins)*.
- Type each `\n` as a single `enigo.key(Key::Return, Direction::Click)`, never through `text()`.
- Instant mode: split the message on `\n`, `text()` each segment, press Return between segments.
- Delay modes: a `\n` is one chunk like any other character and gets the same delay after it.

### Docs
- README: document `\n` and `\\n` under Actions; change log entry v2.2.0.
- Version 2.2.0 in `package.json`, `package-lock.json`, `entry.tp` (`2200`), `Cargo.toml`.
- Rebuild `src/MessageKeyPress.exe`.

## Left to the builder
- Exact shape of the Rust change (e.g. a `Piece { Text(String), Enter }` enum from `chunks`).
- Manual check on Windows: Notepad plus one chat-style app (e.g. Discord), confirming one line break
  per `\n`.
