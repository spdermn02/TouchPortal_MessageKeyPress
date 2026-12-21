use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use message_keypress::{chunks, next_delay, parse_args, Piece};
use std::io::Read;
use std::process::exit;
use std::thread::sleep;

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
            Piece::Enter => enigo.key(Key::Return, Direction::Click),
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
