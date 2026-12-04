use crate::Input;
use std::{error::Error, fmt};
use winnow::{
    error::{AddContext, ErrMode, ParseError, ParserError, StrContext, StrContextValue},
    stream::Stream,
};

#[derive(Clone, Debug)]
/// Error type for syntax errors.
pub struct SyntaxError {
    input: String,
    offset: usize,
    message: String,
    code_frame: String,
}

impl SyntaxError {
    /// The input at the initial location when parsing started.
    pub fn input(&self) -> &str {
        &self.input
    }

    #[inline]
    /// The location where parsing failed.
    ///
    /// **Note:** This is an offset, not an index, and may point to the end of input on eof errors.
    pub fn offset(&self) -> usize {
        self.offset
    }

    #[inline]
    /// Message describing something is invalid or expected something else.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.code_frame)
    }
}

impl<'s> From<ParseError<Input<'s>, ParseErr>> for SyntaxError {
    fn from(err: ParseError<Input<'s>, ParseErr>) -> Self {
        Self {
            input: err.input().to_string(),
            offset: err.offset(),
            message: err.inner().to_string(),
            code_frame: err.to_string(),
        }
    }
}

impl Error for SyntaxError {}

pub(crate) type PResult<O> = Result<O, ErrMode<ParseErr>>;

/// The contexts that the parser adds to errors. An error keeps the ones that were added to it
/// as their indexes, since the parser backtracks a lot and most errors are thrown away.
const CONTEXTS: [StrContext; 13] = [
    StrContext::Label("tag property"),
    StrContext::Label("verbatim tag"),
    StrContext::Label("anchor property"),
    StrContext::Label("alias"),
    StrContext::Label("block scalar header"),
    StrContext::Label("directive"),
    StrContext::Label("indentation"),
    StrContext::Expected(StrContextValue::CharLiteral('"')),
    StrContext::Expected(StrContextValue::CharLiteral('\'')),
    StrContext::Expected(StrContextValue::CharLiteral(']')),
    StrContext::Expected(StrContextValue::CharLiteral('}')),
    StrContext::Expected(StrContextValue::CharLiteral('-')),
    StrContext::Expected(StrContextValue::StringLiteral("...")),
];
const CONTEXT_BITS: u32 = 4;
const MAX_CONTEXTS: u32 = u64::BITS / CONTEXT_BITS;

/// The parser's error, which writes the same message as winnow's `ContextError` without
/// allocating for its contexts.
#[derive(Clone, Copy, Debug, Default)]
pub struct ParseErr {
    /// The contexts in the order they were added, as their index in `CONTEXTS` plus one, four
    /// bits each from the lowest bits up.
    contexts: u64,
}

impl ParseErr {
    fn contexts(&self) -> impl Iterator<Item = &'static StrContext> + use<> {
        let contexts = self.contexts;
        (0..MAX_CONTEXTS)
            .map(move |i| (contexts >> (i * CONTEXT_BITS)) & ((1 << CONTEXT_BITS) - 1))
            .take_while(|id| *id != 0)
            .map(|id| &CONTEXTS[id as usize - 1])
    }
}

impl<I: Stream> ParserError<I> for ParseErr {
    type Inner = Self;

    #[inline]
    fn from_input(_input: &I) -> Self {
        Self::default()
    }

    #[inline(always)]
    fn into_inner(self) -> Result<Self::Inner, Self> {
        Ok(self)
    }
}

impl<I: Stream> AddContext<I, StrContext> for ParseErr {
    #[inline]
    fn add_context(
        mut self,
        _input: &I,
        _token_start: &<I as Stream>::Checkpoint,
        context: StrContext,
    ) -> Self {
        let id = CONTEXTS.iter().position(|c| *c == context);
        debug_assert!(id.is_some(), "unknown context {context:?}");
        let used = (u64::BITS - self.contexts.leading_zeros()).div_ceil(CONTEXT_BITS);
        if let Some(id) = id
            && used < MAX_CONTEXTS
        {
            self.contexts |= (id as u64 + 1) << (used * CONTEXT_BITS);
        }
        self
    }
}

/// The same message as winnow's `ContextError`, which also writes the error that caused it, but
/// no parser here fails because of another error.
impl fmt::Display for ParseErr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let expression = self.contexts().find_map(|c| match c {
            StrContext::Label(c) => Some(c),
            _ => None,
        });
        let expected = self
            .contexts()
            .filter_map(|c| match c {
                StrContext::Expected(c) => Some(c),
                _ => None,
            })
            .collect::<Vec<_>>();

        if let Some(expression) = expression {
            write!(f, "invalid {expression}")?;
        }

        if !expected.is_empty() {
            if expression.is_some() {
                writeln!(f)?;
            }

            write!(f, "expected ")?;
            for (i, expected) in expected.iter().enumerate() {
                if i != 0 {
                    write!(f, ", ")?;
                }
                write!(f, "{expected}")?;
            }
        }
        Ok(())
    }
}
