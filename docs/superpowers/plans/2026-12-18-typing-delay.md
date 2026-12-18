# Typing Delay & Stop Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add fixed-delay, random-delay and stop-typing actions to the Message KeyPress plugin.

**Architecture:** The Rust binary reads the message from stdin and types it one char at a time,
sleeping per a `--delay` or `--min/--max` flag. Node keeps a FIFO queue, runs one binary
process at a time, and kills it on Stop.

**Tech Stack:** Rust (enigo 0.6.1, rand), Node 18+ (`touchportal-api`, `node:test`), pkg.

**Spec:** `docs/superpowers/specs/2026-12-18-typing-delay-design.md`

## Global Constraints

- Existing action id `message_keypress_type_message` and its data id `message_keypress_data` unchanged.
- Data ids are unique plugin-wide (TP requirement); see Task 3 Interfaces for the full list.
- New action ids: `message_keypress_type_message_delay`, `message_keypress_type_message_random`, `message_keypress_stop`.
- Defaults: delay 50 ms; random min 30 ms, max 150 ms. Delays are non-negative integers (ms).
- Message goes to the binary via stdin (UTF-8, read to EOF), never argv.
- Binary flags: none | `--delay <ms>` | `--min <ms> --max <ms>`. min > max → swap.
- State `message_keypress_typing`: `"true"` when a job starts, `"false"` only when queue is empty and nothing is running.
- Version 2.1.0 (`package.json`, `entry.tp` `"version": 2100`, `"TPMessageKeypress_Version": "2.1.0"`).
- No new npm runtime deps; tests use `node:test` + `node:assert`.
- Commits: `<type>(<scope>): [TP-1] <subject>`, body lines ≤ 100 chars. Before each commit run the
  user's pre-commit flow (security-review skill, then docs-sync skill).
- Shipping target is Windows; `src/MessageKeyPress.exe` is a checked-in Windows build.

## Review Focus

1. **Stop then immediate re-trigger** — the killed child's `close` event fires late; it must not
   start a second concurrent job or flip state to `false` while a new job is running. (Task 4 test)
2. **TP sends delay values as strings, possibly blank/`"abc"`/negative** — fall back to defaults,
   never pass `NaN` to the binary. (Task 3 tests)
3. **Empty message** — no process spawned, state stays/returns `"false"`. (Task 4 test)
4. **Spawn failure (binary missing)** — log it, move on to the next job, state ends `"false"`. (Task 4 test)
5. **Emoji / non-BMP / accented text with delays** — typed per Unicode scalar, never split mid-char. (Task 1 test)

---

### Task 1: Rust timing & arg parsing (pure logic)

**Files:**
- Create: `lib/RustKeyPress/src/lib.rs`
- Modify: `lib/RustKeyPress/Cargo.toml` (add `edition = "2021"`, `enigo = "0.6.1"`, `rand = "0.9"`, `[lib] name = "message_keypress"`, `[[bin]] name = "MessageKeyPress"`)

**Interfaces:**
- Produces:
  - `pub enum Timing { Instant, Fixed(u64), Random { min: u64, max: u64 } }` (derive `Debug, PartialEq`)
  - `pub fn parse_args(args: &[String]) -> Result<Timing, String>` (args exclude program name)
  - `pub fn next_delay<R: rand::Rng>(timing: &Timing, rng: &mut R) -> Option<std::time::Duration>` (`None` for `Instant`)
  - `pub fn chunks(message: &str, timing: &Timing) -> Vec<String>` — whole message as one chunk for `Instant`, else one `String` per `char`

- [ ] **Step 1: Write failing tests** in `lib.rs` `#[cfg(test)] mod tests`:
  - `parse_args(&[])` == `Ok(Timing::Instant)`
  - `["--delay","75"]` → `Ok(Fixed(75))`
  - `["--min","30","--max","150"]` → `Ok(Random{min:30,max:150})`
  - `["--min","200","--max","50"]` → `Ok(Random{min:50,max:200})` (swap)
  - `["--delay","-5"]`, `["--delay","abc"]`, `["--delay"]`, `["--min","10"]`, `["--bogus"]`, `["--delay","5","--min","1","--max","2"]` → all `Err(_)`
  - `next_delay(&Fixed(75), rng)` == `Some(Duration::from_millis(75))`
  - `next_delay(&Random{min:30,max:150}, rng)` over 1000 draws all within 30..=150 ms
  - `next_delay(&Random{min:40,max:40}, rng)` == 40 ms
  - `next_delay(&Instant, rng)` == `None`
  - `chunks("héllo 👋", &Fixed(1))` == `["h","é","l","l","o"," ","👋"]`; `chunks("abc", &Instant)` == `["abc"]`

