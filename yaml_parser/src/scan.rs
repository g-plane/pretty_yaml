//! Scanning text for the first of a few ASCII bytes. It looks at sixteen bytes at a time, which
//! the compiler turns into SIMD instructions (SSE2 on x86-64, and simd128 in Wasm when it's
//! enabled), since most of the parser's time on long text is spent finding where it ends.

use crate::{
    Input,
    error::{PResult, ParseErr},
};
use winnow::{
    error::{ErrMode, ParserError},
    stream::Stream,
};

/// Takes the text up to the first byte that `is_stop` matches, or to the end, failing when it's
/// shorter than `min` bytes. `is_stop` must only match ASCII bytes, so the text ends on a
/// character boundary.
#[inline(always)]
pub(crate) fn take_till_byte<'s>(
    input: &mut Input<'s>,
    min: usize,
    is_stop: impl Fn(u8) -> bool,
) -> PResult<&'s str> {
    let len = find_byte(input.input.as_bytes(), is_stop);
    if len < min {
        return Err(ErrMode::Backtrack(ParseErr::from_input(input)));
    }
    Ok(input.next_slice(len))
}

/// Like winnow's `multispace1`: one or more spaces, tabs, line feeds and carriage returns.
pub(crate) fn multispace1<'s>(input: &mut Input<'s>) -> PResult<&'s str> {
    take_till_byte(input, 1, |byte| {
        !((byte == b' ') | (byte == b'\t') | (byte == b'\n') | (byte == b'\r'))
    })
}

/// Like winnow's `space1`: one or more spaces and tabs.
pub(crate) fn space1<'s>(input: &mut Input<'s>) -> PResult<&'s str> {
    take_till_byte(input, 1, |byte| !((byte == b' ') | (byte == b'\t')))
}

/// One or more spaces, line feeds and carriage returns, without tabs.
pub(crate) fn linebreaks_or_spaces<'s>(input: &mut Input<'s>) -> PResult<&'s str> {
    take_till_byte(input, 1, |byte| {
        !((byte == b' ') | (byte == b'\n') | (byte == b'\r'))
    })
}

/// Like winnow's `till_line_ending`: the text up to a `\n` or `\r\n`, or to the end, failing at a
/// `\r` that isn't followed by a `\n`.
pub(crate) fn till_line_ending<'s>(input: &mut Input<'s>) -> PResult<&'s str> {
    let len = find_byte(input.input.as_bytes(), |byte| {
        (byte == b'\n') | (byte == b'\r')
    });
    let text = input.next_slice(len);
    if input.input.starts_with('\r') && !input.input.starts_with("\r\n") {
        return Err(ErrMode::Backtrack(ParseErr::from_input(input)));
    }
    Ok(text)
}

/// Like `take_escaped(none_of(['\\', '"']), '\\', any)`: the text of a double quoted scalar up to
/// its closing quote, where a backslash escapes the character after it.
pub(crate) fn double_quoted_text<'s>(input: &mut Input<'s>) -> PResult<&'s str> {
    let text = input.input;
    let bytes = text.as_bytes();
    let mut len = 0;
    loop {
        len += find_byte(&bytes[len..], |byte| (byte == b'"') | (byte == b'\\'));
        if bytes.get(len) != Some(&b'\\') {
            return Ok(input.next_slice(len));
        }
        match text[len + 1..].chars().next() {
            Some(escaped) => len += 1 + escaped.len_utf8(),
            None => {
                // nothing to escape
                input.next_slice(len + 1);
                return Err(ErrMode::Backtrack(ParseErr::from_input(input)));
            }
        }
    }
}

/// Like `repeat(0.., alt((none_of('\''), "''")))`: the text of a single quoted scalar up to its
/// closing quote, where two quotes are an escaped quote.
pub(crate) fn single_quoted_text<'s>(input: &mut Input<'s>) -> PResult<&'s str> {
    let bytes = input.input.as_bytes();
    let mut len = 0;
    loop {
        len += find_byte(&bytes[len..], |byte| byte == b'\'');
        if bytes.get(len + 1) == Some(&b'\'') {
            len += 2;
        } else {
            return Ok(input.next_slice(len));
        }
    }
}

