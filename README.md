# TouchPortal Message Key Press Plugin

- [TouchPortal Message Key Press Plugin](#touchportal-message-key-press-plugin)
- [Description](#description)
- [Change Log](#change-log)
- [System Requirements](#system-requirements)
  - [Install](#install)
  - [macOS](#macos)
  - [Linux](#linux)
- [Actions](#actions)
- [Example](#example)
- [Building](#building)
- [Dependencies](#dependencies)
- [Versioning](#versioning)
- [Authors](#authors)
- [License](#license)
- [Bugs/Enhancements](#bugsenhancements)
- [Acknowledgements](#acknowledgements)

# Description
Touch Portal's default "Write Text" action uses copy/paste functionality.  This plugin adds the capability of actual keypresses of a set of text instead of the copy/paste method.  Should be able to support multi-lingual characters as long as they are part of the unicode set. 

# Change Log
```
v3.0.0 - Rewritten in Rust
    Updates:
      - Rewritten as a single Rust binary that talks to Touch Portal directly
      - macOS and Linux support (Linux is X11 sessions only)
      - Much smaller download
      - Escapes and delays are unchanged
      - Stop All Typing can now interrupt Type Keys from String (between chunks of 32 characters)
      - The characters U+E000-U+E007 in a message are now typed as text (2.3.0 pressed a modified Enter)
v2.3.0 - Modifier New Lines
    Updates:
      - `\s\n`, `\c\n` and `\a\n` press Shift+Enter, Ctrl+Enter and Alt+Enter (combine, e.g. `\c\s\n`)
      - Lets you add a line break in chat apps without sending the message
      - Type `\\s\n` for a literal `\s` followed by Enter
      - Changed: text that typed `\s`, `\c` or `\a` then Enter in 2.2.0 now presses the key combo
v2.2.0 - New Lines
    Updates:
      - `\n` in a message now presses Enter in all typing actions (type `\\n` for a literal `\n`)
      - Each new line is exactly one Enter press, including `\r\n` line endings from other plugins' values
      - Documented: some apps (e.g. Windows 11 Notepad) garble fast typing; use Type Message w/ Delay
v2.1.0 - Typing Delays and Stop
    Actions:
      - Type Message w/ Delay - type with a fixed delay (ms) between each character
      - Type Message w/ Random Delay - type with a random delay between a min and max (ms) per character
      - Stop All Typing - stop the current message and clear anything queued
    Updates:
      - Messages are now queued and typed one at a time instead of overlapping
      - Message text is sent to the binary via stdin, removing the old ~4000 character limit
      - Rust binary updated to enigo 0.6.1
      - Message text is no longer written to the plugin log
v2.0.0 - Update to use Rust Binary
    Updates: Instead of using a jar which required external Java, this uses a Rust binary to execute the typing which seems to work better
    States: message_keypress_typing - True or False - will tell when the plugin is typing or not.
v1.0.0 - Initial Release
    Actions:
      - Type Keys from String - type out a string like if it was typed on a keyboard
    States: None
    Events: None
```

# System Requirements

- Touch Portal
- Windows, macOS (Intel and Apple Silicon) or Linux (x86_64, X11)

## Install

Download the package for your platform from the [releases page](https://github.com/spdermn02/touchportal_messagekeypress/releases) and import it into Touch Portal's plug-ins:

| Platform | Package | Needs |
| --- | --- | --- |
| Windows | `TPMessageKeyPress-Win.tpp` | Nothing extra |
| macOS | `TPMessageKeyPress-Mac.tpp` | Accessibility permission for Touch Portal, see [macOS](#macos) |
| Linux | `TPMessageKeyPress-Linux.tpp` | An X11 session, see [Linux](#linux) |

## macOS

The build is universal (Intel and Apple Silicon) but unsigned.

- Touch Portal needs Accessibility permission for the keystrokes to land. Go to System Settings → Privacy & Security → Accessibility and enable Touch Portal. Without it, typing silently does nothing.
- The plugin's start script already strips the quarantine flag, but if macOS still blocks the binary, run this on it in the plugin folder:

```
xattr -d com.apple.quarantine touchportal_messagekeypress
```

## Linux

X11 sessions only. XWayland apps should work, but typing into native Wayland windows isn't supported.

The Linux build needs libxkbcommon and libxkbcommon-x11 at runtime (present on most desktop distros) and glibc 2.35 or newer (it is built on Ubuntu 22.04).

# Actions

![Action](resources/action-list.png)

- Type Keys from String
  - Desc: Takes in a string and types those characters like using a keyboard, as fast as possible. If an app drops or garbles letters, see [Missing or garbled characters](#missing-or-garbled-characters).
- Type Message w/ Delay
  - Desc: Types the string with a fixed delay between each character.
  - Delay (ms): milliseconds to wait between characters. Default `50`, max `5000`.
- Type Message w/ Random Delay
  - Desc: Types the string with a random delay between each character, so it looks more like a person typing.
  - Min Delay (ms) / Max Delay (ms): each gap is a random value between these. Defaults `30` / `150`, max `5000`. If min is bigger than max they are swapped.
- Stop All Typing
  - Desc: Stops the message currently being typed and clears any queued messages. A message from `Type Keys from String` is typed in chunks of up to 32 characters, and Stop cancels it between chunks.

If a typing action is triggered while another message is still typing, it waits its turn rather than typing over the top of it. The `message_keypress_typing` state stays `true` until the queue is empty.

## New lines

Touch Portal's text fields can't hold a real line break, so type `\n` where you want a new line. It works in all three typing actions. For example, `Line one\nLine two` types two lines.

Put `\s`, `\c` or `\a` right before `\n` to hold a modifier while pressing Enter:

| Type | Presses |
| --- | --- |
| `\n` | Enter |
| `\s\n` | Shift+Enter |
| `\c\n` | Ctrl+Enter |
| `\a\n` | Alt+Enter |
| `\c\s\n` | Ctrl+Shift+Enter (modifiers combine in any order) |

In chat apps (Discord, Slack, Teams) Enter sends the message and Shift+Enter starts a new line, so `line one\s\nline two\n` types two lines and sends them. Some apps use Ctrl+Enter for a new line instead, so use `\c\n` there.

- Modifiers only count directly before `\n`. Everywhere else the backslashes type as written, so `\\server\share`, `C:\scripts` and a lone `\a` are untouched.
- Type `\\n` to type a literal `\n`. Type `\\s\n` to type a literal `\s` followed by Enter.
- A path containing `\n`, like `C:\new`, will press Enter at that point. One with a single-letter `s`, `c` or `a` folder before it, like `C:\c\new`, presses that combo (Ctrl+Enter here). Write `C:\\c\new` to get the old result (`C:\c`, then Enter).
- There's no way to type a backslash immediately followed by Enter: `\\n` always types the literal `\n`.
- This also applies to Touch Portal values inserted into a message, so a value containing the text `\n` will press Enter.
- Characters U+E000–U+E007 (Private Use Area) are typed as ordinary text. In 2.3.0 they pressed a modified Enter.

## Missing or garbled characters

Type Keys from String sends the whole message as fast as the OS allows. Some apps can't keep up and drop letters or repeat the wrong one, e.g. `Taco Bell` comes out as `Taco llll`. Windows 11 Notepad does this, mostly right after a space or new line. If you see it, use **Type Message w/ Delay** with a delay of `20` ms or more (20 ms was reliable in Notepad; 5 ms was not).

# Example

To utilize the new `message_keypress_typing` state the "most efficient" way is something like the following button

The flow that is executed, types the message, and then calls another flow that does a wait, then repeat loop that checks the status of the `message_keypress_typing` state, when the state is true, it will sleep for 1 millisecond and loop again, else it just allows the loop to complete (near instantaneous) and then allows the rest of the flow execution afterwards to complete.  If you have questions about this, hit me up in the #message_keypress discord channel on the Touch Portal Official Discord.

![Example Button](resources/ExampleButton.png)


# Building

The plugin is one Rust binary (`touchportal_messagekeypress`) built from the root `Cargo.toml`. It talks to Touch Portal directly over its local socket, so there is no runtime or helper process to install.

```
cargo test
cargo build --release
bash scripts/package.sh <win|mac|linux> <binary> dist
```

`package.sh` wraps the binary from `target/release/` into `dist/TPMessageKeyPress-<Win|Mac|Linux>.tpp`, ready to import in Touch Portal.

The release job fails unless the tag (`vX.Y.Z`) equals the `Cargo.toml` version.

On Linux you need the build dependencies first:

```
sudo apt-get install libxkbcommon-dev libxkbcommon-x11-dev pkg-config
```

Releases are built by GitHub Actions (`.github/workflows/ci.yml`) when a `v*` tag is pushed. It builds all three packages and creates a draft release for you to review and publish.

# Dependencies
 - [enigo](https://crates.io/crates/enigo) 0.6.1 (Rust, keystroke simulation)
 - [rand](https://crates.io/crates/rand) 0.9 (Rust, random delays)
 - [serde_json](https://crates.io/crates/serde_json) (Rust, Touch Portal protocol messages)

# Versioning

We use [SemVer](http://semver.org/) for versioning. For the versions available, see the [tags on this repository](https://github.com/spdermn02/touchportal_messagekeypress/tags).

# Authors

- **Jameson Allen** - _Initial work_ - [Spdermn02](https://github.com/spdermn02)

# License

This project is licensed under the MIT license - see the [LICENSE](LICENSE) file for details

# Bugs/Enhancements
Use the Github Issues tab to report any bugs/enhancements for this plug-in. Or mention them in the Official Touch Portal discord channel #message-keypress

# Acknowledgements
1. Thank you to Reinier and Ty the Touch Portal Creators
2. Thank you to `Gitago` for testing initially
3. Thank you to `Magicker` for additional testing
4. Thank you to `Der Apfelmann, Baby` for additional testing of the Rust based version