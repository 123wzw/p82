use common::{LabelMatcher, Result, TsdbError};

use crate::ast::*;
use crate::lexer::{Token, TokenWithPos};

pub fn parse(tokens: Vec<TokenWithPos>) -> Result<Expr> {
    let mut parser = Parser::new(tokens);
    parser.init_functions();
    parser.parse()
}

struct Parser {
    tokens: Vec<TokenWithPos>,
    pos: usize,
}

impl Parser {
    fn new(tokens: Vec<TokenWithPos>) -> Self {
        Self { tokens, pos: 0 }
    }

    fn init_functions(&self) {
        crate::ast::init_functions();
    }

    fn current(&self) -> &TokenWithPos {
        &self.tokens[self.pos]
    }

    fn peek(&self, offset: usize) -> Option<&TokenWithPos> {
        self.tokens.get(self.pos + offset)
    }

    fn advance(&mut self) -> TokenWithPos {
        let token = self.tokens[self.pos].clone();
        self.pos += 1;
        token
    }

    fn expect(&mut self, token: &Token) -> Result<TokenWithPos> {
        let current = self.current();
        if std::mem::discriminant(&current.token) == std::mem::discriminant(token) {
            Ok(self.advance())
        } else {
            Err(TsdbError::parse_error(format!(
                "expected {:?}, got {:?}",
                token, current.token
            )))
        }
    }

    fn check(&self, token: &Token) -> bool {
        std::mem::discriminant(&self.current().token) == std::mem::discriminant(token)
    }

    fn parse(&mut self) -> Result<Expr> {
        let expr = self.parse_expr()?;
        self.expect(&Token::Eof)?;
        Ok(expr)
    }

    fn parse_expr(&mut self) -> Result<Expr> {
        self.parse_or_expr()
    }

    fn parse_or_expr(&mut self) -> Result<Expr> {
        let mut left = self.parse_and_expr()?;

        while self.check(&Token::Or) {
            let op_pos = self.advance().pos;
            let right = self.parse_and_expr()?;
            left = Expr::BinaryExpr(BinaryExpr {
                op: BinaryOp::Or,
                lhs: Box::new(left),
                rhs: Box::new(right),
                matching: None,
                return_bool: false,
                pos: op_pos,
            });
        }

        Ok(left)
    }

    fn parse_and_expr(&mut self) -> Result<Expr> {
        let mut left = self.parse_unless_expr()?;

        while self.check(&Token::And) {
            let op_pos = self.advance().pos;
            let right = self.parse_unless_expr()?;
            left = Expr::BinaryExpr(BinaryExpr {
                op: BinaryOp::And,
                lhs: Box::new(left),
                rhs: Box::new(right),
                matching: None,
                return_bool: false,
                pos: op_pos,
            });
        }

        Ok(left)
    }

    fn parse_unless_expr(&mut self) -> Result<Expr> {
        let mut left = self.parse_add_sub_expr()?;

        while self.check(&Token::Unless) {
            let op_pos = self.advance().pos;
            let right = self.parse_add_sub_expr()?;
            left = Expr::BinaryExpr(BinaryExpr {
                op: BinaryOp::Unless,
                lhs: Box::new(left),
                rhs: Box::new(right),
                matching: None,
                return_bool: false,
                pos: op_pos,
            });
        }

        Ok(left)
    }

    fn parse_add_sub_expr(&mut self) -> Result<Expr> {
        let mut left = self.parse_mul_div_mod_expr()?;

        loop {
            let op = match self.current().token {
                Token::Plus => Some((BinaryOp::Add, self.advance().pos)),
                Token::Minus => Some((BinaryOp::Sub, self.advance().pos)),
                _ => None,
            };

            if let Some((op, pos)) = op {
                let right = self.parse_mul_div_mod_expr()?;
                left = Expr::BinaryExpr(BinaryExpr {
                    op,
                    lhs: Box::new(left),
                    rhs: Box::new(right),
                    matching: None,
                    return_bool: false,
                    pos,
                });
            } else {
                break;
            }
        }

        Ok(left)
    }

    fn parse_mul_div_mod_expr(&mut self) -> Result<Expr> {
        let mut left = self.parse_pow_expr()?;

        loop {
            let op = match self.current().token {
                Token::Mul => Some((BinaryOp::Mul, self.advance().pos)),
                Token::Div => Some((BinaryOp::Div, self.advance().pos)),
                Token::Mod => Some((BinaryOp::Mod, self.advance().pos)),
                _ => None,
            };

            if let Some((op, pos)) = op {
                let right = self.parse_pow_expr()?;
                left = Expr::BinaryExpr(BinaryExpr {
                    op,
                    lhs: Box::new(left),
                    rhs: Box::new(right),
                    matching: None,
                    return_bool: false,
                    pos,
                });
            } else {
                break;
            }
        }

        Ok(left)
    }

