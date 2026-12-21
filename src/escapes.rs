//! Message escapes: `\n` is Enter; `\s` `\c` `\a` before it add Shift/Ctrl/Alt to that Enter.
//! `\\` before such a run types a literal backslash instead; any other backslash is untouched.
//! Real `\r\n`, `\r` and `\n` characters each become one plain Enter.

use crate::chunk::Mods;

/// One unit of a parsed message: a character to type, or an Enter press.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Token {
    Char(char),
    Enter(Mods),
}

/// Modifier bit for an escape letter: `s` = Shift, `c` = Ctrl, `a` = Alt.
fn modifier_bit(c: char) -> Option<u32> {
    match c {
        's' => Some(1),
        'c' => Some(2),
        'a' => Some(4),
        _ => None,
    }
}

/// Reads `\<modifier>*\n` starting at `j`; returns the modifier mask and the index after it, or
/// `None` if it isn't one.
fn parse_run(s: &[char], mut j: usize) -> Option<(u32, usize)> {
    let mut mask = 0;
    while s.get(j) == Some(&'\\') {
        match s.get(j + 1).copied().and_then(modifier_bit) {
            Some(bit) => {
                mask |= bit;
                j += 2;
            }
            None => break,
        }
    }
    (s.get(j) == Some(&'\\') && s.get(j + 1) == Some(&'n')).then_some((mask, j + 2))
}

