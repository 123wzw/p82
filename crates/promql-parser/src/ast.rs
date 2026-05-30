use serde::{Deserialize, Serialize};

use common::{LabelMatcher, Timestamp};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Expr {
    NumberLiteral(NumberLiteral),
    StringLiteral(StringLiteral),
    VectorSelector(VectorSelector),
    MatrixSelector(MatrixSelector),
    AggregateExpr(AggregateExpr),
    BinaryExpr(BinaryExpr),
    UnaryExpr(UnaryExpr),
    ParenExpr(ParenExpr),
    SubqueryExpr(SubqueryExpr),
    Call(Call),
    StepInvariantExpr(StepInvariantExpr),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NumberLiteral {
    pub value: f64,
    pub pos: Position,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StringLiteral {
    pub value: String,
    pub pos: Position,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VectorSelector {
    pub name: Option<String>,
    pub label_matchers: Vec<LabelMatcher>,
    pub offset: Option<Timestamp>,
    pub pos: Position,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatrixSelector {
    pub name: Option<String>,
    pub label_matchers: Vec<LabelMatcher>,
    pub range: Timestamp,
    pub offset: Option<Timestamp>,
    pub pos: Position,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AggregateExpr {
    pub op: AggregateOp,
    pub expr: Box<Expr>,
    pub param: Option<Box<Expr>>,
    pub grouping: Vec<String>,
    pub without: bool,
    pub pos: Position,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Copy)]
pub enum AggregateOp {
    Sum,
    Min,
    Max,
    Avg,
    Group,
    Stddev,
    Stdvar,
    Count,
    CountValues,
    Bottomk,
    Topk,
    Quantile,
}

impl AggregateOp {
    pub fn as_str(&self) -> &'static str {
        match self {
            AggregateOp::Sum => "sum",
            AggregateOp::Min => "min",
            AggregateOp::Max => "max",
            AggregateOp::Avg => "avg",
            AggregateOp::Group => "group",
            AggregateOp::Stddev => "stddev",
            AggregateOp::Stdvar => "stdvar",
            AggregateOp::Count => "count",
            AggregateOp::CountValues => "count_values",
            AggregateOp::Bottomk => "bottomk",
            AggregateOp::Topk => "topk",
            AggregateOp::Quantile => "quantile",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BinaryExpr {
    pub op: BinaryOp,
    pub lhs: Box<Expr>,
    pub rhs: Box<Expr>,
    pub matching: Option<VectorMatching>,
    pub return_bool: bool,
    pub pos: Position,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Copy)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Eq,
    Neq,
    Gt,
    Lt,
    Gte,
    Lte,
    And,
    Or,
    Unless,
}

impl BinaryOp {
    pub fn as_str(&self) -> &'static str {
        match self {
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Mod => "%",
            BinaryOp::Pow => "^",
            BinaryOp::Eq => "==",
            BinaryOp::Neq => "!=",
            BinaryOp::Gt => ">",
            BinaryOp::Lt => "<",
            BinaryOp::Gte => ">=",
            BinaryOp::Lte => "<=",
            BinaryOp::And => "and",
            BinaryOp::Or => "or",
            BinaryOp::Unless => "unless",
        }
    }

    pub fn is_comparison(&self) -> bool {
        matches!(
            self,
            BinaryOp::Eq
                | BinaryOp::Neq
                | BinaryOp::Gt
                | BinaryOp::Lt
                | BinaryOp::Gte
                | BinaryOp::Lte
        )
    }

    pub fn is_logical(&self) -> bool {
        matches!(self, BinaryOp::And | BinaryOp::Or | BinaryOp::Unless)
    }

    pub fn is_arithmetic(&self) -> bool {
        matches!(
            self,
            BinaryOp::Add
                | BinaryOp::Sub
                | BinaryOp::Mul
                | BinaryOp::Div
                | BinaryOp::Mod
                | BinaryOp::Pow
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VectorMatching {
    pub labels: Vec<String>,
    pub on: bool,
    pub include: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UnaryExpr {
    pub op: UnaryOp,
    pub expr: Box<Expr>,
    pub pos: Position,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Copy)]
pub enum UnaryOp {
    Pos,
    Neg,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParenExpr {
    pub expr: Box<Expr>,
    pub pos: Position,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SubqueryExpr {
    pub expr: Box<Expr>,
    pub range: Timestamp,
    pub step: Timestamp,
    pub offset: Option<Timestamp>,
    pub pos: Position,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Call {
    pub func: Function,
    pub args: Vec<Expr>,
    pub pos: Position,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Function {
    pub name: String,
    pub arg_types: Vec<ValueType>,
    pub variadic: bool,
    pub return_type: ValueType,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Copy)]
pub enum ValueType {
    None,
    Vector,
    Scalar,
    Matrix,
    String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StepInvariantExpr {
    pub expr: Box<Expr>,
    pub pos: Position,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Copy)]
pub struct Position {
    pub start: usize,
    pub end: usize,
}

impl Position {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

impl std::fmt::Display for Expr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Expr::NumberLiteral(n) => write!(f, "{}", n.value),
            Expr::StringLiteral(s) => write!(f, "\"{}\"", s.value),
            Expr::VectorSelector(v) => {
                let name = v.name.as_deref().unwrap_or("");
                let matchers: Vec<String> = v
                    .label_matchers
                    .iter()
                    .map(|m| match m {
                        LabelMatcher::Equal(k, v) => format!("{}=\"{}\"", k, v),
                        LabelMatcher::NotEqual(k, v) => format!("{}!=\"{}\"", k, v),
                        LabelMatcher::RegexMatch(k, v) => format!("{}=~\"{}\"", k, v),
                        LabelMatcher::RegexNoMatch(k, v) => format!("{}!~\"{}\"", k, v),
                    })
                    .collect();
                let matchers_str = matchers.join(", ");
                let offset_str = if let Some(off) = v.offset {
                    format!(" offset {}", format_duration(off))
                } else {
                    String::new()
                };
                write!(f, "{}{{{}}}{}", name, matchers_str, offset_str)
            }
            Expr::MatrixSelector(m) => {
                let name = m.name.as_deref().unwrap_or("");
                let matchers: Vec<String> = m
                    .label_matchers
                    .iter()
                    .map(|m| match m {
                        LabelMatcher::Equal(k, v) => format!("{}=\"{}\"", k, v),
                        LabelMatcher::NotEqual(k, v) => format!("{}!=\"{}\"", k, v),
                        LabelMatcher::RegexMatch(k, v) => format!("{}=~\"{}\"", k, v),
                        LabelMatcher::RegexNoMatch(k, v) => format!("{}!~\"{}\"", k, v),
                    })
                    .collect();
                let matchers_str = matchers.join(", ");
                let offset_str = if let Some(off) = m.offset {
                    format!(" offset {}", format_duration(off))
                } else {
                    String::new()
                };
                write!(
                    f,
                    "{}{{{}}}[{}]{}",
                    name,
                    matchers_str,
                    format_duration(m.range),
                    offset_str
                )
            }
            Expr::AggregateExpr(a) => {
                let group_str = if a.without {
                    format!("without({})", a.grouping.join(", "))
                } else if !a.grouping.is_empty() {
                    format!("by({})", a.grouping.join(", "))
                } else {
                    String::new()
                };
                write!(f, "{} {} {}", a.op.as_str(), group_str, a.expr)
            }
            Expr::BinaryExpr(b) => {
                write!(f, "{} {} {}", b.lhs, b.op.as_str(), b.rhs)
            }
            Expr::UnaryExpr(u) => {
                let op = match u.op {
                    UnaryOp::Pos => "+",
                    UnaryOp::Neg => "-",
                };
                write!(f, "{}{}", op, u.expr)
            }
            Expr::ParenExpr(p) => write!(f, "({})", p.expr),
            Expr::SubqueryExpr(s) => {
                let offset_str = if let Some(off) = s.offset {
                    format!(" offset {}", format_duration(off))
                } else {
                    String::new()
                };
                write!(
                    f,
                    "{}[{}:{}]{}",
                    s.expr,
                    format_duration(s.range),
                    format_duration(s.step),
                    offset_str
                )
            }
            Expr::Call(c) => {
                let args: Vec<String> = c.args.iter().map(|a| a.to_string()).collect();
                write!(f, "{}({})", c.func.name, args.join(", "))
            }
            Expr::StepInvariantExpr(s) => write!(f, "{}", s.expr),
        }
    }
}

fn format_duration(duration: Timestamp) -> String {
    let seconds = duration / 1_000_000_000;
    if seconds < 60 {
        format!("{}s", seconds)
    } else if seconds < 3600 {
        format!("{}m", seconds / 60)
    } else if seconds < 86400 {
        format!("{}h", seconds / 3600)
    } else {
        format!("{}d", seconds / 86400)
    }
}

pub fn get_function(name: &str) -> Option<Function> {
    FUNCTIONS.get().and_then(|funcs| funcs.get(name).cloned())
}

use std::collections::HashMap;
use std::sync::OnceLock;

static FUNCTIONS: OnceLock<HashMap<String, Function>> = OnceLock::new();

pub fn init_functions() {
    FUNCTIONS.get_or_init(|| {
        let mut map = HashMap::new();
        let funcs = vec![
            ("abs", vec![ValueType::Vector], false, ValueType::Vector),
            ("absent", vec![ValueType::Vector], false, ValueType::Vector),
            ("absent_over_time", vec![ValueType::Matrix], false, ValueType::Vector),
            ("avg_over_time", vec![ValueType::Matrix], false, ValueType::Vector),
            ("ceil", vec![ValueType::Vector], false, ValueType::Vector),
            ("changes", vec![ValueType::Matrix], false, ValueType::Vector),
            ("clamp", vec![ValueType::Vector, ValueType::Scalar, ValueType::Scalar], false, ValueType::Vector),
            ("clamp_max", vec![ValueType::Vector, ValueType::Scalar], false, ValueType::Vector),
            ("clamp_min", vec![ValueType::Vector, ValueType::Scalar], false, ValueType::Vector),
            ("count_over_time", vec![ValueType::Matrix], false, ValueType::Vector),
            ("delta", vec![ValueType::Matrix], false, ValueType::Vector),
            ("deriv", vec![ValueType::Matrix], false, ValueType::Vector),
            ("exp", vec![ValueType::Vector], false, ValueType::Vector),
            ("floor", vec![ValueType::Vector], false, ValueType::Vector),
            ("histogram_quantile", vec![ValueType::Scalar, ValueType::Vector], false, ValueType::Vector),
            ("holt_winters", vec![ValueType::Matrix, ValueType::Scalar, ValueType::Scalar], false, ValueType::Vector),
            ("idelta", vec![ValueType::Matrix], false, ValueType::Vector),
            ("increase", vec![ValueType::Matrix], false, ValueType::Vector),
            ("irate", vec![ValueType::Matrix], false, ValueType::Vector),
            ("label_join", vec![ValueType::Vector, ValueType::String, ValueType::String, ValueType::String], true, ValueType::Vector),
            ("label_replace", vec![ValueType::Vector, ValueType::String, ValueType::String, ValueType::String, ValueType::String], false, ValueType::Vector),
            ("ln", vec![ValueType::Vector], false, ValueType::Vector),
            ("log10", vec![ValueType::Vector], false, ValueType::Vector),
            ("log2", vec![ValueType::Vector], false, ValueType::Vector),
            ("max_over_time", vec![ValueType::Matrix], false, ValueType::Vector),
            ("min_over_time", vec![ValueType::Matrix], false, ValueType::Vector),
            ("predict_linear", vec![ValueType::Matrix, ValueType::Scalar], false, ValueType::Vector),
            ("quantile_over_time", vec![ValueType::Scalar, ValueType::Matrix], false, ValueType::Vector),
            ("rate", vec![ValueType::Matrix], false, ValueType::Vector),
            ("resets", vec![ValueType::Matrix], false, ValueType::Vector),
            ("round", vec![ValueType::Vector, ValueType::Scalar], true, ValueType::Vector),
            ("scalar", vec![ValueType::Vector], false, ValueType::Scalar),
            ("sgn", vec![ValueType::Vector], false, ValueType::Vector),
            ("sort", vec![ValueType::Vector], false, ValueType::Vector),
            ("sort_desc", vec![ValueType::Vector], false, ValueType::Vector),
            ("sqrt", vec![ValueType::Vector], false, ValueType::Vector),
            ("stddev_over_time", vec![ValueType::Matrix], false, ValueType::Vector),
            ("stdvar_over_time", vec![ValueType::Matrix], false, ValueType::Vector),
            ("sum_over_time", vec![ValueType::Matrix], false, ValueType::Vector),
            ("time", vec![], false, ValueType::Scalar),
            ("timestamp", vec![ValueType::Vector], false, ValueType::Vector),
            ("vector", vec![ValueType::Scalar], false, ValueType::Vector),
            ("year", vec![ValueType::Vector], true, ValueType::Vector),
            ("month", vec![ValueType::Vector], true, ValueType::Vector),
            ("day_of_month", vec![ValueType::Vector], true, ValueType::Vector),
            ("day_of_week", vec![ValueType::Vector], true, ValueType::Vector),
            ("hour", vec![ValueType::Vector], true, ValueType::Vector),
            ("minute", vec![ValueType::Vector], true, ValueType::Vector),
            ("second", vec![ValueType::Vector], true, ValueType::Vector),
            ("days_in_month", vec![ValueType::Vector], true, ValueType::Vector),
        ];

        for (name, arg_types, variadic, return_type) in funcs {
            map.insert(
                name.to_string(),
                Function {
                    name: name.to_string(),
                    arg_types,
                    variadic,
                    return_type,
                },
            );
        }
        map
    });
}