    fn parse_pow_expr(&mut self) -> Result<Expr> {
        let mut left = self.parse_unary_expr()?;

        if self.check(&Token::Pow) {
            let op_pos = self.advance().pos;
            let right = self.parse_pow_expr()?;
            left = Expr::BinaryExpr(BinaryExpr {
                op: BinaryOp::Pow,
                lhs: Box::new(left),
                rhs: Box::new(right),
                matching: None,
                return_bool: false,
                pos: op_pos,
            });
        }

        Ok(left)
    }

    fn parse_unary_expr(&mut self) -> Result<Expr> {
        match self.current().token {
            Token::Plus => {
                let pos = self.advance().pos;
                let expr = self.parse_unary_expr()?;
                Ok(Expr::UnaryExpr(UnaryExpr {
                    op: UnaryOp::Pos,
                    expr: Box::new(expr),
                    pos,
                }))
            }
            Token::Minus => {
                let pos = self.advance().pos;
                let expr = self.parse_unary_expr()?;
                Ok(Expr::UnaryExpr(UnaryExpr {
                    op: UnaryOp::Neg,
                    expr: Box::new(expr),
                    pos,
                }))
            }
            _ => self.parse_comparison_expr(),
        }
    }

    fn parse_comparison_expr(&mut self) -> Result<Expr> {
        let mut left = self.parse_primary_expr()?;

        loop {
            let op = match self.current().token {
                Token::Eq => Some((BinaryOp::Eq, self.advance().pos)),
                Token::Neq => Some((BinaryOp::Neq, self.advance().pos)),
                Token::Gt => Some((BinaryOp::Gt, self.advance().pos)),
                Token::Lt => Some((BinaryOp::Lt, self.advance().pos)),
                Token::Gte => Some((BinaryOp::Gte, self.advance().pos)),
                Token::Lte => Some((BinaryOp::Lte, self.advance().pos)),
                _ => None,
            };

            if let Some((op, pos)) = op {
                let right = self.parse_primary_expr()?;
                left = Expr::BinaryExpr(BinaryExpr {
                    op,
                    lhs: Box::new(left),
                    rhs: Box::new(right),
                    matching: None,
                    return_bool: false,
                    pos,
                });
            } else {
                break;
            }
        }

        Ok(left)
    }

