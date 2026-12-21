use enigo::{Direction, Enigo, Key, Keyboard};
use message_keypress::Mods;

/// Press Return with the given modifiers held. Held modifiers are always released, even when a
/// press or the Return click fails; the first error is returned.
#[allow(dead_code)]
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

fn main() {}