/// The length of the rest of a line of a plain scalar after its first character, which is the
/// same as this, without its overhead on every word:
///
/// ```text
/// repeat(0.., alt((
///     take_till(1.., |c| c.is_ascii_whitespace() || c == ':' || safe_in && is_flow_indicator(c)),
///     terminated(':', peek(none_of(|c| c.is_ascii_whitespace() || safe_in && is_flow_indicator(c)))),
///     terminated(space1, peek(not(alt((
///         one_of(|c| matches!(c, '\n' | '\r' | '#') || safe_in && is_flow_indicator(c)),
///         (':', one_of(|c| c.is_ascii_whitespace() || safe_in && is_flow_indicator(c))),
///         eof,
///     ))))),
/// )))
/// ```
pub(crate) fn plain_scalar_chars_len<const SAFE_IN: bool>(bytes: &[u8]) -> usize {
    let is_flow = |byte| SAFE_IN && is_flow_indicator(byte);
    let mut len = 0;
    loop {
        len += find_byte(&bytes[len..], |byte| {
            is_ascii_whitespace(byte) | (byte == b':') | is_flow(byte)
        });
        match bytes.get(len) {
            Some(b':') => match bytes.get(len + 1) {
                Some(&next) if !(is_ascii_whitespace(next) || is_flow(next)) => len += 1,
                _ => return len,
            },
            Some(b' ' | b'\t') => {
                let spaces = bytes[len..]
                    .iter()
                    .position(|&byte| byte != b' ' && byte != b'\t')
                    .unwrap_or(bytes.len() - len);
                let ends = match bytes.get(len + spaces) {
                    None => true,
                    Some(&next) if matches!(next, b'\n' | b'\r' | b'#') || is_flow(next) => true,
                    Some(b':') => bytes
                        .get(len + spaces + 1)
                        .is_some_and(|&next| is_ascii_whitespace(next) || is_flow(next)),
                    Some(_) => false,
                };
                if ends {
                    return len;
                }
                len += spaces;
            }
            _ => return len,
        }
    }
}

/// Whether the byte is a space, tab, line feed, form feed or carriage return, like
/// `char::is_ascii_whitespace`.
#[inline(always)]
pub(crate) fn is_ascii_whitespace(byte: u8) -> bool {
    (byte == b' ') | (byte == b'\t') | (byte == b'\n') | (byte == b'\x0C') | (byte == b'\r')
}

/// Whether the byte is a flow indicator: `,`, `[`, `]`, `{` or `}`.
#[inline(always)]
pub(crate) fn is_flow_indicator(byte: u8) -> bool {
    (byte == b',') | (byte == b'[') | (byte == b']') | (byte == b'{') | (byte == b'}')
}

/// The index of the first byte that `is_stop` matches, or the length when none does.
#[inline(always)]
pub(crate) fn find_byte(bytes: &[u8], is_stop: impl Fn(u8) -> bool) -> usize {
    let (chunks, rest) = bytes.as_chunks::<16>();
    for (index, chunk) in chunks.iter().enumerate() {
        // a bit for each of the sixteen, which is compared as one vector and its mask
        let mut mask = 0u16;
        for (bit, &byte) in chunk.iter().enumerate() {
            mask |= u16::from(is_stop(byte)) << bit;
        }
        if mask != 0 {
            return index * 16 + mask.trailing_zeros() as usize;
        }
    }
    let offset = chunks.len() * 16;
    rest.iter()
        .position(|&byte| is_stop(byte))
        .map_or(bytes.len(), |position| offset + position)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_first_stop_byte() {
        let is_stop = |byte| (byte == b':') | (byte == b'\n');
        for len in 0..40 {
            for stop in 0..=len {
                let mut bytes = vec![b'a'; len];
                if stop < len {
                    bytes[stop] = b':';
                }
                assert_eq!(find_byte(&bytes, is_stop), stop, "len {len} stop {stop}");
            }
        }
    }
}
