# Modifier New Lines Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `\s\n`, `\c\n`, `\a\n` (combinable) press Enter with Shift/Ctrl/Alt held, in all typing actions.

**Architecture:** Node's escape tokenizer turns a modified `\n` into one Private Use Area char
`U+E000 + mask` (Shift 1, Ctrl 2, Alt 4); plain `\n` stays a real newline. Rust maps `\n` and
U+E001–U+E007 to `Piece::Enter(Mods)` and holds the modifiers around one Return click.

**Tech Stack:** Node (`node:test`), Rust (enigo 0.6.1).

**Spec:** `docs/superpowers/specs/2026-12-21-modifier-newlines-design.md`

## Global Constraints

- Modifiers `\s` Shift, `\c` Ctrl, `\a` Alt; any order/combination; repeats harmless; only count when
  the run ends in `\n`. Otherwise backslashes untouched.
- `\\` before a valid escape run makes its first escape literal; rest read normally
  (`\\n` → `\n`, `\\s\n` → `\s` + Enter).
- Mask: Shift = 1, Ctrl = 2, Alt = 4; modified Enter = `String.fromCharCode(0xE000 + mask)`.
- Press order Shift, Ctrl, Alt; release in reverse; release even if Return fails.
- Version 2.3.0: `package.json`, `package-lock.json` (both top-level), `entry.tp` (`2300`,
  `"2.3.0"`), `Cargo.toml`, `Cargo.lock`.
- Commits `<type>(<scope>): [TP-1] <subject>`, body ≤ 100 chars/line; pre-commit security-review then
  docs-sync.

## Review Focus

1. **Literal-looking text** (`\\server\share`, `C:\scripts\new`, lone `\a`) — only `\n`-terminated runs
   convert; `C:\scripts\new` → `C:\scripts` + Enter + `ew`. (Task 1 tests)