    fn parse_primary_expr(&mut self) -> Result<Expr> {
        match self.current().token.clone() {
            Token::Number(s) => {
                let pos = self.advance().pos;
                let value = s.parse::<f64>().map_err(|e| {
                    TsdbError::parse_error(format!("invalid number: {}, {}", s, e))
                })?;
                Ok(Expr::NumberLiteral(NumberLiteral { value, pos }))
            }
            Token::String(s) => {
                let pos = self.advance().pos;
                Ok(Expr::StringLiteral(StringLiteral { value: s, pos }))
            }
            Token::LParen => {
                let pos = self.advance().pos;
                let expr = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                let expr = Expr::ParenExpr(ParenExpr {
                    expr: Box::new(expr),
                    pos,
                });
                self.parse_subquery_suffix(expr)
            }
            Token::Ident(name) => {
                let start_pos = self.current().pos;
                self.advance();

                if self.check(&Token::LParen) {
                    self.advance();
                    let func = get_function(&name).ok_or_else(|| {
                        TsdbError::parse_error(format!("unknown function: {}", name))
                    })?;
                    let mut args = Vec::new();

                    if !self.check(&Token::RParen) {
                        args.push(self.parse_expr()?);
                        while self.check(&Token::Comma) {
                            self.advance();
                            args.push(self.parse_expr()?);
                        }
                    }

                    self.expect(&Token::RParen)?;

                    let end_pos = self.current().pos;
                    let pos = Position::new(start_pos.start, end_pos.end);
                    let expr = Expr::Call(Call { func, args, pos });
                    return self.parse_subquery_suffix(expr);
                }

                if let Some(agg_op_str) = token_to_agg_op(&name) {
                    let agg_op = match agg_op_str {
                        "sum" => AggregateOp::Sum,
                        "min" => AggregateOp::Min,
                        "max" => AggregateOp::Max,
                        "avg" => AggregateOp::Avg,
                        "group" => AggregateOp::Group,
                        "stddev" => AggregateOp::Stddev,
                        "stdvar" => AggregateOp::Stdvar,
                        "count" => AggregateOp::Count,
                        "count_values" => AggregateOp::CountValues,
                        "bottomk" => AggregateOp::Bottomk,
                        "topk" => AggregateOp::Topk,
                        "quantile" => AggregateOp::Quantile,
                        _ => unreachable!(),
                    };

                    let mut grouping = Vec::new();
                    let mut without = false;

                    if self.check(&Token::By) || self.check(&Token::Without) {
                        without = self.check(&Token::Without);
                        self.advance();
                        self.expect(&Token::LParen)?;
                        if !self.check(&Token::RParen) {
                            if let Token::Ident(label) = self.advance().token {
                                grouping.push(label);
                            }
                            while self.check(&Token::Comma) {
                                self.advance();
                                if let Token::Ident(label) = self.advance().token {
                                    grouping.push(label);
                                }
                            }
                        }
                        self.expect(&Token::RParen)?;
                    }

                    self.expect(&Token::LParen)?;

                    let mut param = None;
                    if matches!(agg_op, AggregateOp::Topk | AggregateOp::Bottomk | AggregateOp::CountValues | AggregateOp::Quantile) {
                        param = Some(Box::new(self.parse_expr()?));
                        self.expect(&Token::Comma)?;
                    }

                    let expr = Box::new(self.parse_expr()?);
                    self.expect(&Token::RParen)?;

                    let end_pos = self.current().pos;
                    return Ok(Expr::AggregateExpr(AggregateExpr {
                        op: agg_op,
                        expr,
                        param,
                        grouping,
                        without,
                        pos: Position::new(start_pos.start, end_pos.end),
                    }));
                }

                let name = Some(name);
                let label_matchers = if self.check(&Token::LBrace) {
                    self.parse_label_matchers()?
                } else {
                    Vec::new()
                };

                let end_pos = self.current().pos;
                let pos = Position::new(start_pos.start, end_pos.end);

                let vs = VectorSelector {
                    name: name.clone(),
                    label_matchers: label_matchers.clone(),
                    offset: None,
                    pos,
                };

                let expr = Expr::VectorSelector(vs);

                let range_info = self.parse_range_or_subquery_suffix()?;

                let offset = if self.check(&Token::Offset) {
                    self.advance();
                    if let Token::Duration(s) = self.advance().token {
                        Some(parse_duration_nanos(&s)?)
                    } else {
                        return Err(TsdbError::parse_error("expected duration after offset"));
                    }
                } else {
                    None
                };

                let end_pos = self.current().pos;
                let pos = Position::new(start_pos.start, end_pos.end);

                match range_info {
                    Some((range, Some(step))) => {
                        let base_expr = if let Some(off) = offset {
                            Expr::VectorSelector(VectorSelector {
                                name,
                                label_matchers,
                                offset: Some(off),
                                pos,
                            })
                        } else {
                            expr.clone()
                        };
                        Ok(Expr::SubqueryExpr(SubqueryExpr {
                            expr: Box::new(base_expr),
                            range,
                            step,
                            offset: None,
                            pos,
                        }))
                    }
                    Some((range, None)) => {
                        Ok(Expr::MatrixSelector(MatrixSelector {
                            name,
                            label_matchers,
                            range,
                            offset,
                            pos,
                        }))
                    }
                    None => {
                        Ok(Expr::VectorSelector(VectorSelector {
                            name,
                            label_matchers,
                            offset,
                            pos,
                        }))
                    }
                }
            }
            Token::LBrace => {
                let start_pos = self.advance().pos;
                let label_matchers = self.parse_label_matchers()?;
                let end_pos = self.current().pos;
                let pos = Position::new(start_pos.start, end_pos.end);

                Ok(Expr::VectorSelector(VectorSelector {
                    name: None,
                    label_matchers,
                    offset: None,
                    pos,
                }))
            }
            _ => Err(TsdbError::parse_error(format!(
                "unexpected token: {:?}",
                self.current().token
            ))),
        }
    }

    fn parse_range_or_subquery_suffix(&mut self) -> Result<Option<(i64, Option<i64>)>> {
        if !self.check(&Token::LBracket) {
            return Ok(None);
        }

        self.advance();

        let range = if let Token::Duration(s) = self.advance().token {
            parse_duration_nanos(&s)?
        } else {
            return Err(TsdbError::parse_error("expected duration in range selector"));
        };

        if self.check(&Token::Colon) {
            self.advance();
            let step = if self.check(&Token::RBracket) {
                0
            } else {
                if let Token::Duration(s) = self.advance().token {
                    parse_duration_nanos(&s)?
                } else {
                    return Err(TsdbError::parse_error("expected duration in subquery step"));
                }
            };
            self.expect(&Token::RBracket)?;
            Ok(Some((range, Some(step))))
        } else {
            self.expect(&Token::RBracket)?;
            Ok(Some((range, None)))
        }
    }

