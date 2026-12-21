# Newline Escape Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `\n` in any typing action's message presses Enter exactly once.

**Architecture:** Node turns the two-character escape `\n` into a real newline before queuing
(`\\n` stays a literal `\n`). The Rust binary normalizes `\r\n`/`\r` to `\n` and types every newline
as one Return key press instead of passing it through enigo's `text()`.

**Tech Stack:** Node (`node:test`), Rust (enigo 0.6.1).

**Spec:** `docs/superpowers/specs/2026-12-19-newline-escape-design.md`

## Global Constraints

- Applies to all three typing actions: `message_keypress_type_message`, `_delay`, `_random`.
- `\n` → newline; `\\n` → literal `\n`; every other backslash unchanged (no general `\\` → `\`).
- Each newline = one `enigo.key(Key::Return, Direction::Click)`; never `text("\n")`.
- `\r\n` and lone `\r` → `\n` in Rust.
- Version 2.2.0: `package.json`, `package-lock.json` (both top-level fields), `entry.tp`
  (`"version": 2200`, `"TPMessageKeypress_Version": "2.2.0"`), `lib/RustKeyPress/Cargo.toml`.
- Commits `<type>(<scope>): [TP-?] <subject>`, body ≤ 100 chars/line; pre-commit flow
  (security-review, then docs-sync) before committing.

## Review Focus

1. **Consecutive / leading / trailing newlines** (`\n\nhi\n`) — every one is an Enter press, blank
   lines preserved; instant-mode split must keep empty segments. (Task 2 test)
2. **Backslash runs next to `n`** (`a\\\nb` = `a` `\` `\` `\` `n` `b`) — deterministic: leftmost
   match wins, giving `a\` + literal `\n` + `b`. (Task 1 test)
3. **Windows paths** (`C:\new\test`) — `\n` becomes Enter (accepted by user); `\t` and other
   backslashes untouched. (Task 1 test pins it)
4. **CRLF arriving from TP values set by other plugins** — one Enter, not two. (Task 2 test)
5. **Message that is only `\n`** — still queued and types one Enter (raw message is non-empty). (Task 1 test)

---

### Task 1: Node — unescape `\n`

**Files:**
- Modify: `src/actions.js`
- Test: `test/actions.test.js`

**Interfaces:**
- Produces: `unescapeNewlines(message: string) -> string`, exported alongside `buildJob`; `buildJob`
  returns the unescaped `message` for all three typing actions.

- [ ] **Step 1: Write failing tests**
  - `unescapeNewlines('a\\nb')` === `'a\nb'`
  - `unescapeNewlines('a\\\\nb')` === `'a\\nb'` (escaped → literal backslash-n)
  - `unescapeNewlines('a\\\\\\nb')` === `'a\\\\nb'` (Review Focus 2: `a\` + literal `\n` + `b`)
  - `unescapeNewlines('\\n\\nhi\\n')` === `'\n\nhi\n'`
  - `unescapeNewlines('C:\\new\\test')` === `'C:\new\\test'`
  - `unescapeNewlines('\\\\server\\share\\tab')` === unchanged
  - `unescapeNewlines('no escapes')` === unchanged
  - `buildJob` for each of the three typing actions with message `'one\\ntwo'` → `message === 'one\ntwo'`
  - `buildJob('message_keypress_type_message', [d('message_keypress_data','\\n')]).message` === `'\n'`
- [ ] **Step 2:** `npm test` → new tests FAIL (`unescapeNewlines` not a function).
- [ ] **Step 3:** Implement with a single left-to-right regex `/\\(\\)?n/g`: group 1 present →
  `'\\n'` (literal), else `'\n'`. Apply in `buildJob` to each action's message.
- [ ] **Step 4:** `npm test` → all PASS.
- [ ] **Step 5:** Commit `feat(node): [TP-?] treat \n in messages as a new line`.

### Task 2: Rust — one Return per newline

**Files:**
- Modify: `lib/RustKeyPress/src/lib.rs`, `lib/RustKeyPress/src/main.rs`
- Modify: `src/MessageKeyPress.exe` (rebuilt)

**Interfaces:**
- Produces: `pub enum Piece { Text(String), Enter }` (derive `Debug, PartialEq`);
  `chunks(message: &str, timing: &Timing) -> Vec<Piece>` replaces the `Vec<String>` version.
  `main.rs`: `Piece::Text(s)` → `enigo.text(&s)`, `Piece::Enter` → `enigo.key(Key::Return, Direction::Click)`;
  delay still applied between pieces, not after the last.

- [ ] **Step 1: Update/add tests** in `lib.rs`:
  - existing `delayed_chunks_split_by_unicode_scalar` and `instant_is_one_chunk` rewritten to `Piece::Text`
  - `chunks("a\nb", &Instant)` == `[Text("a"), Enter, Text("b")]`
  - `chunks("\n\nhi\n", &Instant)` == `[Enter, Enter, Text("hi"), Enter]` (no empty `Text` pieces)
  - `chunks("a\r\nb\rc", &Instant)` == `[Text("a"), Enter, Text("b"), Enter, Text("c")]`
  - `chunks("a\nb", &Fixed(1))` == `[Text("a"), Enter, Text("b")]`
  - `chunks("a\r\n", &Fixed(1))` == `[Text("a"), Enter]`
- [ ] **Step 2:** `cd lib/RustKeyPress && cargo test --lib` → FAIL (type mismatch / missing `Piece`).
- [ ] **Step 3:** Implement: normalize `\r\n`→`\n` then `\r`→`\n`; Instant = split on `\n`, emit
  non-empty `Text` segments with `Enter` between; delay modes = one piece per char, `\n` → `Enter`.
  Update `main.rs` loop.
- [ ] **Step 4:** `cargo test --lib` → PASS; `cargo build` no warnings.
- [ ] **Step 5:** Rebuild Windows exe (same as v2.1.0):
  `rsync -a --delete --exclude target lib/RustKeyPress/ /mnt/c/Users/spder/tmp/RustKeyPress/ && (cd /mnt/c/Users/spder/tmp/RustKeyPress && cargo.exe build --release)`
  then copy `target/release/MessageKeyPress.exe` to `src/`. Expected: build succeeds.
- [ ] **Step 6: Manual (user):** Notepad: `"one`n`ntwo" | .\MessageKeyPress.exe` (PowerShell) → one
  blank line between, not two. Also a Discord/chat box: Enter sends (expected per design).
- [ ] **Step 7:** Commit `feat(rust): [TP-?] type each new line as a single Return key press`.

### Task 3: Version + docs

**Files:**
- Modify: `README.md`, `package.json`, `package-lock.json`, `base/Windows/TPMessageKeyPress/entry.tp`, `lib/RustKeyPress/Cargo.toml` (+ `Cargo.lock` package version)

- [ ] **Step 1:** Bump all versions to 2.2.0 per Global Constraints.
- [ ] **Step 2:** README: v2.2.0 change log entry; under Actions add a "New lines" note: `\n` presses
  Enter in all typing actions, `\\n` types a literal `\n`, and in chat apps Enter usually sends the message.
- [ ] **Step 3:** `npm test` and `cargo test --lib` → PASS; `node -e` JSON parse of `entry.tp` OK.
- [ ] **Step 4:** Commit `docs(readme): [TP-?] document \n new lines for v2.2.0`.