2. **Escaped modifier** `\\s\n` → literal `\s` then plain Enter. (Task 1 test)
3. **Backslash runs** `a\\\nb` → `a\` + literal `\n` + `b` (2.2.0 behaviour kept). (Task 1 test)
4. **All three modifiers + repeats** `\a\c\s\s\n` → mask 7. (Task 1 test)
5. **Modifier stuck down** if Return fails — release always runs. (Task 2, by structure: release loop
   after the click regardless of result)

---

### Task 1: Node — escape tokenizer

**Files:** Modify `src/actions.js`; Test `test/actions.test.js`

**Interfaces:**
- Produces: `applyEscapes(message: string) -> string` (replaces `unescapeNewlines`; export renamed),
  `MODIFIERS = { s: 1, c: 2, a: 4 }`, used by `buildJob` for all three actions.

- [ ] **Step 1: Tests.** Rename existing `unescapeNewlines` tests to `applyEscapes` (all must still pass)
  and add, with `pua = (m) => String.fromCharCode(0xE000 + m)`:
  - `applyEscapes('a\\s\\nb')` === `'a' + pua(1) + 'b'`
  - `applyEscapes('a\\c\\nb')` === `'a' + pua(2) + 'b'`
  - `applyEscapes('a\\a\\nb')` === `'a' + pua(4) + 'b'`
  - `applyEscapes('\\a\\c\\s\\s\\n')` === `pua(7)`
  - `applyEscapes('hi\\s\\nthere\\n')` === `'hi' + pua(1) + 'there\n'`
  - `applyEscapes('\\\\s\\n')` === `'\\s\n'`
  - `applyEscapes('\\\\server\\share')` unchanged; `applyEscapes('C:\\scripts')` unchanged;
    `applyEscapes('\\a')` unchanged; `applyEscapes('\\s\\x')` unchanged
  - `applyEscapes('C:\\scripts\\new')` === `'C:\\scripts' + '\n' + 'ew'`
  - `buildJob` for each typing action with `'a\\c\\nb'` → `message === 'a' + pua(2) + 'b'`
- [ ] **Step 2:** `npm test` → new tests FAIL (`applyEscapes` not a function).
- [ ] **Step 3: Implement** a left-to-right scan. `parseRun(s, j)`: from `j`, read `\` + modifier
  letters accumulating the mask, then require `\n`; return `{ mask, end }` or `null`. At each `\`:
  if next char is `\` and `parseRun(s, i + 1)` succeeds → emit `'\\' + s[i + 2]`, `i += 3`;
  else if `parseRun(s, i)` succeeds → emit `mask ? pua(mask) : '\n'`, `i = end`; else emit `\`, `i++`.
- [ ] **Step 4:** `npm test` → all PASS.
- [ ] **Step 5:** Commit `feat(node): [TP-1] add \s \c \a modifier escapes for new lines`.

### Task 2: Rust — modified Enter

**Files:** Modify `lib/RustKeyPress/src/lib.rs`, `lib/RustKeyPress/src/main.rs`, `src/MessageKeyPress.exe`

**Interfaces:**
- Consumes: messages containing `\n` and U+E001–U+E007 (Task 1).
- Produces: `#[derive(Debug, Default, Clone, Copy, PartialEq)] pub struct Mods { pub shift: bool,
  pub ctrl: bool, pub alt: bool }`; `Mods::from_mask(u32) -> Mods`; `Piece::Enter(Mods)` replaces
  `Piece::Enter`.

- [ ] **Step 1: Tests** in `lib.rs` (existing tests updated to `Piece::Enter(Mods::default())`, via a
  helper `enter()`), plus:
  - `chunks("a\u{E001}b", &Instant)` == `[text("a"), Enter(shift), text("b")]`
  - `chunks("a\u{E002}b", &Fixed(1))` == `[text("a"), Enter(ctrl), text("b")]`
  - `chunks("\u{E007}", &Instant)` == `[Enter(shift+ctrl+alt)]`
  - `chunks("a\u{E001}\nb", &Instant)` == `[text("a"), Enter(shift), enter(), text("b")]`
  - `chunks("\u{E000}\u{E008}", &Instant)` == `[text("\u{E000}\u{E008}")]` (outside range = text)
  - `Mods::from_mask(5)` == `Mods { shift: true, ctrl: false, alt: true }`
- [ ] **Step 2:** `cargo test --lib` → FAIL (no `Mods`).
- [ ] **Step 3: Implement.** Normalize CRLF/CR as today. Instant: walk chars, flush accumulated text
  before each `\n`/U+E001–U+E007 and push `Enter(mods)`; push trailing text if non-empty. Delay
  modes: one piece per char with the same mapping. `main.rs`: `press_enter(&mut Enigo, Mods)` —
  press held modifiers (Shift, Control, Alt), click `Key::Return`, release them in reverse, return
  the first error.
- [ ] **Step 4:** `cargo test --lib` → PASS; `cargo build` no warnings.
- [ ] **Step 5:** Rebuild Windows exe: copy `lib/RustKeyPress/{src,Cargo.toml,Cargo.lock}` to
  `/mnt/c/Users/spder/tmp/RustKeyPress/`, `cmd.exe /c "cd /d C:\Users\spder\tmp\RustKeyPress && cargo
  build --release"`, copy `target/release/MessageKeyPress.exe` to `src/`; bad-args run exits 2.
- [ ] **Step 6:** Commit `feat(rust): [TP-1] press Enter with held modifiers`.

### Task 3: Version + docs

**Files:** `README.md`, `package.json`, `package-lock.json`, `base/Windows/TPMessageKeyPress/entry.tp`,
`lib/RustKeyPress/Cargo.toml`, `lib/RustKeyPress/Cargo.lock`, `src/MessageKeyPress.exe` (rebuild after bump)

- [ ] **Step 1:** Bump all to 2.3.0; rebuild exe (Task 2 Step 5) so its crate version matches.
- [ ] **Step 2:** README: v2.3.0 change log; "New lines" section gets a table (`\n` Enter, `\s\n`
  Shift+Enter, `\c\n` Ctrl+Enter, `\a\n` Alt+Enter, combine e.g. `\c\s\n`), the chat-app example
  `line one\s\nline two\n`, `\\s\n` literal rule, and that U+E001–U+E007 in a message press keys.
- [ ] **Step 3:** `npm test`, `cargo test --lib` PASS; `entry.tp` parses as JSON.
- [ ] **Step 4:** Commit `docs(readme): [TP-1] document modifier new lines for v2.3.0`.
