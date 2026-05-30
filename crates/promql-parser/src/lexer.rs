use common::{Result, TsdbError};

use crate::ast::Position;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Token {
    Ident(String),
    Number(String),
    String(String),
    Duration(String),

    Plus,
    Minus,
    Mul,
    Div,
    Mod,
    Pow,

    Eq,
    Neq,
    Lt,
    Gt,
    Lte,
    Gte,

    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Colon,
    Semicolon,
    Blank,
    Times,

    Offset,
    By,
    Without,
    On,
    Ignoring,
    GroupLeft,
    GroupRight,

    And,
    Or,
    Unless,

    Eof,
}

impl Token {
    pub fn is_agg_op(&self) -> bool {
        matches!(
            self,
            Token::Ident(ref s) if matches!(s.as_str(), "sum" | "min" | "max" | "avg" | "group" | "stddev" | "stdvar" | "count" | "count_values" | "bottomk" | "topk" | "quantile")
        )
    }

    pub fn to_agg_op(&self) -> Option<&'static str> {
        if let Token::Ident(s) = self {
            match s.as_str() {
                "sum" => Some("sum"),
                "min" => Some("min"),
                "max" => Some("max"),
                "avg" => Some("avg"),
                "group" => Some("group"),
                "stddev" => Some("stddev"),
                "stdvar" => Some("stdvar"),
                "count" => Some("count"),
                "count_values" => Some("count_values"),
                "bottomk" => Some("bottomk"),
                "topk" => Some("topk"),
                "quantile" => Some("quantile"),
                _ => None,
            }
        } else {
            None
        }
    }
}

#[derive(Debug, Clone)]
pub struct TokenWithPos {
    pub token: Token,
    pub pos: Position,
}

