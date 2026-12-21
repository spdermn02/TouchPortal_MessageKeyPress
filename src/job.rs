//! Maps Touch Portal action payloads to typing jobs.

use crate::chunk::{chunks, Piece};
use crate::escapes::parse;
use crate::timing::Timing;

pub const DEFAULT_DELAY: u64 = 50;
pub const DEFAULT_MIN: u64 = 30;
pub const DEFAULT_MAX: u64 = 150;
pub const MAX_DELAY: u64 = 5000;

/// One `{id, value}` entry of an action's data array.
#[derive(Debug, Clone, PartialEq)]
pub struct DataItem {
    pub id: String,
    pub value: Option<String>,
}

/// What to type and how fast.
#[derive(Debug, PartialEq)]
pub struct Job {
    pub pieces: Vec<Piece>,
    pub timing: Timing,
}

/// Parse a number the way JS `parseInt(value, 10)` does: skip leading whitespace, take an optional
/// sign and the leading ASCII digits, ignore the rest. Anything blank, non-numeric or negative
/// falls back to `fallback`; anything above `MAX_DELAY` is clamped so a typo can't make the
/// plugin look hung.
pub fn to_ms(value: Option<&str>, fallback: u64) -> u64 {
    let s = value
        .unwrap_or("")
        .trim_start_matches(|c: char| c.is_whitespace() || c == '\u{FEFF}');
    let (negative, rest) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit);
    let mut n: u128 = 0;
    let mut any = false;
    for d in digits {
        any = true;
        n = n.saturating_mul(10).saturating_add(u128::from(d - b'0'));
    }
    if !any || (negative && n != 0) {
        return fallback;
    }
    n.min(u128::from(MAX_DELAY)) as u64
}

fn get_value<'a>(data: &'a [DataItem], id: &str) -> Option<&'a str> {
    data.iter()
        .find(|d| d.id == id)
        .and_then(|d| d.value.as_deref())
}

