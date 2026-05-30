pub mod ast;
pub mod lexer;
pub mod parser;

pub use ast::*;
pub use lexer::*;

use common::Result;

pub fn parse(query: &str) -> Result<Expr> {
    let tokens = lexer::tokenize(query)?;
    parser::parse(tokens)
}

pub use parser::parse_duration_nanos;
