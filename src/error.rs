use std::fmt;

#[derive(Debug)]
pub enum LlrpError {
    IoError(std::io::Error),
    ParseError(String),
    EncodeError(String),
    InvalidData(String),
    UnknownParameterType(u16),
}

impl fmt::Display for LlrpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LlrpError::IoError(e) => write!(f, "IO error: {}", e),
            LlrpError::ParseError(s) => write!(f, "Parse error: {}", s),
            LlrpError::EncodeError(s) => write!(f, "Encode error: {}", s),
            LlrpError::InvalidData(s) => write!(f, "Invalid data: {}", s),
            LlrpError::UnknownParameterType(t) => write!(f, "Unknown parameter type: {}", t),
        }
    }
}

impl std::error::Error for LlrpError {}

impl From<std::io::Error> for LlrpError {
    fn from(err: std::io::Error) -> Self {
        LlrpError::IoError(err)
    }
}

impl<I> From<nom::Err<nom::error::Error<I>>> for LlrpError {
    fn from(_err: nom::Err<nom::error::Error<I>>) -> Self {
        LlrpError::ParseError("Parse failed".to_string())
    }
}

pub type Result<T> = std::result::Result<T, LlrpError>;

