# v3.0.0 Rust Plugin Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the Node wrapper and the per-message Rust child
process with one Rust binary that is the Touch Portal plugin, and build
Windows/macOS/Linux `.tpp` files in GitHub Actions.

**Architecture:**
- One crate at the repo root.
  - The library holds all pure logic: escapes, chunking, timing, job
    building, the Touch Portal protocol, and a typing loop that is
    generic over a `Keys` trait.
  - It also exposes `serve(stream, factory)`, which runs the whole
    plugin over a `TcpStream`, so it can be tested against a fake
    Touch Portal on a local `TcpListener`.
- `main.rs` connects to Touch Portal, implements `Keys` with enigo, and
  calls `serve`.
- Threads:
  - The main thread runs the typing loop and owns enigo.
  - A reader thread turns socket lines into `Command`s on an `mpsc`
    channel.
  - The typing loop waits on that channel (with `recv_timeout` for
    delays), so Stop and Close interrupt it without shared flags.

**Tech Stack:** Rust 2021, enigo 0.6.1 (default features), rand 0.9,
serde + serde_json, GitHub Actions, bash + Python's `zipfile` for
packaging.

**Spec:** `docs/superpowers/specs/2026-12-21-rust-plugin-design.md`

## Global Constraints

- Plugin id `TouchPortal_MessageKeyPress`; Touch Portal is at
  `127.0.0.1:12136`; messages are one JSON object per line ending in
  `\n`.
- The pair message is exactly `{"type":"pair","id":"TouchPortal_MessageKeyPress"}`.
- The state message is exactly
  `{"type":"stateUpdate","id":"message_keypress_typing","value":"true"}`
  (or `"false"`). Send it only when the value changes.
- Action ids:
  - `message_keypress_type_message`, with data `message_keypress_data`;
  - `message_keypress_type_message_delay`, with data
    `message_keypress_delay_message` and `message_keypress_delay`;
  - `message_keypress_type_message_random`, with data
    `message_keypress_random_message`, `message_keypress_min` and
    `message_keypress_max`;
  - `message_keypress_stop`.
- Defaults are delay 50, min 30, max 150. `MAX_DELAY` is 5000. Blank,
  non-numeric or negative input falls back to the default, and the
  value is then clamped to 5000. Parsing follows JS `parseInt`: leading
  whitespace and an optional sign are allowed, leading digits are
  taken, and the rest is ignored.
- Random `min` and `max` are put in order (swapped if min > max).
- Escape grammar is identical to v2.3.0 `applyEscapes` (`src/actions.js`):
  - `\n` is Enter. `\s`, `\c` and `\a` (Shift=1, Ctrl=2, Alt=4) placed
    before `\n` add modifiers, which OR together.
  - `\\` before such a run gives a literal backslash plus the next
    character.
  - Any other backslash is literal.
  - Real `\r\n`, `\r` and `\n` characters are each one plain Enter.
- U+E000–U+E007 in a message are ordinary text. The PUA hand-off is
  gone.
- Instant-mode text pieces are at most **32** chars (Unicode scalars).
- `press_enter`: press Shift, Control, Alt in that order. Click Return
  only if every press succeeded. Always release in reverse order, and
  return the first error.
- Binary name `touchportal_messagekeypress`; crate version `3.0.0`;
  entry.tp version `3000`.
- `.tpp` names: `TPMessageKeyPress-Win.tpp`, `TPMessageKeyPress-Mac.tpp`,
  `TPMessageKeyPress-Linux.tpp`. Each zip holds a top-level
  `TPMessageKeyPress/` folder.
- Dependencies are only enigo, rand, serde and serde_json. No tokio and
  no Touch Portal SDK crate.
- **Local test command (WSL):** `cargo test --lib`. Linux enigo needs
  libxkbcommon, which isn't installed in WSL; the library never uses
  enigo, so `--lib` links without it.
- **Full build/test runs on Windows cargo from WSL:**
  `rsync -a --delete --exclude target --exclude .git ./ /mnt/c/Users/spder/tmp/tpmkp/ && cd /mnt/c/Users/spder/tmp && cmd.exe /c "cd /d C:\Users\spder\tmp\tpmkp && cargo test && cargo build --release"`
- **Never run the built binary locally.** It connects to Touch Portal
  and types into the focused window.
- Commits use Conventional Commits with `[TP-1]` in the subject, body
  lines of at most 100 chars, and end with
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **A multi-byte UTF-8 char (emoji, accented letter) split across two
   socket reads** must decode to the same message. `LineBuffer` splits
   bytes, not strings. Test in Task 2.
