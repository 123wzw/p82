use std::fmt;

use thiserror::Error;

#[derive(Error, Debug)]
pub enum TsdbError {
    #[error("Parse error: {0}")]
    ParseError(String),

    #[error("Query error: {0}")]
    QueryError(String),

    #[error("Storage error: {0}")]
    StorageError(String),

    #[error("Execution error: {0}")]
    ExecutionError(String),

    #[error("Index error: {0}")]
    IndexError(String),

    #[error("Network error: {0}")]
    NetworkError(String),

    #[error("Raft error: {0}")]
    RaftError(String),

    #[error("S3 error: {0}")]
    S3Error(String),

    #[error("Arrow error: {0}")]
    ArrowError(#[from] arrow::error::ArrowError),

    #[error("Parquet error: {0}")]
    ParquetError(#[from] parquet::errors::ParquetError),

    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    SerializationError(String),

    #[error("Invalid argument: {0}")]
    InvalidArgument(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Internal error: {0}")]
    InternalError(String),
}

impl TsdbError {
    pub fn parse_error(msg: impl Into<String>) -> Self {
        TsdbError::ParseError(msg.into())
    }

    pub fn query_error(msg: impl Into<String>) -> Self {
        TsdbError::QueryError(msg.into())
    }

    pub fn storage_error(msg: impl Into<String>) -> Self {
        TsdbError::StorageError(msg.into())
    }

    pub fn execution_error(msg: impl Into<String>) -> Self {
        TsdbError::ExecutionError(msg.into())
    }

    pub fn index_error(msg: impl Into<String>) -> Self {
        TsdbError::IndexError(msg.into())
    }
}

pub type Result<T> = std::result::Result<T, TsdbError>;

#[derive(Debug, Clone)]
pub struct ParseErrorContext {
    pub input: String,
    pub position: usize,
    pub message: String,
}

impl fmt::Display for ParseErrorContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (line, col) = self.get_line_col();
        write!(
            f,
            "Parse error at line {} column {}: {}\n{}",
            line,
            col,
            self.message,
            self.get_error_context()
        )
    }
}

impl ParseErrorContext {
    fn get_line_col(&self) -> (usize, usize) {
        let mut line = 1;
        let mut col = 1;
        for (i, c) in self.input.chars().enumerate() {
            if i >= self.position {
                break;
            }
            if c == '\n' {
                line += 1;
                col = 1;
            } else {
                col += 1;
            }
        }
        (line, col)
    }

    fn get_error_context(&self) -> String {
        let lines: Vec<&str> = self.input.lines().collect();
        let (line_num, _) = self.get_line_col();
        let line_idx = line_num.saturating_sub(1);

        if line_idx >= lines.len() {
            return String::new();
        }

        let start = line_idx.saturating_sub(2);
        let end = std::cmp::min(line_idx + 3, lines.len());

        let mut context = String::new();
        for i in start..end {
            let prefix = if i == line_idx { ">>" } else { "  " };
            context.push_str(&format!("{} {:3} | {}\n", prefix, i + 1, lines[i]));
        }
        context
    }
}
