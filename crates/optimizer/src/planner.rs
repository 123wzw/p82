use std::sync::Arc;

use arrow::datatypes::{DataType, Field, Schema};

use common::{LabelMatcher, TimeRange, Timestamp};
use promql_parser::{Expr, AggregateOp, BinaryOp};

use query_engine::plan::*;

#[derive(Debug, Clone)]
pub struct QueryPlanner {
    pub enable_predicate_pushdown: bool,
    pub enable_time_range_pruning: bool,
    pub enable_column_pruning: bool,
    pub enable_early_aggregation: bool,
}

impl Default for QueryPlanner {
    fn default() -> Self {
        Self {
            enable_predicate_pushdown: true,
            enable_time_range_pruning: true,
            enable_column_pruning: true,
            enable_early_aggregation: true,
        }
    }
}

impl QueryPlanner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn plan(
        &self,
        expr: &Expr,
        time_range: TimeRange,
    ) -> PhysicalPlan {
        let plan = self.plan_expr(expr, time_range);

        if self.enable_predicate_pushdown {
            self.apply_predicate_pushdown(plan)
        } else {
            plan
        }
    }

    fn plan_expr(&self, expr: &Expr, time_range: TimeRange) -> PhysicalPlan {
        match expr {
            Expr::NumberLiteral(n) => self.plan_number(n.value, time_range),
            Expr::StringLiteral(s) => self.plan_string(&s.value, time_range),
            Expr::VectorSelector(vs) => self.plan_vector_selector(vs, time_range),
            Expr::MatrixSelector(ms) => self.plan_matrix_selector(ms, time_range),
            Expr::AggregateExpr(agg) => self.plan_aggregate(agg, time_range),
            Expr::BinaryExpr(bin) => self.plan_binary(bin, time_range),
            Expr::UnaryExpr(un) => self.plan_expr(&un.expr, time_range),
            Expr::ParenExpr(paren) => self.plan_expr(&paren.expr, time_range),
            Expr::SubqueryExpr(subq) => self.plan_subquery(subq, time_range),
            Expr::Call(call) => self.plan_function(call, time_range),
            Expr::StepInvariantExpr(si) => self.plan_expr(&si.expr, time_range),
        }
    }

    fn default_schema() -> Arc<Schema> {
        Arc::new(Schema::new(vec![
            Field::new("timestamp", DataType::Int64, false),
            Field::new("value", DataType::Float64, false),
        ]))
    }

    fn plan_number(&self, value: f64, time_range: TimeRange) -> PhysicalPlan {
        PhysicalPlan::Scan(ScanExec {
            table_name: "literal".to_string(),
            label_matchers: vec![],
            time_range: Some(time_range),
            schema: Self::default_schema(),
        })
    }

    fn plan_string(&self, _value: &str, time_range: TimeRange) -> PhysicalPlan {
        PhysicalPlan::Scan(ScanExec {
            table_name: "literal".to_string(),
            label_matchers: vec![],
            time_range: Some(time_range),
            schema: Self::default_schema(),
        })
    }

    fn plan_vector_selector(
        &self,
        vs: &promql_parser::VectorSelector,
        time_range: TimeRange,
    ) -> PhysicalPlan {
        let mut matchers = vs.label_matchers.clone();
        if let Some(name) = &vs.name {
            matchers.push(LabelMatcher::Equal(
                "__name__".to_string(),
                name.clone(),
            ));
        }

        PhysicalPlan::Scan(ScanExec {
            table_name: "metrics".to_string(),
            label_matchers: matchers,
            time_range: Some(time_range),
            schema: Self::default_schema(),
        })
    }

    fn plan_matrix_selector(
        &self,
        ms: &promql_parser::MatrixSelector,
        time_range: TimeRange,
    ) -> PhysicalPlan {
        let mut matchers = ms.label_matchers.clone();
        if let Some(name) = &ms.name {
            matchers.push(LabelMatcher::Equal(
                "__name__".to_string(),
                name.clone(),
            ));
        }

        let effective_start = time_range.start - ms.range;

        PhysicalPlan::Scan(ScanExec {
            table_name: "metrics".to_string(),
            label_matchers: matchers,
            time_range: Some(TimeRange::new(effective_start, time_range.end, time_range.step)),
            schema: Self::default_schema(),
        })
    }

    fn plan_aggregate(
        &self,
        agg: &promql_parser::AggregateExpr,
        time_range: TimeRange,
    ) -> PhysicalPlan {
        let input = self.plan_expr(&agg.expr, time_range);

        let agg_func = match agg.op {
            AggregateOp::Sum => AggregateFunction::Sum,
            AggregateOp::Min => AggregateFunction::Min,
            AggregateOp::Max => AggregateFunction::Max,
            AggregateOp::Avg => AggregateFunction::Avg,
            AggregateOp::Count => AggregateFunction::Count,
            AggregateOp::Stddev => AggregateFunction::Stddev,
            AggregateOp::Stdvar => AggregateFunction::Stdvar,
            _ => AggregateFunction::Sum,
        };

        let aggr_expr = vec![(
            agg_func,
            Expression::Column(ColumnRef {
                name: "value".to_string(),
                index: 1,
            }),
        )];

        let group_expr = agg
            .grouping
            .iter()
            .map(|name| {
                Expression::Column(ColumnRef {
                    name: name.clone(),
                    index: 0,
                })
            })
            .collect();

        PhysicalPlan::Aggregate(AggregateExec {
            input: Box::new(input),
            group_expr,
            aggr_expr,
            schema: Self::default_schema(),
        })
    }

    fn plan_binary(
        &self,
        bin: &promql_parser::BinaryExpr,
        time_range: TimeRange,
    ) -> PhysicalPlan {
        let left = self.plan_expr(&bin.lhs, time_range);
        let right = self.plan_expr(&bin.rhs, time_range);

        let op = match bin.op {
            BinaryOp::Add => query_engine::plan::BinaryOp::Add,
            BinaryOp::Sub => query_engine::plan::BinaryOp::Sub,
            BinaryOp::Mul => query_engine::plan::BinaryOp::Mul,
            BinaryOp::Div => query_engine::plan::BinaryOp::Div,
            BinaryOp::Mod => query_engine::plan::BinaryOp::Mod,
            BinaryOp::Pow => query_engine::plan::BinaryOp::Pow,
            BinaryOp::Eq => query_engine::plan::BinaryOp::Eq,
            BinaryOp::Neq => query_engine::plan::BinaryOp::Neq,
            BinaryOp::Gt => query_engine::plan::BinaryOp::Gt,
            BinaryOp::Lt => query_engine::plan::BinaryOp::Lt,
            BinaryOp::Gte => query_engine::plan::BinaryOp::Gte,
            BinaryOp::Lte => query_engine::plan::BinaryOp::Lte,
            BinaryOp::And => query_engine::plan::BinaryOp::And,
            BinaryOp::Or => query_engine::plan::BinaryOp::Or,
            _ => query_engine::plan::BinaryOp::Add,
        };

        PhysicalPlan::Binary(BinaryExec {
            left: Box::new(left),
            right: Box::new(right),
            op,
            schema: Self::default_schema(),
        })
    }

    fn plan_unary(
        &self,
        un: &promql_parser::UnaryExpr,
        time_range: TimeRange,
    ) -> PhysicalPlan {
        self.plan_expr(&un.expr, time_range)
    }

    fn plan_subquery(
        &self,
        subq: &promql_parser::SubqueryExpr,
        time_range: TimeRange,
    ) -> PhysicalPlan {
        let effective_start = time_range.start - subq.range;
        let effective_time_range = TimeRange::new(
            effective_start,
            time_range.end,
            subq.step,
        );
        self.plan_expr(&subq.expr, effective_time_range)
    }

    fn plan_function(
        &self,
        call: &promql_parser::Call,
        time_range: TimeRange,
    ) -> PhysicalPlan {
        let inputs: Vec<PhysicalPlan> = call
            .args
            .iter()
            .map(|arg| self.plan_expr(arg, time_range))
            .collect();

        PhysicalPlan::Function(FunctionExec {
            function: call.func.name.clone(),
            input: inputs,
            schema: Self::default_schema(),
        })
    }

    fn apply_predicate_pushdown(&self, plan: PhysicalPlan) -> PhysicalPlan {
        match plan {
            PhysicalPlan::Scan(scan) => PhysicalPlan::Scan(scan),
            PhysicalPlan::Filter(filter) => {
                let input = self.apply_predicate_pushdown(*filter.input);
                match input {
                    PhysicalPlan::Scan(mut scan) => {
                        let (pushed_matchers, remaining_predicate) =
                            self.extract_label_matchers(&filter.predicate);
                        scan.label_matchers.extend(pushed_matchers);
                        if let Some(remaining) = remaining_predicate {
                            PhysicalPlan::Filter(FilterExec {
                                input: Box::new(PhysicalPlan::Scan(scan)),
                                predicate: remaining,
                            })
                        } else {
                            PhysicalPlan::Scan(scan)
                        }
                    }
                    other => PhysicalPlan::Filter(FilterExec {
                        input: Box::new(other),
                        predicate: filter.predicate,
                    }),
                }
            }
            PhysicalPlan::Aggregate(agg) => {
                let input = self.apply_predicate_pushdown(*agg.input);
                PhysicalPlan::Aggregate(AggregateExec {
                    input: Box::new(input),
                    group_expr: agg.group_expr,
                    aggr_expr: agg.aggr_expr,
                    schema: agg.schema,
                })
            }
            PhysicalPlan::Binary(bin) => {
                let left = self.apply_predicate_pushdown(*bin.left);
                let right = self.apply_predicate_pushdown(*bin.right);
                PhysicalPlan::Binary(BinaryExec {
                    left: Box::new(left),
                    right: Box::new(right),
                    op: bin.op,
                    schema: bin.schema,
                })
            }
            PhysicalPlan::Function(func) => {
                let inputs = func
                    .input
                    .into_iter()
                    .map(|input| self.apply_predicate_pushdown(input))
                    .collect();
                PhysicalPlan::Function(FunctionExec {
                    function: func.function,
                    input: inputs,
                    schema: func.schema,
                })
            }
            other => other,
        }
    }

    fn extract_label_matchers(
        &self,
        pred: &Predicate,
    ) -> (Vec<LabelMatcher>, Option<Predicate>) {
        let mut matchers = Vec::new();
        let mut remaining = Vec::new();

        self.collect_label_matchers(pred, &mut matchers, &mut remaining);

        let remaining_predicate = if remaining.is_empty() {
            None
        } else if remaining.len() == 1 {
            Some(remaining.pop().unwrap())
        } else {
            Some(Predicate::And(remaining))
        };

        (matchers, remaining_predicate)
    }

    fn collect_label_matchers(
        &self,
        pred: &Predicate,
        matchers: &mut Vec<LabelMatcher>,
        remaining: &mut Vec<Predicate>,
    ) {
        match pred {
            Predicate::And(children) => {
                for child in children {
                    self.collect_label_matchers(child, matchers, remaining);
                }
            }
            Predicate::Binary(bp) => {
                if let Some(matcher) = self.try_as_label_matcher(bp) {
                    matchers.push(matcher);
                } else {
                    remaining.push(pred.clone());
                }
            }
            _ => remaining.push(pred.clone()),
        }
    }

    fn try_as_label_matcher(&self, bp: &BinaryPredicate) -> Option<LabelMatcher> {
        let label_name = match &bp.left {
            Expression::Column(col) if col.name != "value" && col.name != "timestamp" => {
                &col.name
            }
            _ => return None,
        };

        let literal_value = match &bp.right {
            Expression::Literal(LiteralValue::Utf8(s)) => s.clone(),
            _ => return None,
        };

        use query_engine::plan::BinaryOp as BOp;
        match bp.op {
            BOp::Eq => Some(LabelMatcher::Equal(label_name.clone(), literal_value)),
            BOp::Neq => Some(LabelMatcher::NotEqual(label_name.clone(), literal_value)),
            BOp::Like => Some(LabelMatcher::RegexMatch(label_name.clone(), literal_value)),
            BOp::NotLike => Some(LabelMatcher::RegexNoMatch(label_name.clone(), literal_value)),
            _ => None,
        }
    }

    pub fn apply_time_range_pruning(
        &self,
        plan: PhysicalPlan,
        start: Timestamp,
        end: Timestamp,
    ) -> PhysicalPlan {
        match plan {
            PhysicalPlan::Scan(mut scan) => {
                if let Some(tr) = scan.time_range {
                    scan.time_range = Some(TimeRange::new(
                        tr.start.max(start),
                        tr.end.min(end),
                        tr.step,
                    ));
                }
                PhysicalPlan::Scan(scan)
            }
            PhysicalPlan::Filter(filter) => {
                let input = self.apply_time_range_pruning(*filter.input, start, end);
                PhysicalPlan::Filter(FilterExec {
                    input: Box::new(input),
                    predicate: filter.predicate,
                })
            }
            PhysicalPlan::Aggregate(agg) => {
                let input = self.apply_time_range_pruning(*agg.input, start, end);
                PhysicalPlan::Aggregate(AggregateExec {
                    input: Box::new(input),
                    group_expr: agg.group_expr,
                    aggr_expr: agg.aggr_expr,
                    schema: agg.schema,
                })
            }
            PhysicalPlan::Binary(bin) => {
                let left = self.apply_time_range_pruning(*bin.left, start, end);
                let right = self.apply_time_range_pruning(*bin.right, start, end);
                PhysicalPlan::Binary(BinaryExec {
                    left: Box::new(left),
                    right: Box::new(right),
                    op: bin.op,
                    schema: bin.schema,
                })
            }
            other => other,
        }
    }

    pub fn estimate_cost(&self, plan: &PhysicalPlan) -> f64 {
        match plan {
            PhysicalPlan::Scan(scan) => {
                let base_cost = 1.0;
                let time_range_cost = scan
                    .time_range
                    .as_ref()
                    .map(|tr| {
                        let duration = (tr.end - tr.start) as f64 / 1e9;
                        duration / 3600.0
                    })
                    .unwrap_or(1.0);
                base_cost * time_range_cost
            }
            PhysicalPlan::Filter(filter) => {
                self.estimate_cost(&filter.input) * 0.5
            }
            PhysicalPlan::Aggregate(agg) => {
                self.estimate_cost(&agg.input) * 0.3
            }
            PhysicalPlan::Binary(bin) => {
                self.estimate_cost(&bin.left) + self.estimate_cost(&bin.right)
            }
            PhysicalPlan::Function(func) => {
                func.input
                    .iter()
                    .map(|input| self.estimate_cost(input))
                    .sum::<f64>()
                    * 1.2
            }
            _ => 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use promql_parser;

    #[test]
    fn test_plan_simple_query() {
        let planner = QueryPlanner::new();
        let expr = promql_parser::parse("http_requests_total").unwrap();
        let time_range = TimeRange::new(0, 3600 * 1_000_000_000, 60 * 1_000_000_000);

        let plan = planner.plan(&expr, time_range);
        assert!(matches!(plan, PhysicalPlan::Scan(_)));
    }

    #[test]
    fn test_plan_binary_query() {
        let planner = QueryPlanner::new();
        let expr = promql_parser::parse("http_requests_total + http_errors_total").unwrap();
        let time_range = TimeRange::new(0, 3600 * 1_000_000_000, 60 * 1_000_000_000);

        let plan = planner.plan(&expr, time_range);
        assert!(matches!(plan, PhysicalPlan::Binary(_)));
    }

    #[test]
    fn test_plan_aggregate_query() {
        let planner = QueryPlanner::new();
        let expr = promql_parser::parse("sum by (job) (http_requests_total)").unwrap();
        let time_range = TimeRange::new(0, 3600 * 1_000_000_000, 60 * 1_000_000_000);

        let plan = planner.plan(&expr, time_range);
        assert!(matches!(plan, PhysicalPlan::Aggregate(_)));
    }
}