pub fn tokenize(input: &str) -> Result<Vec<TokenWithPos>> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    let len = chars.len();

    while i < len {
        let start = i;
        let c = chars[i];

        if c.is_whitespace() {
            i += 1;
            continue;
        }

        if c.is_ascii_alphabetic() || c == '_' {
            let mut j = i + 1;
            while j < len {
                if chars[j].is_ascii_alphanumeric() || chars[j] == '_' {
                    j += 1;
                } else if chars[j] == ':' {
                    if j + 1 < len && (chars[j + 1].is_ascii_alphabetic() || chars[j + 1] == '_' || chars[j + 1] == ':') {
                        j += 1;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            let ident: String = chars[i..j].iter().collect();
            let token = match_keyword(&ident);
            tokens.push(TokenWithPos {
                token,
                pos: Position::new(start, j),
            });
            i = j;
            continue;
        }

        if c == ':' {
            if i + 1 < len && (chars[i + 1].is_ascii_alphabetic() || chars[i + 1] == '_') {
                let mut j = i + 1;
                while j < len {
                    if chars[j].is_ascii_alphanumeric() || chars[j] == '_' {
                        j += 1;
                    } else if chars[j] == ':' {
                        if j + 1 < len && (chars[j + 1].is_ascii_alphabetic() || chars[j + 1] == '_' || chars[j + 1] == ':') {
                            j += 1;
                        } else {
                            break;
                        }
                    } else {
                        break;
                    }
                }
                let ident: String = chars[i..j].iter().collect();
                let token = match_keyword(&ident);
                tokens.push(TokenWithPos {
                    token,
                    pos: Position::new(start, j),
                });
                i = j;
                continue;
            }

            tokens.push(TokenWithPos {
                token: Token::Colon,
                pos: Position::new(start, start + 1),
            });
            i += 1;
            continue;
        }

        if c.is_ascii_digit() {
            let mut j = i + 1;
            let mut is_duration = false;

            while j < len && (chars[j].is_ascii_digit() || chars[j] == '.') {
                j += 1;
            }

            while j < len {
                let dc = chars[j];
                if dc.is_ascii_digit() {
                    j += 1;
                    is_duration = true;
                } else if is_duration_unit(dc) {
                    j += 1;
                    is_duration = true;
                } else {
                    break;
                }
            }

            let s: String = chars[i..j].iter().collect();
            if is_duration {
                tokens.push(TokenWithPos {
                    token: Token::Duration(s),
                    pos: Position::new(start, j),
                });
            } else {
                tokens.push(TokenWithPos {
                    token: Token::Number(s),
                    pos: Position::new(start, j),
                });
            }
            i = j;
            continue;
        }

        match c {
            '"' | '\'' => {
                let quote = c;
                let mut j = i + 1;
                let mut s = String::new();
                while j < len && chars[j] != quote {
                    if chars[j] == '\\' && j + 1 < len {
                        j += 1;
                        match chars[j] {
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            '\\' => s.push('\\'),
                            '"' => s.push('"'),
                            '\'' => s.push('\''),
                            c => s.push(c),
                        }
                    } else {
                        s.push(chars[j]);
                    }
                    j += 1;
                }
                if j >= len {
                    return Err(TsdbError::parse_error("unterminated string"));
                }
                tokens.push(TokenWithPos {
                    token: Token::String(s),
                    pos: Position::new(start, j + 1),
                });
                i = j + 1;
                continue;
            }
            '+' => {
                tokens.push(TokenWithPos {
                    token: Token::Plus,
                    pos: Position::new(start, start + 1),
                });
                i += 1;
                continue;
            }
            '-' => {
                tokens.push(TokenWithPos {
                    token: Token::Minus,
                    pos: Position::new(start, start + 1),
                });
                i += 1;
                continue;
            }
            '*' => {
                tokens.push(TokenWithPos {
                    token: Token::Mul,
                    pos: Position::new(start, start + 1),
                });
                i += 1;
                continue;
            }
            '/' => {
                tokens.push(TokenWithPos {
                    token: Token::Div,
                    pos: Position::new(start, start + 1),
                });
                i += 1;
                continue;
            }
            '%' => {
                tokens.push(TokenWithPos {
                    token: Token::Mod,
                    pos: Position::new(start, start + 1),
                });
                i += 1;
                continue;
            }
            '^' => {
                tokens.push(TokenWithPos {
                    token: Token::Pow,
                    pos: Position::new(start, start + 1),
                });
                i += 1;
                continue;
            }
            '=' => {
                if i + 1 < len && chars[i + 1] == '=' {
                    tokens.push(TokenWithPos {
                        token: Token::Eq,
                        pos: Position::new(start, start + 2),
                    });
                    i += 2;
                } else {
                    tokens.push(TokenWithPos {
                        token: Token::Eq,
                        pos: Position::new(start, start + 1),
                    });
                    i += 1;
                }
                continue;
            }
            '!' => {
                if i + 1 < len && chars[i + 1] == '=' {
                    tokens.push(TokenWithPos {
                        token: Token::Neq,
                        pos: Position::new(start, start + 2),
                    });
                    i += 2;
                } else if i + 1 < len && chars[i + 1] == '~' {
                    tokens.push(TokenWithPos {
                        token: Token::Neq,
                        pos: Position::new(start, start + 2),
                    });
                    i += 2;
                } else {
                    return Err(TsdbError::parse_error(format!(
                        "unexpected character '!' at position {}",
                        i
                    )));
                }
                continue;
            }
            '<' => {
                if i + 1 < len && chars[i + 1] == '=' {
                    tokens.push(TokenWithPos {
                        token: Token::Lte,
                        pos: Position::new(start, start + 2),
                    });
                    i += 2;
                } else {
                    tokens.push(TokenWithPos {
                        token: Token::Lt,
                        pos: Position::new(start, start + 1),
                    });
                    i += 1;
                }
                continue;
            }
            '>' => {
                if i + 1 < len && chars[i + 1] == '=' {
                    tokens.push(TokenWithPos {
                        token: Token::Gte,
                        pos: Position::new(start, start + 2),
                    });
                    i += 2;
                } else {
                    tokens.push(TokenWithPos {
                        token: Token::Gt,
                        pos: Position::new(start, start + 1),
                    });
                    i += 1;
                }
                continue;
            }
            '~' => {
                tokens.push(TokenWithPos {
                    token: Token::Eq,
                    pos: Position::new(start, start + 1),
                });
                i += 1;
                continue;
            }
            '(' => {
                tokens.push(TokenWithPos {
                    token: Token::LParen,
                    pos: Position::new(start, start + 1),
                });
                i += 1;
                continue;
            }
            ')' => {
                tokens.push(TokenWithPos {
                    token: Token::RParen,
                    pos: Position::new(start, start + 1),
                });
                i += 1;
                continue;
            }
            '{' => {
                tokens.push(TokenWithPos {
                    token: Token::LBrace,
                    pos: Position::new(start, start + 1),
                });
                i += 1;
                continue;
            }
            '}' => {
                tokens.push(TokenWithPos {
                    token: Token::RBrace,
                    pos: Position::new(start, start + 1),
                });
                i += 1;
                continue;
            }
            '[' => {
                tokens.push(TokenWithPos {
                    token: Token::LBracket,
                    pos: Position::new(start, start + 1),
                });
                i += 1;
                continue;
            }
            ']' => {
                tokens.push(TokenWithPos {
                    token: Token::RBracket,
                    pos: Position::new(start, start + 1),
                });
                i += 1;
                continue;
            }
            ',' => {
                tokens.push(TokenWithPos {
                    token: Token::Comma,
                    pos: Position::new(start, start + 1),
                });
                i += 1;
                continue;
            }
            ';' => {
                tokens.push(TokenWithPos {
                    token: Token::Semicolon,
                    pos: Position::new(start, start + 1),
                });
                i += 1;
                continue;
            }
            _ => {
                return Err(TsdbError::parse_error(format!(
                    "unexpected character '{}' at position {}",
                    c, i
                )));
            }
        }
    }

    tokens.push(TokenWithPos {
        token: Token::Eof,
        pos: Position::new(len, len),
    });

    Ok(tokens)
}

fn match_keyword(ident: &str) -> Token {
    match ident {
        "offset" => Token::Offset,
        "by" => Token::By,
        "without" => Token::Without,
        "on" => Token::On,
        "ignoring" => Token::Ignoring,
        "group_left" => Token::GroupLeft,
        "group_right" => Token::GroupRight,
        "and" => Token::And,
        "or" => Token::Or,
        "unless" => Token::Unless,
        _ => Token::Ident(ident.to_string()),
    }
}

fn is_duration_unit(c: char) -> bool {
    matches!(c, 's' | 'm' | 'h' | 'd' | 'w' | 'y' | 'μ' | 'n')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenize_simple() {
        let tokens = tokenize("1 + 2").unwrap();
        assert_eq!(tokens.len(), 4);
        assert!(matches!(tokens[0].token, Token::Number(ref s) if s == "1"));
        assert!(matches!(tokens[1].token, Token::Plus));
        assert!(matches!(tokens[2].token, Token::Number(ref s) if s == "2"));
        assert!(matches!(tokens[3].token, Token::Eof));
    }

    #[test]
    fn test_tokenize_identifier() {
        let tokens = tokenize("http_requests_total").unwrap();
        assert_eq!(tokens.len(), 2);
        assert!(matches!(tokens[0].token, Token::Ident(ref s) if s == "http_requests_total"));
    }

    #[test]
    fn test_tokenize_metric_selector() {
        let tokens = tokenize(r#"http_requests_total{method="GET"}"#).unwrap();
        assert_eq!(tokens.len(), 7);
        assert!(matches!(tokens[0].token, Token::Ident(ref s) if s == "http_requests_total"));
        assert!(matches!(tokens[1].token, Token::LBrace));
        assert!(matches!(tokens[2].token, Token::Ident(ref s) if s == "method"));
        assert!(matches!(tokens[3].token, Token::Eq));
        assert!(matches!(tokens[4].token, Token::String(ref s) if s == "GET"));
        assert!(matches!(tokens[5].token, Token::RBrace));
    }

    #[test]
    fn test_tokenize_duration() {
        let tokens = tokenize("5m").unwrap();
        assert_eq!(tokens.len(), 2);
        assert!(matches!(tokens[0].token, Token::Duration(ref s) if s == "5m"));
    }

    #[test]
    fn test_tokenize_string() {
        let tokens = tokenize("\"hello world\"").unwrap();
        assert_eq!(tokens.len(), 2);
        assert!(matches!(tokens[0].token, Token::String(ref s) if s == "hello world"));
    }
}
