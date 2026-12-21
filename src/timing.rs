//! Delay between typed pieces.

use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub enum Timing {
    Instant,
    Fixed(u64),
    Random { min: u64, max: u64 },
}

/// Delay to wait after typing a piece; `None` when typing instantly.
pub fn next_delay<R: rand::Rng>(timing: &Timing, rng: &mut R) -> Option<Duration> {
    match *timing {
        Timing::Instant => None,
        Timing::Fixed(ms) => Some(Duration::from_millis(ms)),
        Timing::Random { min, max } => Some(Duration::from_millis(rng.random_range(min..=max))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_delay_is_exact() {
        let mut rng = rand::rng();
        assert_eq!(
            next_delay(&Timing::Fixed(75), &mut rng),
            Some(Duration::from_millis(75))
        );
    }

    #[test]
    fn random_delay_stays_in_range() {
        let mut rng = rand::rng();
        let t = Timing::Random { min: 30, max: 150 };
        for _ in 0..1000 {
            let d = next_delay(&t, &mut rng).unwrap();
            assert!(
                d >= Duration::from_millis(30) && d <= Duration::from_millis(150),
                "{:?}",
                d
            );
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
}
