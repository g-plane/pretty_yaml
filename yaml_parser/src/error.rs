use crate::Input;
use std::{error::Error, fmt};
use winnow::error::{ContextError, ParseError};

#[derive(Clone, Debug)]
/// Error type for syntax errors.
pub struct SyntaxError {
    offset: usize,
    message: String,
}

impl SyntaxError {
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
        write!(
            f,
            "syntax error at offset {}: {}",
            self.offset, self.message,
        )
    }
}

impl<'s> From<ParseError<Input<'s>, ContextError>> for SyntaxError {
    fn from(err: ParseError<Input<'s>, ContextError>) -> Self {
        Self {
            offset: err.offset(),
            message: err.inner().to_string(),
        }
    }
}

impl Error for SyntaxError {}