/// Tokenize a message. Real `\r\n`, `\r` and `\n` are one plain Enter each; a `\r` also absorbs a
/// directly following plain `\n` escape (v2.3.0 behaviour). Characters
/// in the Private Use Area are ordinary text.
pub fn parse(message: &str) -> Vec<Token> {
    let s: Vec<char> = message.chars().collect();
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            '\r' => {
                // v2.3.0 parity: a real CR merges with a following real LF or plain `\n` escape.
                let merge = match s.get(i + 1) {
                    Some('\n') => Some(i + 2),
                    Some('\\') => parse_run(&s, i + 1).filter(|r| r.0 == 0).map(|r| r.1),
                    _ => None,
                };
                out.push(Token::Enter(Mods::default()));
                i = merge.unwrap_or(i + 1);
            }
            '\n' => {
                out.push(Token::Enter(Mods::default()));
                i += 1;
            }
            '\\' if s.get(i + 1) == Some(&'\\') && parse_run(&s, i + 1).is_some() => {
                // `\\` before a run: a literal backslash, then the run's first letter as text.
                out.push(Token::Char('\\'));
                out.push(Token::Char(s[i + 2]));
                i += 3;
            }
            '\\' => match parse_run(&s, i) {
                Some((mask, end)) => {
                    out.push(Token::Enter(Mods::from_mask(mask)));
                    i = end;
                }
                None => {
                    out.push(Token::Char('\\'));
                    i += 1;
                }
            },
            c => {
                out.push(Token::Char(c));
                i += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enter(mask: u32) -> Token {
        Token::Enter(Mods::from_mask(mask))
    }

    /// Expected tokens for readable assertions: `'\n'` is a plain Enter, U+E001..=U+E007 is Enter
    /// with that modifier mask, everything else is a plain char.
    fn toks(s: &str) -> Vec<Token> {
        s.chars()
            .map(|c| match c {
                '\n' => enter(0),
                '\u{E001}'..='\u{E007}' => enter(c as u32 - 0xE000),
                _ => Token::Char(c),
            })
            .collect()
    }

    #[test]
    fn backslash_n_becomes_a_newline() {
        assert_eq!(parse("a\\nb"), toks("a\nb"));
    }

    #[test]
    fn double_backslash_n_is_literal_backslash_n() {
        assert_eq!(parse("a\\\\nb"), toks("a\\nb"));
    }

    #[test]
    fn backslash_run_before_n_resolves_leftmost_first() {
        assert_eq!(parse("a\\\\\\nb"), toks("a\\\\nb"));
    }

    #[test]
    fn leading_repeated_and_trailing_newlines() {
        assert_eq!(parse("\\n\\nhi\\n"), toks("\n\nhi\n"));
    }

    #[test]
    fn windows_path_only_n_is_an_escape() {
        assert_eq!(parse("C:\\new\\test"), toks("C:\new\\test"));
    }

    #[test]
    fn unc_paths_and_tab_are_left_alone() {
        assert_eq!(
            parse("\\\\server\\share\\tab"),
            toks("\\\\server\\share\\tab")
        );
    }

    #[test]
    fn text_without_escapes_is_unchanged() {
        assert_eq!(parse("no escapes"), toks("no escapes"));
    }

    #[test]
    fn modifier_escapes_emit_one_modified_enter() {
        assert_eq!(parse("a\\s\\nb"), toks("a\u{E001}b"));
        assert_eq!(parse("a\\c\\nb"), toks("a\u{E002}b"));
        assert_eq!(parse("a\\a\\nb"), toks("a\u{E004}b"));
    }

    #[test]
    fn stacked_modifiers_or_together() {
        assert_eq!(parse("\\a\\c\\s\\s\\n"), vec![enter(7)]);
    }

    #[test]
    fn modified_and_plain_newlines_mix() {
        assert_eq!(parse("hi\\s\\nthere\\n"), toks("hi\u{E001}there\n"));
    }

    #[test]
    fn escaped_backslash_then_modifier_is_literal_then_newline() {
        assert_eq!(parse("\\\\s\\n"), toks("\\s\n"));
    }

    #[test]
    fn modifier_letters_without_a_following_n_are_left_alone() {
        assert_eq!(parse("\\\\server\\share"), toks("\\\\server\\share"));
        assert_eq!(parse("C:\\scripts"), toks("C:\\scripts"));
        assert_eq!(parse("\\a"), toks("\\a"));
        assert_eq!(parse("\\s\\x"), toks("\\s\\x"));
    }

    #[test]
    fn scripts_new_only_trailing_n_is_an_escape() {
        assert_eq!(parse("C:\\scripts\\new"), toks("C:\\scripts\new"));
    }

    #[test]
    fn message_that_is_only_backslash_n_is_one_enter() {
        assert_eq!(parse("\\n"), vec![enter(0)]);
    }

    #[test]
    fn pua_chars_in_input_are_text() {
        assert_eq!(
            parse("a\u{E001}b"),
            vec![Token::Char('a'), Token::Char('\u{E001}'), Token::Char('b')]
        );
    }

    #[test]
    fn real_crlf_cr_lf_are_one_enter_each() {
        let e = Token::Enter(Mods::default());
        assert_eq!(
            parse("a\r\nb\rc\nd"),
            vec![
                Token::Char('a'),
                e,
                Token::Char('b'),
                e,
                Token::Char('c'),
                e,
                Token::Char('d')
            ]
        );
    }

    #[test]
    fn literal_backslash_before_modifier_run() {
        // `\\c\n` types `\c` then a plain Enter
        assert_eq!(
            parse("\\\\c\\n"),
            vec![
                Token::Char('\\'),
                Token::Char('c'),
                Token::Enter(Mods::default())
            ]
        );
    }

    #[test]
    fn real_cr_then_newline_escape_merges_into_one_enter() {
        assert_eq!(parse("a\r\\nb"), toks("a\nb"));
    }

    #[test]
    fn real_cr_then_modified_run_does_not_merge() {
        assert_eq!(
            parse("a\r\\s\\nb"),
            vec![Token::Char('a'), enter(0), enter(1), Token::Char('b')]
        );
    }

    #[test]
    fn real_cr_then_literal_backslash_n_does_not_merge() {
        assert_eq!(
            parse("a\r\\\\nb"),
            vec![
                Token::Char('a'),
                enter(0),
                Token::Char('\\'),
                Token::Char('n'),
                Token::Char('b')
            ]
        );
    }

    #[test]
    fn lone_cr_lf_and_crlf_are_one_enter_each() {
        assert_eq!(parse("\r"), vec![enter(0)]);
        assert_eq!(parse("\n"), vec![enter(0)]);
        assert_eq!(parse("\r\n"), vec![enter(0)]);
        assert_eq!(parse("\r\r\\n"), vec![enter(0), enter(0)]);
    }

    #[test]
    fn trailing_backslash_is_literal() {
        assert_eq!(parse("a\\"), vec![Token::Char('a'), Token::Char('\\')]);
    }
}