/// Build the typing job for a Touch Portal action. `None` for an unknown action (including
/// `message_keypress_stop`) or a message with nothing to type.
pub fn build_job(action_id: &str, data: &[DataItem]) -> Option<Job> {
    let (message_id, timing) = match action_id {
        "message_keypress_type_message" => ("message_keypress_data", Timing::Instant),
        "message_keypress_type_message_delay" => (
            "message_keypress_delay_message",
            Timing::Fixed(to_ms(
                get_value(data, "message_keypress_delay"),
                DEFAULT_DELAY,
            )),
        ),
        "message_keypress_type_message_random" => {
            let a = to_ms(get_value(data, "message_keypress_min"), DEFAULT_MIN);
            let b = to_ms(get_value(data, "message_keypress_max"), DEFAULT_MAX);
            (
                "message_keypress_random_message",
                Timing::Random {
                    min: a.min(b),
                    max: a.max(b),
                },
            )
        }
        _ => return None,
    };
    let tokens = parse(get_value(data, message_id).unwrap_or(""));
    if tokens.is_empty() {
        return None;
    }
    Some(Job {
        pieces: chunks(&tokens, &timing),
        timing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, v: &str) -> DataItem {
        DataItem {
            id: id.to_string(),
            value: Some(v.to_string()),
        }
    }

    fn msg_id(action_id: &str) -> &'static str {
        match action_id {
            "message_keypress_type_message" => "message_keypress_data",
            "message_keypress_type_message_delay" => "message_keypress_delay_message",
            _ => "message_keypress_random_message",
        }
    }

    const ACTIONS: [&str; 3] = [
        "message_keypress_type_message",
        "message_keypress_type_message_delay",
        "message_keypress_type_message_random",
    ];

    fn delay_job(delay: Option<&str>) -> Job {
        let mut data = vec![item("message_keypress_delay_message", "hi")];
        if let Some(d) = delay {
            data.push(item("message_keypress_delay", d));
        }
        build_job("message_keypress_type_message_delay", &data).unwrap()
    }

    #[test]
    fn defaults_match_the_spec() {
        assert_eq!((DEFAULT_DELAY, DEFAULT_MIN, DEFAULT_MAX), (50, 30, 150));
    }

    #[test]
    fn max_delay_is_5000_ms() {
        assert_eq!(MAX_DELAY, 5000);
    }

    #[test]
    fn plain_type_action_is_instant() {
        let job = build_job(
            "message_keypress_type_message",
            &[item("message_keypress_data", "hi")],
        )
        .unwrap();
        assert_eq!(job.timing, Timing::Instant);
        assert_eq!(job.pieces, chunks(&parse("hi"), &Timing::Instant));
    }

    #[test]
    fn delay_action_is_fixed() {
        let job = delay_job(Some("75"));
        assert_eq!(job.timing, Timing::Fixed(75));
        assert_eq!(job.pieces, chunks(&parse("hi"), &Timing::Fixed(75)));
    }

    #[test]
    fn delay_action_falls_back_to_default_for_bad_values() {
        for bad in ["", "abc", "-10"] {
            assert_eq!(delay_job(Some(bad)).timing, Timing::Fixed(50), "{:?}", bad);
        }
    }

    #[test]
    fn delay_action_truncates_decimals() {
        assert_eq!(delay_job(Some("12.7")).timing, Timing::Fixed(12));
    }

    #[test]
    fn delay_action_with_missing_delay_uses_default() {
        assert_eq!(delay_job(None).timing, Timing::Fixed(50));
    }

    #[test]
    fn random_action_is_random() {
        let job = build_job(
            "message_keypress_type_message_random",
            &[
                item("message_keypress_random_message", "hi"),
                item("message_keypress_min", "20"),
                item("message_keypress_max", "90"),
            ],
        )
        .unwrap();
        assert_eq!(job.timing, Timing::Random { min: 20, max: 90 });
        assert_eq!(job.pieces, chunks(&parse("hi"), &job.timing));
    }

    #[test]
    fn random_action_with_blanks_uses_defaults() {
        let job = build_job(
            "message_keypress_type_message_random",
            &[
                item("message_keypress_random_message", "hi"),
                item("message_keypress_min", ""),
                item("message_keypress_max", ""),
            ],
        )
        .unwrap();
        assert_eq!(job.timing, Timing::Random { min: 30, max: 150 });
    }

    #[test]
    fn huge_delay_values_are_clamped_to_the_max() {
        assert_eq!(
            delay_job(Some("99999999999999999999")).timing,
            Timing::Fixed(5000)
        );
    }

    #[test]
    fn huge_random_bounds_are_clamped_to_the_max() {
        let job = build_job(
            "message_keypress_type_message_random",
            &[
                item("message_keypress_random_message", "hi"),
                item("message_keypress_min", "6000"),
                item("message_keypress_max", "99999999"),
            ],
        )
        .unwrap();
        assert_eq!(
            job.timing,
            Timing::Random {
                min: 5000,
                max: 5000
            }
        );
    }

    #[test]
    fn every_action_applies_modifier_escapes() {
        for action in ACTIONS {
            let job = build_job(action, &[item(msg_id(action), "a\\c\\nb")]).unwrap();
            assert_eq!(
                job.pieces,
                chunks(&parse("a\\c\\nb"), &job.timing),
                "{}",
                action
            );
            assert!(
                job.pieces
                    .contains(&Piece::Enter(crate::chunk::Mods::from_mask(2))),
                "{}",
                action
            );
        }
    }

    #[test]
    fn every_action_unescapes_backslash_n() {
        for action in ACTIONS {
            let job = build_job(action, &[item(msg_id(action), "one\\ntwo")]).unwrap();
            assert_eq!(
                job.pieces,
                chunks(&parse("one\ntwo"), &job.timing),
                "{}",
                action
            );
            assert!(
                job.pieces.contains(&Piece::Enter(Default::default())),
                "{}",
                action
            );
        }
    }

    #[test]
    fn message_that_is_only_backslash_n_is_a_single_enter() {
        let job = build_job(
            "message_keypress_type_message",
            &[item("message_keypress_data", "\\n")],
        )
        .unwrap();
        assert_eq!(job.pieces, vec![Piece::Enter(Default::default())]);
    }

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
    fn to_ms_negative_zero_is_zero_like_js() {
        assert_eq!(to_ms(Some("-0"), 50), 0);
        assert_eq!(to_ms(Some("-"), 50), 50);
    }

    #[test]
    fn min_greater_than_max_is_swapped() {
        let j = build_job(
            "message_keypress_type_message_random",
            &[
                item("message_keypress_random_message", "hi"),
                item("message_keypress_min", "200"),
                item("message_keypress_max", "50"),
            ],
        )
        .unwrap();
        assert_eq!(j.timing, Timing::Random { min: 50, max: 200 });
    }

    #[test]
    fn empty_or_missing_message_is_none() {
        assert!(build_job(
            "message_keypress_type_message",
            &[item("message_keypress_data", "")]
        )
        .is_none());
        assert!(build_job("message_keypress_type_message", &[]).is_none());
        assert!(build_job(
            "message_keypress_type_message",
            &[DataItem {
                id: "message_keypress_data".into(),
                value: None
            }]
        )
        .is_none());
    }

    #[test]
    fn stop_and_unknown_actions_are_none() {
        assert!(build_job("message_keypress_stop", &[]).is_none());
        assert!(build_job("nope", &[item("message_keypress_data", "hi")]).is_none());
    }
}