2. **Stop pressed during a 5000 ms delay** must take effect within
   milliseconds, and no further pieces may be typed. Test in Task 3.
3. **An action that arrives while another is typing** is queued FIFO,
   not interleaved or dropped, and doesn't shorten the current delay.
   Test in Task 3.
4. **The keyboard backend failing** (enigo can't start: no X display,
   no macOS Accessibility) costs that job only. The plugin stays
   connected and the next job retries creation. Test in Task 3.
5. **Odd action payloads** must not panic:
   - a missing `data` array;
   - a value of `null`, a number, or a missing data id;
   - an unknown action id;
   - a `closePlugin` for another plugin id.
   Tests in Tasks 1 and 2.

---

### Task 1: Crate at repo root with the ported pure logic

**Files:**
- Move: `lib/RustKeyPress/Cargo.toml`, `Cargo.lock` and `src/` to the
  repo root (`git mv`). Delete `lib/`.
- Modify: `Cargo.toml`:
  - set `name = "touchportal_messagekeypress"` and `version = "3.0.0"`;
  - add `serde = { version = "1", features = ["derive"] }` and
    `serde_json = "1"`;
  - `[lib] name = "message_keypress"`;
  - `[[bin]] name = "touchportal_messagekeypress"`.
- Create: `src/timing.rs`, `src/escapes.rs`, `src/chunk.rs`, `src/job.rs`.
- Modify: `src/lib.rs` becomes module declarations plus re-exports.
- Modify: `src/main.rs` is reduced to an empty `fn main() {}`. Task 4
  fills it in.
- Leave the Node files in place. Task 5 deletes them, so they stay
  available as the reference while porting.

**Interfaces (Produces):**
- `timing::Timing { Instant, Fixed(u64), Random { min: u64, max: u64 } }`
  (derive Debug, Clone, PartialEq);
  `timing::next_delay<R: rand::Rng>(&Timing, &mut R) -> Option<Duration>`
  (unchanged).
- `chunk::Mods { shift, ctrl, alt }` with `Mods::from_mask(u32)`
  (unchanged); `chunk::Piece { Text(String), Enter(Mods) }`.
- `escapes::Token { Char(char), Enter(Mods) }` (derive Debug, Clone,
  Copy, PartialEq); `escapes::parse(message: &str) -> Vec<Token>`.
- `chunk::chunks(tokens: &[Token], timing: &Timing) -> Vec<Piece>`;
  `chunk::INSTANT_RUN_MAX: usize = 32`.
- `job::DataItem { id: String, value: Option<String> }`;
  `job::Job { pieces: Vec<Piece>, timing: Timing }`;
  `job::DEFAULT_DELAY = 50`, `DEFAULT_MIN = 30`, `DEFAULT_MAX = 150`,
  `MAX_DELAY = 5000`;
  `job::to_ms(value: Option<&str>, fallback: u64) -> u64`;
  `job::build_job(action_id: &str, data: &[DataItem]) -> Option<Job>`.
  `build_job` returns `None` for an unknown action id (including
  `message_keypress_stop`) or a message that parses to no tokens.

- [ ] **Step 1: Move the crate and confirm the old tests still pass**

`git mv` the crate to the root, update `Cargo.toml` as above, and add
`target/` to `.gitignore`.
Run: `cargo test --lib`
Expected: the existing 22 tests pass. This proves `--lib` links in WSL
without libxkbcommon.

- [ ] **Step 2: Write the failing tests for `escapes::parse`**

Port every escape test in `test/actions.test.js` (lines 99–190) to
`#[cfg(test)]` tests in `src/escapes.rs`, with the same input strings.
Expected outputs change form:
- each `'\n'` in the old expected string becomes
  `Token::Enter(Mods::default())`;
- each PUA char `U+E000+m` becomes `Token::Enter(Mods::from_mask(m))`;
- every other char becomes `Token::Char(c)`.

Add a helper `fn toks(s: &str) -> Vec<Token>` that maps plain chars
with `'\n'` as plain Enter, to keep expectations readable. Add these
tests:

```rust
#[test]
fn pua_chars_in_input_are_text() {
    assert_eq!(parse("a\u{E001}b"), vec![Token::Char('a'), Token::Char('\u{E001}'), Token::Char('b')]);
}
#[test]
fn real_crlf_cr_lf_are_one_enter_each() {
    let e = Token::Enter(Mods::default());
    assert_eq!(parse("a\r\nb\rc\nd"), vec![Token::Char('a'), e, Token::Char('b'), e, Token::Char('c'), e, Token::Char('d')]);
}
#[test]
fn literal_backslash_before_modifier_run() {
    // `\\c\n` types `\c` then a plain Enter
    assert_eq!(parse("\\\\c\\n"), vec![Token::Char('\\'), Token::Char('c'), Token::Enter(Mods::default())]);
}
#[test]
fn trailing_backslash_is_literal() {
    assert_eq!(parse("a\\"), vec![Token::Char('a'), Token::Char('\\')]);
}
```

