use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use message_keypress::{chunks, next_delay, parse_args, Mods, Piece};
use std::io::Read;
use std::process::exit;
use std::thread::sleep;

/// Press Return with the given modifiers held. Held modifiers are always released, even when a
/// press or the Return click fails; the first error is returned.
fn press_enter(enigo: &mut Enigo, mods: Mods) -> enigo::InputResult<()> {
    let held: Vec<Key> = [
        (mods.shift, Key::Shift),
        (mods.ctrl, Key::Control),
        (mods.alt, Key::Alt),
    ]
    .into_iter()
    .filter_map(|(on, key)| on.then_some(key))
    .collect();

    let mut first_err = None;
    for key in &held {
        if let Err(e) = enigo.key(*key, Direction::Press) {
            first_err = Some(e);
            break;
        }
    }
    if first_err.is_none() {
        if let Err(e) = enigo.key(Key::Return, Direction::Click) {
            first_err = Some(e);
        }
    }
    for key in held.iter().rev() {
        if let Err(e) = enigo.key(*key, Direction::Release) {
            first_err.get_or_insert(e);
        }
    }
    first_err.map_or(Ok(()), Err)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let timing = match parse_args(&args) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("MessageKeyPress: {}", e);
            exit(2);
        }
    };

    let mut message = String::new();
    if let Err(e) = std::io::stdin().read_to_string(&mut message) {
        eprintln!("MessageKeyPress: failed to read message from stdin: {}", e);
        exit(1);
    }

    let mut enigo = match Enigo::new(&Settings::default()) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("MessageKeyPress: failed to initialise keyboard: {}", e);
            exit(1);
        }
    };

    let mut rng = rand::rng();
    let pieces = chunks(&message, &timing);
    let last = pieces.len().saturating_sub(1);
    for (i, piece) in pieces.iter().enumerate() {
        let result = match piece {
            Piece::Text(text) => enigo.text(text),
            Piece::Enter(mods) => press_enter(&mut enigo, *mods),
        };
        if let Err(e) = result {
            eprintln!("MessageKeyPress: failed to type: {}", e);
            exit(1);
        }
        if i < last {
            if let Some(d) = next_delay(&timing, &mut rng) {
                sleep(d);
            }
        }
    }
}
