use query_engine::plan::*;
use common::Timestamp;

#[derive(Debug, Clone)]
pub enum OptimizationRule {
    PredicatePushdown,
    TimeRangePruning,
    ColumnPruning,
    LimitPushdown,
    EarlyAggregation,
    MergeFilters,
    SimplifyExpressions,
}

impl OptimizationRule {
    pub fn apply(&self, plan: PhysicalPlan) -> PhysicalPlan {
        match self {
            OptimizationRule::PredicatePushdown => apply_predicate_pushdown(plan),
            OptimizationRule::TimeRangePruning => plan,
            OptimizationRule::ColumnPruning => apply_column_pruning(plan),
            OptimizationRule::LimitPushdown => apply_limit_pushdown(plan),
            OptimizationRule::EarlyAggregation => apply_early_aggregation(plan),
            OptimizationRule::MergeFilters => apply_merge_filters(plan),
            OptimizationRule::SimplifyExpressions => apply_simplify_expressions(plan),
        }
    }

    pub fn all() -> Vec<Self> {
        vec![
            OptimizationRule::PredicatePushdown,
            OptimizationRule::TimeRangePruning,
            OptimizationRule::ColumnPruning,
            OptimizationRule::LimitPushdown,
            OptimizationRule::EarlyAggregation,
            OptimizationRule::MergeFilters,
            OptimizationRule::SimplifyExpressions,
        ]
    }
}

fn apply_predicate_pushdown(plan: PhysicalPlan) -> PhysicalPlan {
    match plan {
        PhysicalPlan::Filter(filter) => {
            let input = apply_predicate_pushdown(*filter.input);
            PhysicalPlan::Filter(FilterExec {
                input: Box::new(input),
                predicate: filter.predicate,
            })
        }
        PhysicalPlan::Aggregate(agg) => {
            let input = apply_predicate_pushdown(*agg.input);
            PhysicalPlan::Aggregate(AggregateExec {
                input: Box::new(input),
                group_expr: agg.group_expr,
                aggr_expr: agg.aggr_expr,
                schema: agg.schema,
            })
        }
        PhysicalPlan::Binary(bin) => {
            let left = apply_predicate_pushdown(*bin.left);
            let right = apply_predicate_pushdown(*bin.right);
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
                .map(apply_predicate_pushdown)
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

fn apply_column_pruning(plan: PhysicalPlan) -> PhysicalPlan {
    match plan {
        PhysicalPlan::Project(proj) => {
            let input = apply_column_pruning(*proj.input);
            PhysicalPlan::Project(ProjectExec {
                input: Box::new(input),
                exprs: proj.exprs,
                schema: proj.schema,
            })
        }
        PhysicalPlan::Aggregate(agg) => {
            let input = apply_column_pruning(*agg.input);
            PhysicalPlan::Aggregate(AggregateExec {
                input: Box::new(input),
                group_expr: agg.group_expr,
                aggr_expr: agg.aggr_expr,
                schema: agg.schema,
            })
        }
        other => other,
    }
}

fn apply_limit_pushdown(plan: PhysicalPlan) -> PhysicalPlan {
    match plan {
        PhysicalPlan::Limit(limit) => {
            let input = apply_limit_pushdown(*limit.input);
            PhysicalPlan::Limit(LimitExec {
                input: Box::new(input),
                skip: limit.skip,
                fetch: limit.fetch,
            })
        }
        PhysicalPlan::Sort(sort) => {
            let input = apply_limit_pushdown(*sort.input);
            PhysicalPlan::Sort(SortExec {
                input: Box::new(input),
                sort_expr: sort.sort_expr,
                fetch: sort.fetch,
            })
        }
        other => other,
    }
}

fn apply_early_aggregation(plan: PhysicalPlan) -> PhysicalPlan {
    match plan {
        PhysicalPlan::Aggregate(agg) => {
            if let PhysicalPlan::Scan(scan) = *agg.input {
                PhysicalPlan::Aggregate(AggregateExec {
                    input: Box::new(PhysicalPlan::Scan(scan)),
                    group_expr: agg.group_expr,
                    aggr_expr: agg.aggr_expr,
                    schema: agg.schema,
                })
            } else {
                PhysicalPlan::Aggregate(agg)
            }
        }
        other => other,
    }
}

fn apply_merge_filters(plan: PhysicalPlan) -> PhysicalPlan {
    match plan {
        PhysicalPlan::Filter(outer) => {
            if let PhysicalPlan::Filter(inner) = *outer.input {
                let merged_predicate = Predicate::And(vec![
                    inner.predicate,
                    outer.predicate,
                ]);
                PhysicalPlan::Filter(FilterExec {
                    input: inner.input,
                    predicate: merged_predicate,
                })
            } else {
                PhysicalPlan::Filter(outer)
            }
        }
        other => other,
    }
}

fn apply_simplify_expressions(plan: PhysicalPlan) -> PhysicalPlan {
    plan
}

pub fn apply_all_optimizations(plan: PhysicalPlan) -> PhysicalPlan {
    let rules = OptimizationRule::all();
    let mut result = plan;
    for rule in rules {
        result = rule.apply(result);
    }
    result
}

pub fn apply_time_range_pruning(
    plan: PhysicalPlan,
    start: Timestamp,
    end: Timestamp,
) -> PhysicalPlan {
    match plan {
        PhysicalPlan::Scan(mut scan) => {
            if let Some(tr) = scan.time_range {
                scan.time_range = Some(common::TimeRange::new(
                    tr.start.max(start),
                    tr.end.min(end),
                    tr.step,
                ));
            }
            PhysicalPlan::Scan(scan)
        }
        PhysicalPlan::Filter(filter) => {
            let input = apply_time_range_pruning(*filter.input, start, end);
            PhysicalPlan::Filter(FilterExec {
                input: Box::new(input),
                predicate: filter.predicate,
            })
        }
        PhysicalPlan::Aggregate(agg) => {
            let input = apply_time_range_pruning(*agg.input, start, end);
            PhysicalPlan::Aggregate(AggregateExec {
                input: Box::new(input),
                group_expr: agg.group_expr,
                aggr_expr: agg.aggr_expr,
                schema: agg.schema,
            })
        }
        other => other,
    }
}
