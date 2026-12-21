use std::net::TcpStream;

use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use message_keypress::log::log;
use message_keypress::serve::serve;
use message_keypress::typer::{Keys, KeysFactory};
use message_keypress::Mods;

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

struct EnigoKeys(Enigo);

impl Keys for EnigoKeys {
    fn text(&mut self, s: &str) -> Result<(), String> {
        self.0.text(s).map_err(|e| e.to_string())
    }

    fn enter(&mut self, mods: Mods) -> Result<(), String> {
        press_enter(&mut self.0, mods).map_err(|e| e.to_string())
    }
}

struct EnigoFactory;

impl KeysFactory for EnigoFactory {
    type Keys = EnigoKeys;

    fn create(&mut self) -> Result<EnigoKeys, String> {
        Enigo::new(&Settings::default())
            .map(EnigoKeys)
            .map_err(|e| e.to_string())
    }
}

const TOUCH_PORTAL_ADDR: &str = "127.0.0.1:12136";

fn main() {
    let stream = match TcpStream::connect(TOUCH_PORTAL_ADDR) {
        Ok(s) => s,
        Err(e) => {
            log(
                "ERROR",
                &format!("could not connect to Touch Portal at {TOUCH_PORTAL_ADDR}: {e}"),
            );
            std::process::exit(1);
        }
    };
    std::process::exit(serve(stream, &mut EnigoFactory));
}
