# Modifier New Lines (`\s\n`, `\c\n`, `\a\n`) — Design

## Intent
Apps disagree on which key adds a new line: chat apps (Discord, Slack, Teams) use Shift+Enter and
send on Enter; some terminal chat apps use Ctrl+Enter. Users need to pick the key per new line, and
mix them in one message (new lines, then a plain Enter to send).

## Goals
- `\s`, `\c`, `\a` before `\n` hold Shift, Ctrl, Alt while Enter is pressed.
- Mixable in one message: `line one\s\nline two\n` = Shift+Enter between lines, Enter to send.
- Works in all three typing actions, like `\n`.

## Non-goals
- Arbitrary key combos (`{ctrl+a}`) and other key escapes (`\t`). The grammar must allow `\t` later
  (`\s\t` = Shift+Tab) without redesign.
- A per-action setting.

## Approaches
- **A. Modifier escapes `\s\n` / `\c\n` / `\a\n`** — *picked by user*. Short, consistent with `\n`,
  mixable, extends to future key escapes.
- B. Named tokens `{shift+enter}` — rejected: long to type in TP's field, second syntax, bigger parser.
- C. Dropdown "New line key" per action — rejected: all-or-nothing per message, can't mix new lines
  with a final send.

## Design

### Escape rules (Node, `src/actions.js`)
- A key escape is `\n`. It may be preceded by any of the modifier escapes `\s` (Shift), `\c` (Ctrl),
  `\a` (Alt), in any order and combination: `\c\s\n` = Ctrl+Shift+Enter. Repeats are harmless.
- Modifiers only count when the run of escapes ends in a key escape. Otherwise every backslash is
  untouched, so `\\server\share`, `C:\scripts` and `\a` alone type as written.
- `\\` before an escape sequence makes its first escape literal and leaves the rest of the sequence
  to be read normally: `\\n` → literal `\n` (unchanged from 2.2.0); `\\s\n` → literal `\s` then Enter.
  *(Claude's call: same leftmost-wins rule 2.2.0 uses.)*
- Replace the single-letter regex with a small tokenizer (fixes the review note from 2.2.0) and
  rename `unescapeNewlines` → `applyEscapes`.

### Node → Rust hand-off *(Claude's call)*
Plain Enter stays a real `\n` in the message. A modified Enter is sent as one Unicode Private Use
Area character `U+E000 + mask` (Shift = 1, Ctrl = 2, Alt = 4, so U+E001–U+E007). No change to the
stdin/argv protocol. Cost: a PUA character U+E001–U+E007 already in a message would press a key —
these never occur in normal text; documented alongside the existing `\n` note.

### Typing (Rust, `lib/RustKeyPress`)
- `Piece::Enter` gains modifiers: `Piece::Enter { shift, ctrl, alt }` (plain Enter = all false).
- `chunks` maps `\n` → plain Enter, U+E001–U+E007 → Enter with those modifiers, in instant and
  delay modes (one piece, gets the normal delay).
- Press: modifiers down (Shift, Ctrl, Alt), click Return, modifiers up in reverse order. Modifiers
  are released even if the Return press fails.

### Docs and version
- README "New lines" section: table of `\n`, `\s\n`, `\c\n`, `\a\n`, combinations, `\\` escapes,
  which apps want which key. Change log v2.3.0.
- Version 2.3.0 in `package.json`, `package-lock.json`, `entry.tp` (`2300`), `Cargo.toml`/`Cargo.lock`.
  Rebuild `src/MessageKeyPress.exe`.

## Left to the builder
- Tokenizer shape; exact Rust enum/field names.
- Manual check on Windows: one chat app where Shift+Enter makes a new line and Enter sends, and one
  app that uses Ctrl+Enter. Use Type Message w/ Delay (20 ms+) when testing in Notepad.
