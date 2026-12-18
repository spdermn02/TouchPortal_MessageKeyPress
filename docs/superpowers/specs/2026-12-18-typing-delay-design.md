# Typing Delay & Stop — Design

## Intent
Several users have asked to control how fast the plugin types. Today the Rust binary
sends the whole string in one `enigo.key_sequence` call with no delay between keystrokes.
A randomized delay is offered as an extra option so typing reads as human rather than bot.

## Goals
- Fixed per-keystroke delay, user configurable.
- Random per-keystroke delay between a user-supplied min and max.
- Ability to stop typing mid-message.
- Existing `Type Keys from String` buttons keep working unchanged.

## Non-goals
- Context-aware "humanization" (longer pauses after punctuation, fake typos + backspace).
- Fixing the Mac build (still references the old Java jar) — separate work.
- Global/plugin-level default delay setting (per-action only for now).

## Approaches considered
- **A. One Rust process per message, timing via CLI flags** — *picked*. Simple; killing the
  child process gives Stop for free; spawn overhead is negligible.
- B. Long-running Rust daemon commanded over stdin — rejected: lifecycle/crash handling and a
  protocol for no user-visible benefit.
- C. Type from Node via a native addon (nut.js etc.) — rejected: native addons + `pkg` are
  painful; the project moved off the jar for similar reasons.

## Design

### Actions (entry.tp)
| Action | ID | Data fields |
|---|---|---|
| Type Keys from String | `message_keypress_type_message` (unchanged) | message |
| Type Message w/ Delay | `message_keypress_type_message_delay` | message, delay (ms) |
| Type Message w/ Random Delay | `message_keypress_type_message_random` | message, min (ms), max (ms) |
| Stop All Typing | `message_keypress_stop` | — |

Delay fields are `number` type, `allowDecimals: false`, min 0, max 5000 (also clamped in Node;
added after final review). Defaults: delay 50, min 30, max 150 *(Claude's call)*.

### Rust binary (`lib/RustKeyPress`)
- Upgrade `enigo` 0.0.14 → 0.6.x.
- Read the message from **stdin** (UTF-8, read to EOF) instead of argv — removes quoting
  issues and the ~4000 char limit.
- Flags: none → type whole string at once (current behaviour); `--delay <ms>` → fixed sleep
  after each char; `--min <ms> --max <ms>` → uniform random sleep in [min, max] per char.
- Iterate by Unicode scalar (`chars()`); type each with enigo's text API.
- If min > max, swap them *(Claude's call)*. Exit non-zero with a message on stderr for bad
  args.
- Random source: `rand` crate *(Claude's call)*.

### Node (`src/index.js`)
- Single FIFO queue; one typing job at a time *(Claude's call: today concurrent triggers
  spawn parallel processes that interleave keystrokes)*.
- Job = `{ message, args }`; spawn binary, write message to stdin, close stdin.
- `message_keypress_typing` state: `true` when a job starts, `false` only when the queue is
  empty after a job ends.
- Stop All Typing: clear the queue, kill the active child, set state `false`.
- Validate numbers in Node (non-negative ints, fall back to defaults if blank/NaN).
- Fix existing bug: `TPClient.logIt` / bare `logIt` mix — use the local `logIt`.

### Docs
- README: new actions, change log entry (v2.1.0), note the stdin change removes the length cap.
- Bump version in `package.json` and `entry.tp`.

## Left to the builder
- Exact enigo 0.6 API calls and per-platform quirks (Windows is the shipping target).
- How the binary is built/copied into `src/` (currently prebuilt and checked in).
- Whether to add simple Rust unit tests for arg parsing / delay calculation (recommended).