- [ ] **Step 2:** `cd lib/RustKeyPress && cargo test --lib` → FAIL (items undefined). If enigo blocks the Linux build on missing system libs, run the same via `cargo.exe test --lib` from a Windows path (see Task 2 Step 3).
- [ ] **Step 3:** Implement the four items. Random uses `rng.random_range(min..=max)`.
- [ ] **Step 4:** `cargo test --lib` → all PASS.
- [ ] **Step 5:** Commit `feat(rust): [TP-1] add timing and arg parsing for typing delays`.

### Task 2: Rust binary — stdin input, enigo 0.6, typing loop

**Files:**
- Modify: `lib/RustKeyPress/src/main.rs` (rewrite)
- Modify: `src/MessageKeyPress.exe` (rebuilt artifact)

**Interfaces:**
- Consumes: Task 1 `parse_args`, `next_delay`, `chunks`, `Timing`.
- Produces: CLI contract — `MessageKeyPress.exe [--delay N | --min A --max B]`, message on stdin;
  exit 0 on success, exit 2 with message on stderr for bad args, exit 1 for enigo/stdin errors.

- [ ] **Step 1:** `main`: parse args (exit 2 on `Err`), read stdin to `String`, `Enigo::new(&Settings::default())`,
  for each chunk `enigo.text(&chunk)` then sleep `next_delay` if `Some`. Use `rand::rng()`.
  Do not sleep after the final chunk.
- [ ] **Step 2:** `cargo build` (or `cargo.exe build` per Step 3) compiles with no warnings.
- [ ] **Step 3: Build Windows release.** cargo.exe on a `\\wsl$` path is unreliable, so copy the crate
  to a Windows dir and build there:
  `rsync -a --delete --exclude target lib/RustKeyPress/ /mnt/c/Users/spder/tmp/RustKeyPress/ && (cd /mnt/c/Users/spder/tmp/RustKeyPress && cargo.exe build --release)`
  then `cp /mnt/c/Users/spder/tmp/RustKeyPress/target/release/MessageKeyPress.exe src/`.
  Expected: build succeeds, `src/MessageKeyPress.exe` updated.
- [ ] **Step 4: Arg-error smoke test:** `echo hi | src/MessageKeyPress.exe --delay abc; echo $?` → stderr message, `2`.
- [ ] **Step 5: Manual typing check (user):** focus Notepad, then from PowerShell
  `"Hello 👋 world" | .\MessageKeyPress.exe --min 30 --max 150` → text appears with visible uneven pacing.
  Note: this hands control to the user; record the result.
- [ ] **Step 6:** Commit `feat(rust): [TP-1] type per char from stdin with fixed or random delay`.

### Task 3: Node action → job mapping

**Files:**
- Create: `src/actions.js`
- Create: `test/actions.test.js`
- Modify: `package.json` (`"test": "node --test test/"`)

**Interfaces:**
- Produces: `module.exports = { buildJob, DEFAULTS }` where
  `buildJob(actionId: string, data: Array<{id, value}>) -> { message: string, args: string[] } | null`
  (`null` for unknown action ids or `message_keypress_stop`), and
  `DEFAULTS = { delay: 50, min: 30, max: 150 }`.
- Data ids (TP requires plugin-wide unique ids): message `message_keypress_data` (existing action),
  `message_keypress_delay_message` + `message_keypress_delay` (delay action),
  `message_keypress_random_message` + `message_keypress_min` + `message_keypress_max` (random action).

- [ ] **Step 1: Write failing tests:**
  - type_message with `"hi"` → `{message:"hi", args:[]}`
  - delay action with `"75"` → `args ["--delay","75"]`
  - delay action with `""`, `"abc"`, `"-10"` → `["--delay","50"]`; `"12.7"` → `["--delay","12"]`
  - random with `"20"`/`"90"` → `["--min","20","--max","90"]`; with blanks → `["--min","30","--max","150"]`
  - missing data entry for the delay field → default used
  - `buildJob("message_keypress_stop", [])` and unknown id → `null`
