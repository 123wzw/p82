use std::sync::Arc;

use arrow::datatypes::SchemaRef;

use common::{LabelMatcher, TimeRange};

#[derive(Debug, Clone)]
pub enum PhysicalPlan {
    Scan(ScanExec),
    Filter(FilterExec),
    Aggregate(AggregateExec),
    Binary(BinaryExec),
    Function(FunctionExec),
    Union(UnionExec),
    Project(ProjectExec),
    Sort(SortExec),
    Limit(LimitExec),
}

impl PhysicalPlan {
    pub fn schema(&self) -> SchemaRef {
        match self {
            PhysicalPlan::Scan(s) => s.schema.clone(),
            PhysicalPlan::Filter(f) => f.input.schema(),
            PhysicalPlan::Aggregate(a) => a.schema.clone(),
            PhysicalPlan::Binary(b) => b.schema.clone(),
            PhysicalPlan::Function(f) => f.schema.clone(),
            PhysicalPlan::Union(u) => u.schema.clone(),
            PhysicalPlan::Project(p) => p.schema.clone(),
            PhysicalPlan::Sort(s) => s.input.schema(),
            PhysicalPlan::Limit(l) => l.input.schema(),
        }
    }

    pub fn children(&self) -> Vec<&PhysicalPlan> {
        match self {
            PhysicalPlan::Scan(_) => vec![],
            PhysicalPlan::Filter(f) => vec![&f.input],
            PhysicalPlan::Aggregate(a) => vec![&a.input],
            PhysicalPlan::Binary(b) => vec![&b.left, &b.right],
            PhysicalPlan::Function(f) => f.input.iter().collect(),
            PhysicalPlan::Union(u) => u.inputs.iter().collect(),
            PhysicalPlan::Project(p) => vec![&p.input],
            PhysicalPlan::Sort(s) => vec![&s.input],
            PhysicalPlan::Limit(l) => vec![&l.input],
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScanExec {
    pub table_name: String,
    pub label_matchers: Vec<LabelMatcher>,
    pub time_range: Option<TimeRange>,
    pub schema: SchemaRef,
}

#[derive(Debug, Clone)]
pub struct FilterExec {
    pub input: Box<PhysicalPlan>,
    pub predicate: Predicate,
}

#[derive(Debug, Clone)]
pub enum Predicate {
    And(Vec<Predicate>),
    Or(Vec<Predicate>),
    Not(Box<Predicate>),
    Binary(BinaryPredicate),
    IsNull(ColumnRef),
    IsNotNull(ColumnRef),
}

#[derive(Debug, Clone)]
pub struct BinaryPredicate {
    pub op: BinaryOp,
    pub left: Expression,
    pub right: Expression,
}

#[derive(Debug, Clone, PartialEq, Copy)]
pub enum BinaryOp {
    Add,
    Sub,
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
    And,
    Or,
    Like,
    NotLike,
}

#[derive(Debug, Clone)]
pub enum Expression {
    Column(ColumnRef),
    Literal(LiteralValue),
    Binary(BinaryExpression),
    Function(FunctionExpression),
}

#[derive(Debug, Clone)]
pub struct ColumnRef {
    pub name: String,
    pub index: usize,
}

#[derive(Debug, Clone)]
pub enum LiteralValue {
    Int64(i64),
    Float64(f64),
    Utf8(String),
    Boolean(bool),
    Null,
}

#[derive(Debug, Clone)]
pub struct BinaryExpression {
    pub op: BinaryOp,
    pub left: Box<Expression>,
    pub right: Box<Expression>,
}

#[derive(Debug, Clone)]
pub struct FunctionExpression {
    pub name: String,
    pub args: Vec<Expression>,
}

#[derive(Debug, Clone, PartialEq, Copy)]
pub enum AggregateFunction {
    Sum,
    Avg,
    Count,
    Min,
    Max,
    Stddev,
    Stdvar,
    Quantile(f64),
}

#[derive(Debug, Clone)]
pub struct AggregateExec {
    pub input: Box<PhysicalPlan>,
    pub group_expr: Vec<Expression>,
    pub aggr_expr: Vec<(AggregateFunction, Expression)>,
    pub schema: SchemaRef,
}

#[derive(Debug, Clone)]
pub struct BinaryExec {
    pub left: Box<PhysicalPlan>,
    pub right: Box<PhysicalPlan>,
    pub op: BinaryOp,
    pub schema: SchemaRef,
}

#[derive(Debug, Clone)]
pub struct FunctionExec {
    pub function: String,
    pub input: Vec<PhysicalPlan>,
    pub schema: SchemaRef,
}

#[derive(Debug, Clone)]
pub struct UnionExec {
    pub inputs: Vec<PhysicalPlan>,
    pub schema: SchemaRef,
}

#[derive(Debug, Clone)]
pub struct ProjectExec {
    pub input: Box<PhysicalPlan>,
    pub exprs: Vec<Expression>,
    pub schema: SchemaRef,
}

#[derive(Debug, Clone)]
pub struct SortExec {
    pub input: Box<PhysicalPlan>,
    pub sort_expr: Vec<SortExpression>,
    pub fetch: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct SortExpression {
    pub expr: Expression,
    pub asc: bool,
    pub nulls_first: bool,
}

#[derive(Debug, Clone)]
pub struct LimitExec {
    pub input: Box<PhysicalPlan>,
    pub skip: usize,
    pub fetch: Option<usize>,
}