    fn parse_subquery_suffix(&mut self, expr: Expr) -> Result<Expr> {
        let suffix = self.parse_range_or_subquery_suffix()?;

        let (range, step) = match suffix {
            Some((r, Some(s))) => (r, s),
            Some((_, None)) => {
                return Err(TsdbError::parse_error(
                    "expected subquery with step, e.g. [1h:5m], not just [1h] after expression"
                ));
            }
            None => return Ok(expr),
        };

        let start_pos = match &expr {
            Expr::Call(c) => c.pos.start,
            Expr::ParenExpr(p) => p.pos.start,
            Expr::VectorSelector(v) => v.pos.start,
            Expr::MatrixSelector(m) => m.pos.start,
            _ => 0,
        };

        let offset = if self.check(&Token::Offset) {
            self.advance();
            if let Token::Duration(s) = self.advance().token {
                Some(parse_duration_nanos(&s)?)
            } else {
                return Err(TsdbError::parse_error("expected duration after offset"));
            }
        } else {
            None
        };

        let end_pos = self.current().pos;
        let pos = Position::new(start_pos, end_pos.end);

        Ok(Expr::SubqueryExpr(SubqueryExpr {
            expr: Box::new(expr),
            range,
            step,
            offset,
            pos,
        }))
    }

    fn parse_label_matchers(&mut self) -> Result<Vec<LabelMatcher>> {
        let mut matchers = Vec::new();
        self.expect(&Token::LBrace)?;

        if !self.check(&Token::RBrace) {
            matchers.push(self.parse_label_matcher()?);
            while self.check(&Token::Comma) {
                self.advance();
                matchers.push(self.parse_label_matcher()?);
            }
        }

        self.expect(&Token::RBrace)?;
        Ok(matchers)
    }

    fn parse_label_matcher(&mut self) -> Result<LabelMatcher> {
        let name = if let Token::Ident(name) = self.advance().token {
            name
        } else {
            return Err(TsdbError::parse_error("expected label name"));
        };

        let current = self.current().clone();
        let is_regex = match &current.token {
            Token::Eq => {
                if let Some(next) = self.peek(1) {
                    matches!(next.token, Token::String(_))
                } else {
                    false
                }
            }
            Token::Neq => false,
            _ => {
                return Err(TsdbError::parse_error(format!(
                    "expected label matcher operator, got {:?}",
                    current.token
                )));
            }
        };

        let op_token = self.advance();
        let is_negation = matches!(op_token.token, Token::Neq);

        let value = if let Token::String(value) = self.advance().token {
            value
        } else {
            return Err(TsdbError::parse_error("expected label value string"));
        };

        if is_regex {
            if is_negation {
                Ok(LabelMatcher::RegexNoMatch(name, value))
            } else {
                Ok(LabelMatcher::RegexMatch(name, value))
            }
        } else {
            if is_negation {
                Ok(LabelMatcher::NotEqual(name, value))
            } else {
                Ok(LabelMatcher::Equal(name, value))
            }
        }
    }
}

fn token_to_agg_op(name: &str) -> Option<&'static str> {
    match name {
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
}