- [ ] **Step 2:** `npm test` → FAIL (module missing).
- [ ] **Step 3:** Implement `buildJob`; number parsing = `parseInt(v, 10)`, default if `NaN` or `< 0`.
- [ ] **Step 4:** `npm test` → PASS.
- [ ] **Step 5:** Commit `feat(node): [TP-1] map typing actions to binary args`.

### Task 4: Node typing queue with stop

**Files:**
- Create: `src/typer.js`
- Create: `test/typer.test.js`

**Interfaces:**
- Consumes: job shape `{ message, args }` from Task 3.
- Produces: `createTyper({ spawnFn, binPath, onTypingChange, log }) -> { enqueue(job), stopAll(), isBusy() }`
  - `spawnFn` has `child_process.spawn` signature; tests pass a fake returning an `EventEmitter`
    with `stdin` (`write`/`end` spies) and `kill()`.
  - `onTypingChange(bool)` called only on transitions.

- [ ] **Step 1: Write failing tests** (fake spawn):
  - enqueue one job → spawn called once with `(binPath, job.args)`, stdin gets `job.message` then `end`; `onTypingChange(true)`
  - enqueue two jobs → second spawn only after first emits `close`; `onTypingChange(false)` once, after second closes
  - empty message → no spawn, no `onTypingChange(true)`
  - `stopAll()` while running with one queued → `kill()` called, queued job never spawned, `onTypingChange(false)`
  - **stop → enqueue → stale close:** stopAll, enqueue job B (spawns), then old child emits `close` → B still active, no extra spawn, no `false`
  - `stopAll()` when idle → no throw, no callbacks
  - spawn child emits `error` (ENOENT) → `log` called with `"ERROR"`, next queued job spawns, final state `false`
  - `close` after `error` on the same child is handled once (no double-advance)
- [ ] **Step 2:** `npm test` → FAIL.
- [ ] **Step 3:** Implement. Track the active child by identity; ignore `close`/`error` from any child
  that is not the current one; guard against double-finish per child. Swallow `EPIPE` on stdin.
- [ ] **Step 4:** `npm test` → PASS.
- [ ] **Step 5:** Commit `feat(node): [TP-1] add serial typing queue with stop`.

### Task 5: Wire plugin + manifest

**Files:**
- Modify: `src/index.js`
- Modify: `base/Windows/TPMessageKeyPress/entry.tp`

**Interfaces:**
- Consumes: `buildJob` (Task 3), `createTyper` (Task 4).

- [ ] **Step 1:** `index.js`: create typer with `spawn` from `child_process`, `binPath = 'MessageKeyPress.exe'`
  (same resolution as today), `onTypingChange = b => TPClient.stateUpdate('message_keypress_typing', String(b))`.
  Action handler: `message_keypress_stop` → `stopAll()`; else `buildJob` → `enqueue`, warn on `null`.
  Replace `TPClient.logIt` with local `logIt`. On TP `Close` event, `stopAll()` then exit.
- [ ] **Step 2:** `entry.tp`: add three actions per spec table. Delay data: `type: "number"`, `allowDecimals: false`,
  `minValue: 0`, defaults `50`/`30`/`150`. Formats:
  - `Message KeyPress: Type {$message_keypress_delay_message$} with {$message_keypress_delay$} ms delay`
  - `Message KeyPress: Type {$message_keypress_random_message$} with random {$message_keypress_min$}-{$message_keypress_max$} ms delay`
  - `Message KeyPress: Stop all typing`
  Bump `version` to `2100` and `TPMessageKeypress_Version` to `"2.1.0"`.
- [ ] **Step 3:** `node -e "JSON.parse(require('fs').readFileSync('base/Windows/TPMessageKeyPress/entry.tp'))"` → no error; `npm test` → PASS.
- [ ] **Step 4: Manual check (user):** `npm run build-win`, install the `.tpp`, verify all four actions,
  Stop mid-message, and that the typing state goes false at the end.
- [ ] **Step 5:** Commit `feat(plugin): [TP-1] add delay, random delay and stop typing actions`.

### Task 6: Docs & version

**Files:**
- Modify: `README.md`, `package.json` (`"version": "2.1.0"`)

- [ ] **Step 1:** README: v2.1.0 change log entry (new actions, stdin input removes the ~4000 char cap,
  queued typing, enigo upgrade); document the four actions; drop "max 4000 characters"; build notes
  for rebuilding the exe (Task 2 Step 3 command, generalised).
- [ ] **Step 2:** `npm test` → PASS.
- [ ] **Step 3:** Commit `docs(readme): [TP-1] document typing delay actions for v2.1.0`.