- [ ] **Step 3: Run them and see them fail**

Run: `cargo test --lib escapes`
Expected: compile error or failure, because `parse` doesn't exist yet.

- [ ] **Step 4: Implement `escapes::parse`**

Port the `applyEscapes` and `parseRun` tokenizer. It works on a
`Vec<char>`. Before tokenizing, normalize real `\r\n` and `\r` to
`\n`. A real `\n` char becomes a plain Enter.

- [ ] **Step 5: Rework `chunk::chunks` over tokens with the 32-char cap, and rewrite the old chunk tests**

Changes to the tests in the old `lib.rs`:
- Delete the `parse_args` tests (`no_args_is_instant`,
  `delay_flag_is_fixed`, `min_max_is_random`, `bad_args_are_errors`).
  Task 1's `build_job` tests cover `min_greater_than_max_is_swapped`.
- Rewrite each PUA-fed chunk test (`instant_shift_enter`,
  `delayed_ctrl_enter`, `all_modifiers_enter`,
  `modified_and_plain_enter_mix`) to feed `parse("…\\s\\n…")` output
  into `chunks`, with the same expected pieces.
- Delete `out_of_range_private_use_is_text`. `pua_chars_in_input_are_text`
  replaces it.
- Keep the remaining chunk tests and the `next_delay` tests, adapted
  to take tokens.

Add:

```rust
#[test]
fn instant_text_runs_cap_at_32_chars() {
    let s = "x".repeat(70);
    let p = chunks(&parse(&s), &Timing::Instant);
    assert_eq!(p, vec![Piece::Text("x".repeat(32)), Piece::Text("x".repeat(32)), Piece::Text("x".repeat(6))]);
}
#[test]
fn instant_cap_counts_unicode_scalars() {
    let s = "é".repeat(33);
    let p = chunks(&parse(&s), &Timing::Instant);
    assert_eq!(p, vec![Piece::Text("é".repeat(32)), Piece::Text("é".to_string())]);
}
```

Run: `cargo test --lib chunk`. They fail first. Implement, then run
again and they pass.

- [ ] **Step 6: Write the failing `job` tests**

Port every `buildJob` test in `test/actions.test.js` (lines 7–97 and
the per-action loops at 160–190). Translate the old `args` expectations
to `Timing`:
- `[]` becomes `Instant`;
- `['--delay','75']` becomes `Fixed(75)`;
- `['--min','20','--max','90']` becomes `Random{min:20,max:90}`.

Translate the old `message` expectations to `pieces` by comparing with
`chunks(&parse(msg), &timing)`. Add:

```rust
#[test]
fn to_ms_follows_parse_int() {
    assert_eq!(to_ms(Some(" 12"), 50), 12);
    assert_eq!(to_ms(Some("+5"), 50), 5);
    assert_eq!(to_ms(Some("12abc"), 50), 12);
    assert_eq!(to_ms(Some("12.7"), 50), 12);
    assert_eq!(to_ms(Some("-10"), 50), 50);
    assert_eq!(to_ms(Some(""), 50), 50);
    assert_eq!(to_ms(Some("abc"), 50), 50);
    assert_eq!(to_ms(None, 50), 50);
    assert_eq!(to_ms(Some("99999999999999999999"), 50), 5000);
}
#[test]
fn min_greater_than_max_is_swapped() {
    let j = build_job("message_keypress_type_message_random", &[
        item("message_keypress_random_message", "hi"), item("message_keypress_min", "200"), item("message_keypress_max", "50"),
    ]).unwrap();
    assert_eq!(j.timing, Timing::Random { min: 50, max: 200 });
}
#[test]
fn empty_or_missing_message_is_none() {
    assert!(build_job("message_keypress_type_message", &[item("message_keypress_data", "")]).is_none());
    assert!(build_job("message_keypress_type_message", &[]).is_none());
    assert!(build_job("message_keypress_type_message", &[DataItem { id: "message_keypress_data".into(), value: None }]).is_none());
}
#[test]
fn stop_and_unknown_actions_are_none() {
    assert!(build_job("message_keypress_stop", &[]).is_none());
    assert!(build_job("nope", &[item("message_keypress_data", "hi")]).is_none());
}
```

`item(id, v)` is a test helper that builds `DataItem` with `Some(v)`.