pub fn parse_duration_nanos(s: &str) -> Result<i64> {
    common::utils::parse_duration(s)
        .ok_or_else(|| TsdbError::parse_error(format!("invalid duration: {}", s)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_number() {
        let tokens = crate::lexer::tokenize("42").unwrap();
        let expr = parse(tokens).unwrap();
        assert!(matches!(expr, Expr::NumberLiteral(n) if n.value == 42.0));
    }

    #[test]
    fn test_parse_simple_vector_selector() {
        let tokens = crate::lexer::tokenize("http_requests_total").unwrap();
        let expr = parse(tokens).unwrap();
        assert!(matches!(expr, Expr::VectorSelector(vs) if vs.name == Some("http_requests_total".to_string())));
    }

    #[test]
    fn test_parse_vector_selector_with_labels() {
        let tokens =
            crate::lexer::tokenize(r#"http_requests_total{method="GET", status="200"}"#).unwrap();
        let expr = parse(tokens).unwrap();
        match expr {
            Expr::VectorSelector(vs) => {
                assert_eq!(vs.name, Some("http_requests_total".to_string()));
                assert_eq!(vs.label_matchers.len(), 2);
            }
            _ => panic!("expected vector selector"),
        }
    }

    #[test]
    fn test_parse_matrix_selector() {
        let tokens = crate::lexer::tokenize(r#"http_requests_total[5m]"#).unwrap();
        let expr = parse(tokens).unwrap();
        match expr {
            Expr::MatrixSelector(ms) => {
                assert_eq!(ms.name, Some("http_requests_total".to_string()));
                assert!(ms.range > 0);
            }
            _ => panic!("expected matrix selector"),
        }
    }

    #[test]
    fn test_parse_binary_expr() {
        let tokens = crate::lexer::tokenize("1 + 2 * 3").unwrap();
        let expr = parse(tokens).unwrap();
        match expr {
            Expr::BinaryExpr(be) => {
                assert_eq!(be.op, BinaryOp::Add);
                match *be.lhs {
                    Expr::NumberLiteral(n) => assert_eq!(n.value, 1.0),
                    _ => panic!("expected number"),
                }
                match *be.rhs {
                    Expr::BinaryExpr(inner) => {
                        assert_eq!(inner.op, BinaryOp::Mul);
                    }
                    _ => panic!("expected binary expr"),
                }
            }
            _ => panic!("expected binary expr"),
        }
    }

    #[test]
    fn test_parse_aggregate() {
        let tokens =
            crate::lexer::tokenize(r#"sum by (job) (http_requests_total)"#).unwrap();
        let expr = parse(tokens).unwrap();
        match expr {
            Expr::AggregateExpr(ae) => {
                assert_eq!(ae.op, AggregateOp::Sum);
                assert_eq!(ae.grouping, vec!["job".to_string()]);
                assert!(!ae.without);
            }
            _ => panic!("expected aggregate expr"),
        }
    }

    #[test]
    fn test_parse_function_call() {
        let tokens = crate::lexer::tokenize(r#"rate(http_requests_total[5m])"#).unwrap();
        let expr = parse(tokens).unwrap();
        match expr {
            Expr::Call(c) => {
                assert_eq!(c.func.name, "rate");
                assert_eq!(c.args.len(), 1);
            }
            _ => panic!("expected call expr"),
        }
    }

    #[test]
    fn test_parse_subquery() {
        let tokens =
            crate::lexer::tokenize(r#"http_requests_total[1h:5m]"#).unwrap();
        let expr = parse(tokens).unwrap();
        assert!(matches!(expr, Expr::SubqueryExpr(_)));
    }

    #[test]
    fn test_parse_offset() {
        let tokens =
            crate::lexer::tokenize(r#"http_requests_total offset 1h"#).unwrap();
        let expr = parse(tokens).unwrap();
        match expr {
            Expr::VectorSelector(vs) => {
                assert!(vs.offset.is_some());
            }
            _ => panic!("expected vector selector with offset"),
        }
    }

    #[test]
    fn test_parse_nested_subquery() {
        let tokens =
            crate::lexer::tokenize(r#"avg_over_time(avg_over_time(http_requests_total[5m])[1h:5m])"#).unwrap();
        let expr = parse(tokens).unwrap();
        match expr {
            Expr::Call(outer) => {
                assert_eq!(outer.func.name, "avg_over_time");
                assert_eq!(outer.args.len(), 1);
                match &outer.args[0] {
                    Expr::SubqueryExpr(sq) => {
                        assert!(sq.range > 0);
                        assert!(sq.step > 0);
                        match &*sq.expr {
                            Expr::Call(inner) => {
                                assert_eq!(inner.func.name, "avg_over_time");
                            }
                            _ => panic!("expected inner call expr"),
                        }
                    }
                    _ => panic!("expected subquery expr as argument"),
                }
            }
            _ => panic!("expected outer call expr"),
        }
    }

    #[test]
    fn test_parse_function_subquery() {
        let tokens =
            crate::lexer::tokenize(r#"rate(http_requests_total[5m])[1h:5m]"#).unwrap();
        let expr = parse(tokens).unwrap();
        match expr {
            Expr::SubqueryExpr(sq) => {
                assert!(sq.range > 0);
                assert!(sq.step > 0);
                match &*sq.expr {
                    Expr::Call(c) => {
                        assert_eq!(c.func.name, "rate");
                    }
                    _ => panic!("expected call inside subquery"),
                }
            }
            _ => panic!("expected subquery expr"),
        }
    }
}
