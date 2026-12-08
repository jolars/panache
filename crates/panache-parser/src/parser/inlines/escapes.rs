use super::sink::InlineSink;
use crate::Dialect;
/// Parsing for backslash escape sequences
///
/// Per Pandoc spec (all_symbols_escapable extension):
/// - Any punctuation or space preceded by backslash is treated literally
/// - Backslash-escaped space = nonbreaking space
/// - Backslash-escaped newline = hard line break
/// - Does NOT work in verbatim contexts (code blocks, code spans)
use crate::syntax::SyntaxKind;

/// Check if a character can be escaped according to Pandoc's all_symbols_escapable
fn is_escapable(ch: char) -> bool {
    ch.is_ascii_punctuation() || ch.is_whitespace()
}

/// Try to parse a backslash escape sequence starting at the current position.
/// Returns (total_len, escaped_char, escape_type) or None if not an escape.
pub fn try_parse_escape(text: &str) -> Option<(usize, char, EscapeType)> {
    if !text.starts_with('\\') {
        return None;
    }

    if text.len() < 2 {
        return None;
    }

    // A CRLF line ending is one newline: `\` + CRLF is a hard line break.
    if text[1..].starts_with("\r\n") {
        return Some((3, '\r', EscapeType::HardLineBreak));
    }

    let next_char = text[1..].chars().next()?;

    if !is_escapable(next_char) {
        return None;
    }

    let escape_type = match next_char {
        ' ' => EscapeType::NonbreakingSpace,
        '\n' => EscapeType::HardLineBreak,
        _ => EscapeType::Literal,
    };

    let total_len = 1 + next_char.len_utf8(); // backslash + character
    Some((total_len, next_char, escape_type))
}

pub(super) fn try_parse_escape_in_dialect(
    text: &str,
    dialect: Dialect,
) -> Option<(usize, char, EscapeType)> {
    let (len, ch, kind) = try_parse_escape(text)?;
    let kind = if dialect == Dialect::CommonMark && ch == '\r' {
        EscapeType::HardLineBreak
    } else {
        kind
    };
    Some((len, ch, kind))
}

#[derive(Debug, PartialEq, Eq)]
pub enum EscapeType {
    Literal,          // Regular escaped character like \*
    NonbreakingSpace, // \<space>
    HardLineBreak,    // \<newline> (escaped char `\n`, or `\r` for a CRLF ending)
}

/// Emit an escape sequence to the builder.
///
/// `leading_ws` is the whitespace run the caller peeled off the text before the
/// escape. It is only ever non-empty for a hard line break, which swallows it:
/// pandoc reads `foo \` + newline as `[Str "foo", LineBreak]`, with no `Space`
/// in between, so those bytes belong to the break token.
pub fn emit_escape(
    builder: &mut impl InlineSink,
    leading_ws: &str,
    ch: char,
    escape_type: EscapeType,
) {
    match escape_type {
        EscapeType::NonbreakingSpace => {
            builder.token(SyntaxKind::NONBREAKING_SPACE.into(), "\\ ");
        }
        EscapeType::HardLineBreak => {
            let newline = if ch == '\r' { "\r\n" } else { "\n" };
            builder.token(
                SyntaxKind::HARD_LINE_BREAK.into(),
                &format!("{leading_ws}\\{newline}"),
            );
        }
        EscapeType::Literal => {
            let mut s = String::new();
            s.push('\\');
            s.push(ch);
            builder.token(SyntaxKind::ESCAPED_CHAR.into(), &s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_asterisk() {
        let result = try_parse_escape(r"\*");
        assert_eq!(result, Some((2, '*', EscapeType::Literal)));
    }

    #[test]
    fn test_escape_backtick() {
        let result = try_parse_escape(r"\`");
        assert_eq!(result, Some((2, '`', EscapeType::Literal)));
    }

    #[test]
    fn test_escape_space() {
        let result = try_parse_escape(r"\ ");
        assert_eq!(result, Some((2, ' ', EscapeType::NonbreakingSpace)));
    }

    #[test]
    fn test_escape_newline() {
        let result = try_parse_escape("\\\n");
        assert_eq!(result, Some((2, '\n', EscapeType::HardLineBreak)));
    }

    #[test]
    fn test_escape_crlf() {
        let result = try_parse_escape("\\\r\nnext");
        assert_eq!(result, Some((3, '\r', EscapeType::HardLineBreak)));
    }

    #[test]
    fn test_escape_bracket() {
        let result = try_parse_escape(r"\[");
        assert_eq!(result, Some((2, '[', EscapeType::Literal)));
    }

    #[test]
    fn test_escape_dollar() {
        let result = try_parse_escape(r"\$");
        assert_eq!(result, Some((2, '$', EscapeType::Literal)));
    }

    #[test]
    fn test_not_escape_letter() {
        let result = try_parse_escape(r"\a");
        assert_eq!(result, None);
    }

    #[test]
    fn test_not_escape_at_end() {
        let result = try_parse_escape(r"\");
        assert_eq!(result, None);
    }

    #[test]
    fn test_escape_all_punctuation() {
        for ch in r#"`*_{}[]()>#+-.!"#.chars() {
            let input = format!(r"\{}", ch);
            let result = try_parse_escape(&input);
            assert!(result.is_some(), "Should escape '{}'", ch);
            assert_eq!(result.unwrap().1, ch);
        }
    }

    #[test]
    fn test_is_escapable() {
        assert!(is_escapable('*'));
        assert!(is_escapable('`'));
        assert!(is_escapable('['));
        assert!(is_escapable('!'));

        assert!(is_escapable(' '));
        assert!(is_escapable('\n'));
        assert!(is_escapable('\t'));

        assert!(!is_escapable('a'));
        assert!(!is_escapable('Z'));
        assert!(!is_escapable('5'));
    }
}
