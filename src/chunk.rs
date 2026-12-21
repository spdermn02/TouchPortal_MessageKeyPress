//! Splits parsed tokens into the pieces typed between delays.

use crate::escapes::Token;
use crate::timing::Timing;

/// Longest run of text typed in one instant piece, in Unicode scalars.
pub const INSTANT_RUN_MAX: usize = 32;

/// Modifier keys held while pressing Return.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

impl Mods {
    /// Bit mask: Shift = 1, Ctrl = 2, Alt = 4.
    pub fn from_mask(mask: u32) -> Mods {
        Mods {
            shift: mask & 1 != 0,
            ctrl: mask & 2 != 0,
            alt: mask & 4 != 0,
        }
    }
}

/// One thing to type: a run of text, or a single Return key press (with modifiers held).
#[derive(Debug, PartialEq)]
pub enum Piece {
    Text(String),
    Enter(Mods),
}

/// Split tokens into the pieces typed between delays. Every Enter is one `Piece::Enter`. With
/// instant timing, text is grouped into runs of at most `INSTANT_RUN_MAX` Unicode scalars; with a
/// delay, every char is its own piece.
pub fn chunks(tokens: &[Token], timing: &Timing) -> Vec<Piece> {
    let mut pieces = Vec::new();
    if *timing != Timing::Instant {
        for token in tokens {
            pieces.push(match token {
                Token::Char(c) => Piece::Text(c.to_string()),
                Token::Enter(mods) => Piece::Enter(*mods),
            });
        }
        return pieces;
    }
    let mut run = String::new();
    let mut run_len = 0;
    for token in tokens {
        match token {
            Token::Char(c) => {
                run.push(*c);
                run_len += 1;
                if run_len == INSTANT_RUN_MAX {
                    pieces.push(Piece::Text(std::mem::take(&mut run)));
                    run_len = 0;
                }
            }
            Token::Enter(mods) => {
                if !run.is_empty() {
                    pieces.push(Piece::Text(std::mem::take(&mut run)));
                    run_len = 0;
                }
                pieces.push(Piece::Enter(*mods));
            }
        }
    }
    if !run.is_empty() {
        pieces.push(Piece::Text(run));
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::escapes::parse;

    fn text(s: &str) -> Piece {
        Piece::Text(s.to_string())
    }

    fn enter() -> Piece {
        Piece::Enter(Mods::default())
    }

    fn mods(shift: bool, ctrl: bool, alt: bool) -> Mods {
        Mods { shift, ctrl, alt }
    }

    #[test]
    fn from_mask_maps_bits() {
        assert_eq!(Mods::from_mask(5), mods(true, false, true));
        assert_eq!(Mods::from_mask(0), Mods::default());
    }

    #[test]
    fn instant_shift_enter() {
        assert_eq!(
            chunks(&parse("a\\s\\nb"), &Timing::Instant),
            vec![text("a"), Piece::Enter(mods(true, false, false)), text("b")]
        );
    }

    #[test]
    fn delayed_ctrl_enter() {
        assert_eq!(
            chunks(&parse("a\\c\\nb"), &Timing::Fixed(1)),
            vec![text("a"), Piece::Enter(mods(false, true, false)), text("b")]
        );
    }

    #[test]
    fn all_modifiers_enter() {
        assert_eq!(
            chunks(&parse("\\s\\c\\a\\n"), &Timing::Instant),
            vec![Piece::Enter(mods(true, true, true))]
        );
    }

    #[test]
    fn modified_and_plain_enter_mix() {
        assert_eq!(
            chunks(&parse("a\\s\\n\\nb"), &Timing::Instant),
            vec![
                text("a"),
                Piece::Enter(mods(true, false, false)),
                enter(),
                text("b")
            ]
        );
    }

    #[test]
    fn delayed_chunks_split_by_unicode_scalar() {
        assert_eq!(
            chunks(&parse("héllo 👋"), &Timing::Fixed(1)),
            vec![
                text("h"),
                text("é"),
                text("l"),
                text("l"),
                text("o"),
                text(" "),
                text("👋")
            ]
        );
    }

    #[test]
    fn instant_short_text_is_one_chunk() {
        assert_eq!(chunks(&parse("abc"), &Timing::Instant), vec![text("abc")]);
    }

    #[test]
    fn instant_newline_is_enter_between_text() {
        assert_eq!(
            chunks(&parse("a\nb"), &Timing::Instant),
            vec![text("a"), enter(), text("b")]
        );
    }

    #[test]
    fn instant_keeps_blank_lines_without_empty_text() {
        assert_eq!(
            chunks(&parse("\n\nhi\n"), &Timing::Instant),
            vec![enter(), enter(), text("hi"), enter()]
        );
    }

    #[test]
    fn crlf_and_cr_become_one_enter() {
        assert_eq!(
            chunks(&parse("a\r\nb\rc"), &Timing::Instant),
            vec![text("a"), enter(), text("b"), enter(), text("c")]
        );
    }

    #[test]
    fn delayed_newline_is_enter() {
        assert_eq!(
            chunks(&parse("a\nb"), &Timing::Fixed(1)),
            vec![text("a"), enter(), text("b")]
        );
    }

    #[test]
    fn delayed_crlf_is_one_enter() {
        assert_eq!(
            chunks(&parse("a\r\n"), &Timing::Fixed(1)),
            vec![text("a"), enter()]
        );
    }

    #[test]
    fn instant_text_runs_cap_at_32_chars() {
        let s = "x".repeat(70);
        let p = chunks(&parse(&s), &Timing::Instant);
        assert_eq!(
            p,
            vec![
                Piece::Text("x".repeat(32)),
                Piece::Text("x".repeat(32)),
                Piece::Text("x".repeat(6))
            ]
        );
    }

    #[test]
    fn instant_cap_counts_unicode_scalars() {
        let s = "é".repeat(33);
        let p = chunks(&parse(&s), &Timing::Instant);
        assert_eq!(
            p,
            vec![Piece::Text("é".repeat(32)), Piece::Text("é".to_string())]
        );
    }

    #[test]
    fn instant_run_is_flushed_by_enter_before_cap() {
        let s = format!("{}\\n{}", "x".repeat(32), "y".repeat(3));
        assert_eq!(
            chunks(&parse(&s), &Timing::Instant),
            vec![Piece::Text("x".repeat(32)), enter(), text("yyy")]
        );
    }
}