- [ ] **Step 7: Run them and see them fail**

Run: `cargo test --lib job`. Expected: they fail.

- [ ] **Step 8: Implement `to_ms` and `build_job`**

`to_ms` parses into a `u128` with saturation, so huge inputs clamp to
5000 instead of overflowing.

- [ ] **Step 9: Run the full library suite and clippy**

Run: `cargo test --lib && cargo clippy --lib --tests -- -D warnings && cargo fmt --check`
Expected: all pass and clippy is clean.

- [ ] **Step 10: Commit**

```bash
git add -A Cargo.toml Cargo.lock src lib .gitignore
git commit -m "refactor(rust): [TP-1] move crate to root and port escapes and job building"
```

### Task 2: Touch Portal protocol and logging

**Files:**
- Create: `src/protocol.rs`, `src/log.rs`.

**Interfaces:**
- Consumes: `job::DataItem`.
- Produces:
  - `protocol::PLUGIN_ID: &str = "TouchPortal_MessageKeyPress"`;
  - `protocol::Incoming { Info, Action { action_id: String, data: Vec<DataItem> }, ClosePlugin { plugin_id: String }, Other }`;
  - `protocol::decode(line: &str) -> Result<Incoming, String>`. A
    `data` value that is a string stays as it is; a number or bool is
    stringified; `null` becomes `None`; a missing `data` gives an empty
    vec. Any other `type` gives `Other`. Invalid JSON gives `Err`;
  - `protocol::pair_line() -> String` and
    `protocol::state_line(typing: bool) -> String`. Both include the
    trailing `\n`;
  - `protocol::LineBuffer` with `new()` and
    `push(&mut self, bytes: &[u8]) -> Vec<String>`. It splits on
    `b'\n'`, keeps any partial tail, and decodes each complete line
    with `String::from_utf8_lossy` after splitting. A trailing `\r` is
    trimmed;
  - `log::iso8601(t: std::time::SystemTime) -> String` (UTC with
    milliseconds and a `Z`);
  - `log::log(level: &str, msg: &str)`, which writes
    `{iso} : TouchPortal_MessageKeyPress :{level}: {msg}` to stderr.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn decodes_action_with_mixed_values() {
    let m = decode(r#"{"type":"action","pluginId":"TouchPortal_MessageKeyPress","actionId":"message_keypress_type_message_delay","data":[{"id":"message_keypress_delay_message","value":"hi"},{"id":"message_keypress_delay","value":75},{"id":"x","value":null}]}"#).unwrap();
    assert_eq!(m, Incoming::Action { action_id: "message_keypress_type_message_delay".into(), data: vec![
        DataItem { id: "message_keypress_delay_message".into(), value: Some("hi".into()) },
        DataItem { id: "message_keypress_delay".into(), value: Some("75".into()) },
        DataItem { id: "x".into(), value: None },
    ]});
}
#[test]
fn action_without_data_has_empty_vec() { /* {"type":"action","actionId":"message_keypress_stop"} → data: vec![] */ }
#[test]
fn decodes_close_info_and_other() {
    // closePlugin carries its pluginId; "info" → Info; "settings", "up", "broadcast", "listChange" → Other
}
#[test]
fn garbage_is_err() { assert!(decode("not json").is_err()); assert!(decode("[1,2]").is_err()); }
#[test]
fn encodes_pair_and_state() {
    assert_eq!(pair_line(), "{\"type\":\"pair\",\"id\":\"TouchPortal_MessageKeyPress\"}\n");
    assert_eq!(state_line(true), "{\"type\":\"stateUpdate\",\"id\":\"message_keypress_typing\",\"value\":\"true\"}\n");
    assert_eq!(state_line(false), "{\"type\":\"stateUpdate\",\"id\":\"message_keypress_typing\",\"value\":\"false\"}\n");
}
#[test]
fn line_buffer_joins_partial_lines() {
    let mut b = LineBuffer::new();
    assert_eq!(b.push(b"{\"a\""), Vec::<String>::new());
    assert_eq!(b.push(b":1}\n{\"b\":2}\n{\"c\""), vec!["{\"a\":1}".to_string(), "{\"b\":2}".to_string()]);
    assert_eq!(b.push(b":3}\r\n"), vec!["{\"c\":3}".to_string()]);
}
#[test]
fn line_buffer_survives_utf8_split_across_reads() {
    let line = "{\"v\":\"héllo 👋\"}\n".as_bytes();
    let cut = line.iter().position(|&b| b == 0xF0).unwrap() + 2; // middle of the emoji
    let mut b = LineBuffer::new();
    assert!(b.push(&line[..cut]).is_empty());
    assert_eq!(b.push(&line[cut..]), vec!["{\"v\":\"héllo 👋\"}".to_string()]);
}
#[test]
fn iso8601_formats_utc_millis() {
    use std::time::{Duration, UNIX_EPOCH};
    assert_eq!(iso8601(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
    assert_eq!(iso8601(UNIX_EPOCH + Duration::from_millis(951_782_400_123)), "2000-02-29T00:00:00.123Z");
    assert_eq!(iso8601(UNIX_EPOCH + Duration::from_secs(1_798_243_199)), "2026-12-25T23:59:59.000Z");
}
```

Fill in the two commented test bodies with real assertions, as their
comments describe.

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test --lib protocol log`. Expected: they fail.

- [ ] **Step 3: Implement `protocol.rs` and `log.rs`**

Decode through `serde_json::Value`, which lets mixed value types
through. Build both outgoing lines with `serde_json::json!`; key order
must match the asserted strings, so if `json!` reorders keys, use
`format!`. `iso8601` uses the days-from-civil algorithm, with no new
dependency.

- [ ] **Step 4: Run them and see them pass, then run clippy**

Run: `cargo test --lib && cargo clippy --lib --tests -- -D warnings && cargo fmt --check`
Expected: everything passes.

- [ ] **Step 5: Commit**

`feat(rust): [TP-1] add Touch Portal protocol codec and logging`

### Task 3: The typing loop (queue, Stop, Close, keyboard retry)

**Files:**
- Create: `src/typer.rs`.

**Interfaces:**
- Consumes: `Job`, `Piece`, `Mods`, `next_delay`, `log::log`.
- Produces:
  - `pub trait Keys { fn text(&mut self, s: &str) -> Result<(), String>; fn enter(&mut self, mods: Mods) -> Result<(), String>; }`
  - `pub trait KeysFactory { type Keys: Keys; fn create(&mut self) -> Result<Self::Keys, String>; }`
  - `pub enum Command { Job(Job), Stop, Close(i32) }`
  - `pub fn run_typer<F: KeysFactory>(rx: &Receiver<Command>, factory: &mut F, on_typing: &mut dyn FnMut(bool)) -> i32`.
    It returns the code from `Close(code)`, or 1 if the channel
    disconnects.

Behaviour (binding):
- Jobs run in FIFO order from a local `VecDeque`.
- `on_typing(true)` is called when a job starts while typing is false.
  `on_typing(false)` is called once when the queue drains, or on Stop
  while typing. It is never called twice in a row with the same value.
- Keys are held as `Option<F::Keys>`:
  - They are created at job start if `None`.
  - If creation fails, the plugin logs ERROR, drops the job and moves
    on.
  - If any `text` or `enter` returns `Err`, it logs ERROR, abandons the
    rest of that job, and sets the keys to `None`.
- Between pieces (not after the last), `next_delay` gives the wait:
  - The loop waits with `recv_timeout` until a deadline.
  - An arriving `Job` is queued and the wait continues to the same
    deadline.
  - `Stop` clears the queue, abandons the current job, and sets typing
    false.
  - `Close(c)` returns `c` immediately.
  - With no delay (Instant), the loop calls `try_recv` between pieces
    and handles each `Command` the same way.
- When idle, it blocks on `recv`. Stop while idle does nothing and
  sends no state change.

- [ ] **Step 1: Write the failing tests**

Fake setup in the test module:
- `FakeKeys` pushes `"T:<text>"` or `"E:<mask>"` into an
  `Rc<RefCell<Vec<String>>>`. It can fail on a chosen call number.
- `FakeFactory` counts `create` calls and fails on configured attempts.
- A helper `job(msg, timing)` returns
  `Job { pieces: chunks(&parse(msg), &timing), timing }`.

Typical test shape: send commands on the channel, then `Close(0)`, call
`run_typer` on the test thread, and assert on the log, the states and
the return code.

```rust
#[test] fn jobs_type_in_order_and_state_toggles_once() {
    // send Job("ab", Instant), Job("cd", Instant), Close(0)
    // log == ["T:ab","T:cd"], states == [true,false], returns 0
}
#[test] fn stop_during_long_delay_is_prompt_and_types_nothing_more() {
    // send Job("ab", Fixed(5000)); spawn thread: sleep 50ms, send Stop, send Close(0)
    // elapsed < 1000ms, log == ["T:a"], states == [true,false]
}
#[test] fn job_arriving_mid_delay_is_queued_not_interleaved() {
    // send Job("ab", Fixed(100)); spawn thread: sleep 20ms, send Job("c", Instant), sleep 300ms, send Close(0)
    // log == ["T:a","T:b","T:c"], elapsed >= 100ms
}
#[test] fn stop_clears_pending_jobs() {
    // Job("ab", Fixed(200)), Job("zz", Instant); thread: 50ms → Stop, then Job("q", Instant), Close(0)
    // log == ["T:a","T:q"], states == [true,false,true,false]
}
#[test] fn stop_when_idle_sends_no_state() { /* Stop, Close(0) → states == [] */ }
#[test] fn keyboard_create_failure_drops_job_and_retries_next() {
    // factory fails attempt 1 only; Job("ab"), Job("cd"), Close(0) → log == ["T:cd"], creates == 2, states == [true,false]
}
#[test] fn keys_error_mid_job_abandons_job_and_recreates() {
    // keys fail on their 1st call; Job("ab", Fixed(0)), Job("cd", Instant), Close(0)
    // first job abandoned after the failed call, creates == 2, log ends with "T:cd"
}
#[test] fn close_mid_delay_returns_code_immediately() {
    // Job("ab", Fixed(5000)); thread: 50ms → Close(7) → returns 7, elapsed < 1000ms
}
#[test] fn disconnected_channel_returns_1() { /* drop sender → returns 1 */ }
#[test] fn enter_pieces_reach_keys() { /* Job("a\\s\\nb", Instant) → ["T:a","E:1","T:b"] */ }
```

Fill in each commented body with real assertions, as the comment
describes.

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test --lib typer`. Expected: they fail.

- [ ] **Step 3: Implement `run_typer`**

- [ ] **Step 4: Run them and see them pass, then run the full suite and clippy**

Run: `cargo test --lib && cargo clippy --lib --tests -- -D warnings && cargo fmt --check`
Expected: everything passes. Run the typer tests 5 times
(`for i in 1 2 3 4 5; do cargo test --lib typer -q || break; done`)
to rule out timing flakiness.

- [ ] **Step 5: Commit**

`feat(rust): [TP-1] add serial typing loop with stop, close and keyboard retry`

### Task 4: `serve` over a socket, plus the enigo binary

**Files:**
- Create: `src/serve.rs`.
- Modify: `src/main.rs`.
- Test: an integration test in `src/serve.rs` `#[cfg(test)]` using
  `std::net::TcpListener` on `127.0.0.1:0`.

**Interfaces:**
- Consumes: everything above.
- Produces: `pub fn serve<F: KeysFactory>(stream: TcpStream, factory: &mut F) -> i32`.
  1. Write `pair_line()`.
  2. Spawn a reader thread on `stream.try_clone()`. The thread reads
     into `LineBuffer`, decodes each line, and maps it to a command:
     - `Action` with `message_keypress_stop` becomes `Stop`;
     - any other `Action` that `build_job` returns `Some` for becomes
       `Job`;
     - an `Action` where `build_job` returns `None` is logged as WARN;
     - `ClosePlugin` with our id becomes `Close(0)` and the reader
       ends. With another id it is ignored;
     - `Info` is logged as DEBUG;
     - `Other` is ignored;
     - a decode error is logged as ERROR;
     - EOF becomes `Close(0)`, and a read error becomes `Close(1)`.
  3. Run `run_typer` with `on_typing` writing `state_line` to the
     stream. A write error is logged, not fatal.
  4. Return its code, after `shutdown(Both)` on the stream.
- `main.rs`:
  - `EnigoKeys(Enigo)` implements `Keys`. `text` calls `enigo.text`;
    `enter` calls the moved `press_enter`, unchanged.
  - `EnigoFactory` implements `KeysFactory`, calling
    `Enigo::new(&Settings::default())`.
  - `main` connects to `127.0.0.1:12136`. On failure it logs ERROR and
    exits 1. Otherwise it calls `std::process::exit(serve(stream, &mut EnigoFactory))`.

- [ ] **Step 1: Write the failing integration tests**

```rust
#[test] fn full_session_over_tcp() {
    // listener on 127.0.0.1:0; spawn serve(TcpStream::connect(addr), &mut FakeFactory) on a thread
    // accept; read line → pair_line() (trimmed)
    // write action type_message "hi" → read lines: state_line(true), state_line(false); fake log == ["T:hi"]
    // write {"type":"closePlugin","pluginId":"TouchPortal_MessageKeyPress"} → serve returns 0
}
#[test] fn close_for_other_plugin_is_ignored_then_eof_exits_0() { /* closePlugin with "Other" id, then drop server side → returns 0 */ }
#[test] fn garbage_and_unknown_lines_do_not_kill_the_session() { /* "junk\n", {"type":"settings"}, unknown actionId, then a real action still types */ }
```

Use a `FakeFactory` whose keys log into an `Arc<Mutex<Vec<String>>>`:
`serve` runs on another thread, so the Task 3 `Rc` fakes won't work.
Set a 5 s read timeout on the test's accepted socket so a hang fails
the test instead of blocking forever.

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test --lib serve`. Expected: they fail.

- [ ] **Step 3: Implement `serve` and `main.rs`**

- [ ] **Step 4: Build and test on Windows**

Run the full build/test command from Global Constraints.
Expected:
- `cargo test` passes on Windows. That includes compiling `main.rs`
  with enigo.
- The release build produces
  `C:\Users\spder\tmp\tpmkp\target\release\touchportal_messagekeypress.exe`.

Also run `cargo clippy --all-targets -- -D warnings` through the same
cmd.exe path. Expected: clean.

- [ ] **Step 5: Commit**

`feat(rust): [TP-1] run the plugin over the Touch Portal socket with enigo`

### Task 5: Packaging, plus removal of Node and the old layout

**Files:**
- Create:
  - `package/entry.tp.template`: the current
    `base/Windows/TPMessageKeyPress/entry.tp` with
    `"version": {{VERSION_CODE}}`,
    `"TPMessageKeypress_Version": "{{VERSION}}"` and
    `"plugin_start_cmd": {{START_CMD}}`. `START_CMD` is a JSON string
    literal, quotes included;
  - `package/start.sh`;
  - `scripts/package.sh`.
- Move: `base/Windows/TPMessageKeyPress/tp-message-keypress.png` to
  `package/tp-message-keypress.png`.
- Delete:
  - `base/`, `src/actions.js`, `src/index.js`, `src/typer.js` and
    `src/MessageKeyPress.exe`;
  - `test/`, `package.json`, `package-lock.json`, `.npmrc` and the
    empty `node` file.
- Modify: `.gitignore`. Keep `target/`, `Installers/` and `dist/`, and
  drop the Node-specific sections.

**Interfaces:**
- `scripts/package.sh <win|mac|linux> <path-to-binary> <out-dir>`:
  - Reads the version from `Cargo.toml` and computes the version code
    as `major*1000 + minor*100 + patch`.
  - Renders entry.tp, using the start commands from the spec:
    - win: `"\"%TP_PLUGIN_FOLDER%TPMessageKeyPress\\touchportal_messagekeypress.exe\""`;
    - mac/linux: `"sh \"%TP_PLUGIN_FOLDER%TPMessageKeyPress/start.sh\""`.
  - Stages `TPMessageKeyPress/` in a temp dir with entry.tp, the icon,
    the binary, and `start.sh` (mac/linux only).
  - Zips it with `python3 -m zipfile -c` (`python` if `python3` is
    missing, as on Windows runners) into
    `<out-dir>/TPMessageKeyPress-<Win|Mac|Linux>.tpp`.
  - Validates the rendered entry.tp with
    `python3 -c 'import json,sys; json.load(open(sys.argv[1]))'`.
  - Uses `set -euo pipefail`.
- `package/start.sh`, POSIX sh:
  - `cd "$(dirname "$0")"`;
  - `chmod +x ./touchportal_messagekeypress 2>/dev/null || true`;
  - on Darwin, `xattr -d com.apple.quarantine ./touchportal_messagekeypress 2>/dev/null || true`;
  - `exec ./touchportal_messagekeypress`.

- [ ] **Step 1: Write the packaging script and template, then run it with a dummy binary**

Run:
```bash
printf 'x' > /tmp/claude-1000/-home-jallen-Personal/20c33940-f0ab-4c4c-951d-474d983388c2/scratchpad/fakebin
for p in win mac linux; do bash scripts/package.sh $p /tmp/claude-1000/-home-jallen-Personal/20c33940-f0ab-4c4c-951d-474d983388c2/scratchpad/fakebin /tmp/claude-1000/-home-jallen-Personal/20c33940-f0ab-4c4c-951d-474d983388c2/scratchpad/out; done
for f in /tmp/claude-1000/-home-jallen-Personal/20c33940-f0ab-4c4c-951d-474d983388c2/scratchpad/out/*.tpp; do python3 -m zipfile -l "$f"; done
```
Expected:
- Three `.tpp` files, each listing
  `TPMessageKeyPress/entry.tp`, `tp-message-keypress.png` and the
  binary (`touchportal_messagekeypress.exe` on Win).
- Mac and Linux also list `start.sh`.
- Extract the Win entry.tp: it parses, has `"version": 3000` and
  `"TPMessageKeypress_Version": "3.0.0"`, and its `plugin_start_cmd`
  matches v2.3.0's except for the exe name.

- [ ] **Step 2: Delete the Node and old-layout files and update `.gitignore`**

Run: `cargo test --lib`, then the Windows full build/test command.
Expected: both pass. Then run `git status`: no stray Node files remain.

- [ ] **Step 3: Commit**

`build: [TP-1] package per-platform .tpp from one template and drop the Node wrapper`

### Task 6: GitHub Actions

**Files:**
- Create: `.github/workflows/ci.yml`.

**Content (binding values):**
- `on`: `pull_request`; `push` to `branches: [main]` and `tags: ['v*']`.
- Top-level `permissions: contents: read`.
- **`test`** job (`ubuntu-22.04`):
  - `apt-get install -y libxkbcommon-dev libxkbcommon-x11-dev pkg-config`;
  - `dtolnay/rust-toolchain@stable` with clippy and rustfmt;
  - `Swatinem/rust-cache@v2`;
  - `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`
    and `cargo test`.
- **`build`** job, a matrix that `needs: test`:
  - `windows-latest`: target `x86_64-pc-windows-msvc`, platform `win`,
    binary `target/x86_64-pc-windows-msvc/release/touchportal_messagekeypress.exe`.
  - `macos-latest`: install both targets, build
    `aarch64-apple-darwin` and `x86_64-apple-darwin`, then
    `lipo -create -output target/universal/touchportal_messagekeypress <both>`.
    Platform `mac`.
  - `ubuntu-22.04`: install the xkbcommon packages, target
    `x86_64-unknown-linux-gnu`, platform `linux`.
  - Each runs `bash scripts/package.sh <platform> <binary> dist` and
    `actions/upload-artifact@v4` with `name: tpp-<platform>` and
    `path: dist/*.tpp`.
- **`release`** job: runs `if: startsWith(github.ref, 'refs/tags/v')`,
  `needs: build`, `ubuntu-latest`, with `permissions: contents: write`.
  1. Check the tag against the version:
     `test "${GITHUB_REF_NAME#v}" = "$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"`.
  2. `actions/download-artifact@v4` with `merge-multiple: true` into
     `dist`.
  3. `gh release create "$GITHUB_REF_NAME" dist/*.tpp --draft --title "$GITHUB_REF_NAME" --generate-notes`,
     with `GH_TOKEN: ${{ github.token }}` and
     `--repo "$GITHUB_REPOSITORY"`.
- No `pull_request_target` trigger, and no `${{ github.event.* }}`
  interpolated into `run:`.

- [ ] **Step 1: Write the workflow and lint it locally**

Run: `python3 -c "import yaml,sys; yaml.safe_load(open('.github/workflows/ci.yml'))" && echo ok`
Install with `pip install pyyaml` into the scratchpad venv if missing.
If `actionlint` is available, also run
`actionlint .github/workflows/ci.yml`.
Expected: `ok`, with no actionlint errors.

- [ ] **Step 2: Commit**

`ci: [TP-1] test, build Win/Mac/Linux .tpp and draft releases on tags`

The first real run happens when the branch is pushed. Pushing waits
for the user, at the finish step.

### Task 7: README and docs

**Files:**
- Modify: `README.md`.

- [ ] **Step 1: Update the README**

- Add a v3.0.0 changelog entry:
  - "Rewritten as a single Rust binary"
  - "macOS and Linux support"
  - "Much smaller download"
  - "No behaviour changes to typing or escapes"
- Install section: the three `.tpp` names and what each platform needs.
- A macOS section covering:
  - granting Touch Portal Accessibility (System Settings → Privacy &
    Security → Accessibility);
  - that the plugin is unsigned, with the `xattr -d com.apple.quarantine`
    fallback if macOS blocks it.
- A Linux section: X11 sessions only, and typing into native Wayland
  windows isn't supported.
- A "Building" section:
  - `cargo test`;
  - `cargo build --release`;
  - `bash scripts/package.sh <win|mac|linux> <binary> dist`;
  - Linux build deps `libxkbcommon-dev libxkbcommon-x11-dev`;
  - releases come from CI on `v*` tags as drafts.
- Remove every remaining mention of Node, npm, `pkg`,
  `MessageKeyPress.exe` and `base/`.
- Keep all existing usage, escape and troubleshooting content.

Run: `grep -nEi 'npm|node|pkg |MessageKeyPress\.exe|base/' README.md`
Expected: no hits, apart from deliberate historical changelog lines.

- [ ] **Step 2: Commit**

`docs(readme): [TP-1] document v3.0.0 Rust plugin, platforms and building`
