//! Timing and argument parsing for the MessageKeyPress binary.

use std::time::Duration;

#[derive(Debug, PartialEq)]
pub enum Timing {
    Instant,
    Fixed(u64),
    Random { min: u64, max: u64 },
}

/// Parse CLI flags (program name excluded): none, `--delay <ms>`, or `--min <ms> --max <ms>`.
pub fn parse_args(args: &[String]) -> Result<Timing, String> {
    let mut delay = None;
    let mut min = None;
    let mut max = None;
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let slot = match flag.as_str() {
            "--delay" => &mut delay,
            "--min" => &mut min,
            "--max" => &mut max,
            other => return Err(format!("unknown argument: {}", other)),
        };
        let value = it.next().ok_or_else(|| format!("{} requires a value", flag))?;
        let ms = value
            .parse::<u64>()
            .map_err(|_| format!("{} must be a non-negative integer, got {:?}", flag, value))?;
        *slot = Some(ms);
    }
    match (delay, min, max) {
        (None, None, None) => Ok(Timing::Instant),
        (Some(d), None, None) => Ok(Timing::Fixed(d)),
        (None, Some(a), Some(b)) => Ok(Timing::Random { min: a.min(b), max: a.max(b) }),
        (Some(_), _, _) => Err("--delay cannot be combined with --min/--max".to_string()),
        _ => Err("--min and --max must be given together".to_string()),
    }
}

/// Delay to wait after typing a chunk; `None` when typing instantly.
pub fn next_delay<R: rand::Rng>(timing: &Timing, rng: &mut R) -> Option<Duration> {
    match *timing {
        Timing::Instant => None,
        Timing::Fixed(ms) => Some(Duration::from_millis(ms)),
        Timing::Random { min, max } => Some(Duration::from_millis(rng.random_range(min..=max))),
    }
}

/// Split the message into the pieces typed between delays.
pub fn chunks(message: &str, timing: &Timing) -> Vec<String> {
    match timing {
        Timing::Instant => vec![message.to_string()],
        _ => message.chars().map(String::from).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn no_args_is_instant() {
        assert_eq!(parse_args(&[]), Ok(Timing::Instant));
    }

    #[test]
    fn delay_flag_is_fixed() {
        assert_eq!(parse_args(&args(&["--delay", "75"])), Ok(Timing::Fixed(75)));
    }

    #[test]
    fn min_max_is_random() {
        assert_eq!(
            parse_args(&args(&["--min", "30", "--max", "150"])),
            Ok(Timing::Random { min: 30, max: 150 })
        );
    }

    #[test]
    fn min_greater_than_max_is_swapped() {
        assert_eq!(
            parse_args(&args(&["--min", "200", "--max", "50"])),
            Ok(Timing::Random { min: 50, max: 200 })
        );
    }

    #[test]
    fn bad_args_are_errors() {
        for bad in [
            vec!["--delay", "-5"],
            vec!["--delay", "abc"],
            vec!["--delay"],
            vec!["--min", "10"],
            vec!["--max", "10"],
            vec!["--bogus"],
            vec!["--delay", "5", "--min", "1", "--max", "2"],
        ] {
            assert!(parse_args(&args(&bad)).is_err(), "expected error for {:?}", bad);
        }
    }

    #[test]
    fn fixed_delay_is_exact() {
        let mut rng = rand::rng();
        assert_eq!(next_delay(&Timing::Fixed(75), &mut rng), Some(Duration::from_millis(75)));
    }

    #[test]
    fn random_delay_stays_in_range() {
        let mut rng = rand::rng();
        let t = Timing::Random { min: 30, max: 150 };
        for _ in 0..1000 {
            let d = next_delay(&t, &mut rng).unwrap();
            assert!(d >= Duration::from_millis(30) && d <= Duration::from_millis(150), "{:?}", d);
        }
    }

    #[test]
    fn random_delay_with_equal_bounds() {
        let mut rng = rand::rng();
        assert_eq!(
            next_delay(&Timing::Random { min: 40, max: 40 }, &mut rng),
            Some(Duration::from_millis(40))
        );
    }

    #[test]
    fn instant_has_no_delay() {
        let mut rng = rand::rng();
        assert_eq!(next_delay(&Timing::Instant, &mut rng), None);
    }

    #[test]
    fn delayed_chunks_split_by_unicode_scalar() {
        assert_eq!(
            chunks("héllo 👋", &Timing::Fixed(1)),
            vec!["h", "é", "l", "l", "o", " ", "👋"]
        );
    }

    #[test]
    fn instant_is_one_chunk() {
        assert_eq!(chunks("abc", &Timing::Instant), vec!["abc"]);
    }
}
