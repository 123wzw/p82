use std::sync::Arc;

use arrow::array::{
    Array, ArrayRef, BooleanArray, BooleanBuilder, Float64Array, Float64Builder, Int64Array,
    Int64Builder,
};
use arrow::compute::{filter, take};
use arrow::datatypes::{DataType, Schema};
use arrow::record_batch::RecordBatch;

use common::Result;

use crate::plan::{BinaryOp, Expression, LiteralValue};

#[derive(Debug, Clone, Copy)]
pub enum BinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Power,
}

pub trait Operator: Send + Sync {
    fn execute(&self, batch: &RecordBatch) -> Result<RecordBatch>;
}

pub struct FilterOperator {
    predicate: PredicateEvaluator,
}

impl FilterOperator {
    pub fn new(predicate: PredicateEvaluator) -> Self {
        Self { predicate }
    }
}

impl Operator for FilterOperator {
    fn execute(&self, batch: &RecordBatch) -> Result<RecordBatch> {
        let mask = self.predicate.evaluate(batch)?;
        let mask = mask.as_any().downcast_ref::<BooleanArray>().unwrap();

        let columns: Vec<ArrayRef> = batch
            .columns()
            .iter()
            .map(|c| filter(c.as_ref(), mask).unwrap())
            .collect();

        Ok(RecordBatch::try_new(batch.schema(), columns)?)
    }
}

pub struct PredicateEvaluator {
    expr: Expression,
}

impl PredicateEvaluator {
    pub fn new(expr: Expression) -> Self {
        Self { expr }
    }

    pub fn evaluate(&self, batch: &RecordBatch) -> Result<ArrayRef> {
        self.evaluate_expr(&self.expr, batch)
    }

    fn evaluate_expr(&self, expr: &Expression, batch: &RecordBatch) -> Result<ArrayRef> {
        match expr {
            Expression::Column(col) => {
                let array = batch.column(col.index).clone();
                Ok(array)
            }
            Expression::Literal(lit) => Ok(literal_to_array(lit, batch.num_rows())),
            Expression::Binary(bin_expr) => {
                let left = self.evaluate_expr(&bin_expr.left, batch)?;
                let right = self.evaluate_expr(&bin_expr.right, batch)?;
                evaluate_binary(&left, &right, bin_expr.op)
            }
            Expression::Function(func_expr) => {
                let args: Vec<ArrayRef> = func_expr
                    .args
                    .iter()
                    .map(|a| self.evaluate_expr(a, batch))
                    .collect::<Result<Vec<_>>>()?;
                evaluate_function(&func_expr.name, &args)
            }
        }
    }
}

fn literal_to_array(lit: &LiteralValue, num_rows: usize) -> ArrayRef {
    match lit {
        LiteralValue::Int64(v) => {
            let mut builder = Int64Builder::with_capacity(num_rows);
            for _ in 0..num_rows {
                builder.append_value(*v);
            }
            Arc::new(builder.finish())
        }
        LiteralValue::Float64(v) => {
            let mut builder = Float64Builder::with_capacity(num_rows);
            for _ in 0..num_rows {
                builder.append_value(*v);
            }
            Arc::new(builder.finish())
        }
        LiteralValue::Boolean(v) => {
            let mut builder = BooleanBuilder::with_capacity(num_rows);
            for _ in 0..num_rows {
                builder.append_value(*v);
            }
            Arc::new(builder.finish())
        }
        LiteralValue::Utf8(v) => {
            let values: Vec<&str> = (0..num_rows).map(|_| v.as_str()).collect();
            Arc::new(arrow::array::StringArray::from(values))
        }
        LiteralValue::Null => {
            Arc::new(arrow::array::NullArray::new(num_rows))
        }
    }
}

fn evaluate_binary(left: &ArrayRef, right: &ArrayRef, op: BinaryOp) -> Result<ArrayRef> {
    match (left.data_type(), right.data_type()) {
        (DataType::Float64, DataType::Float64) => {
            let left = left.as_any().downcast_ref::<Float64Array>().unwrap();
            let right = right.as_any().downcast_ref::<Float64Array>().unwrap();
            evaluate_float64_binary(left, right, op)
        }
        (DataType::Int64, DataType::Int64) => {
            let left = left.as_any().downcast_ref::<Int64Array>().unwrap();
            let right = right.as_any().downcast_ref::<Int64Array>().unwrap();
            evaluate_int64_binary(left, right, op)
        }
        _ => Err(common::TsdbError::execution_error(format!(
            "Unsupported binary operation on {:?} and {:?}",
            left.data_type(),
            right.data_type()
        ))),
    }
}

fn evaluate_float64_binary(
    left: &Float64Array,
    right: &Float64Array,
    op: BinaryOp,
) -> Result<ArrayRef> {
    let mut builder = BooleanBuilder::with_capacity(left.len());

    for i in 0..left.len() {
        if left.is_null(i) || right.is_null(i) {
            builder.append_null();
            continue;
        }

        let lv = left.value(i);
        let rv = right.value(i);

        let result = match op {
            BinaryOp::Eq => lv == rv,
            BinaryOp::Neq => lv != rv,
            BinaryOp::Lt => lv < rv,
            BinaryOp::Gt => lv > rv,
            BinaryOp::Lte => lv <= rv,
            BinaryOp::Gte => lv >= rv,
            _ => {
                return Err(common::TsdbError::execution_error(
                    "Unsupported comparison operation for float64",
                ))
            }
        };

        builder.append_value(result);
    }

    Ok(Arc::new(builder.finish()))
}

fn evaluate_int64_binary(
    left: &Int64Array,
    right: &Int64Array,
    op: BinaryOp,
) -> Result<ArrayRef> {
    let mut builder = BooleanBuilder::with_capacity(left.len());

    for i in 0..left.len() {
        if left.is_null(i) || right.is_null(i) {
            builder.append_null();
            continue;
        }

        let lv = left.value(i);
        let rv = right.value(i);

        let result = match op {
            BinaryOp::Eq => lv == rv,
            BinaryOp::Neq => lv != rv,
            BinaryOp::Lt => lv < rv,
            BinaryOp::Gt => lv > rv,
            BinaryOp::Lte => lv <= rv,
            BinaryOp::Gte => lv >= rv,
            _ => {
                return Err(common::TsdbError::execution_error(
                    "Unsupported comparison operation for int64",
                ))
            }
        };

        builder.append_value(result);
    }

    Ok(Arc::new(builder.finish()))
}

fn evaluate_function(name: &str, args: &[ArrayRef]) -> Result<ArrayRef> {
    match name {
        "is_null" => {
            let arr = &args[0];
            let mut builder = BooleanBuilder::with_capacity(arr.len());
            for i in 0..arr.len() {
                builder.append_value(arr.is_null(i));
            }
            Ok(Arc::new(builder.finish()))
        }
        "is_not_null" => {
            let arr = &args[0];
            let mut builder = BooleanBuilder::with_capacity(arr.len());
            for i in 0..arr.len() {
                builder.append_value(!arr.is_null(i));
            }
            Ok(Arc::new(builder.finish()))
        }
        _ => Err(common::TsdbError::execution_error(format!(
            "Unsupported function: {}",
            name
        ))),
    }
}

pub struct BinaryOperatorExec {
    pub op: BinaryOperator,
    pub left_schema: Arc<Schema>,
    pub right_schema: Arc<Schema>,
}

impl BinaryOperatorExec {
    pub fn execute(&self, left: &RecordBatch, right: &RecordBatch) -> Result<RecordBatch> {
        let left_values = left.column(1).as_any().downcast_ref::<Float64Array>().unwrap();
        let right_values = right.column(1).as_any().downcast_ref::<Float64Array>().unwrap();

        let mut builder = Float64Builder::with_capacity(left_values.len());

        for i in 0..left_values.len() {
            if left_values.is_null(i) || right_values.is_null(i) {
                builder.append_null();
                continue;
            }

            let lv = left_values.value(i);
            let rv = right_values.value(i);

            let result = match self.op {
                BinaryOperator::Add => lv + rv,
                BinaryOperator::Subtract => lv - rv,
                BinaryOperator::Multiply => lv * rv,
                BinaryOperator::Divide => {
                    if rv == 0.0 {
                        f64::NAN
                    } else {
                        lv / rv
                    }
                }
                BinaryOperator::Modulo => {
                    if rv == 0.0 {
                        f64::NAN
                    } else {
                        lv % rv
                    }
                }
                BinaryOperator::Power => lv.powf(rv),
            };

            builder.append_value(result);
        }

        let timestamps = left.column(0).clone();
        let result_values = Arc::new(builder.finish()) as ArrayRef;

        Ok(RecordBatch::try_new(
            left.schema(),
            vec![timestamps, result_values],
        )?)
    }
}

pub struct ProjectOperator {
    expressions: Vec<Expression>,
}

impl ProjectOperator {
    pub fn new(expressions: Vec<Expression>) -> Self {
        Self { expressions }
    }

    pub fn execute(&self, batch: &RecordBatch) -> Result<RecordBatch> {
        let evaluator = PredicateEvaluator::new(Expression::Literal(LiteralValue::Null));
        let columns: Vec<ArrayRef> = self
            .expressions
            .iter()
            .map(|expr| evaluator.evaluate_expr(expr, batch))
            .collect::<Result<Vec<_>>>()?;

        Ok(RecordBatch::try_new(batch.schema(), columns)?)
    }
}

pub struct SortOperator {
    pub sort_columns: Vec<usize>,
    pub ascending: Vec<bool>,
    pub limit: Option<usize>,
}

impl SortOperator {
    pub fn execute(&self, batch: &RecordBatch) -> Result<RecordBatch> {
        let mut indices: Vec<usize> = (0..batch.num_rows()).collect();

        indices.sort_by(|&a, &b| {
            for (col_idx, &asc) in self.sort_columns.iter().zip(self.ascending.iter()) {
                let col = batch.column(*col_idx);
                let cmp = compare_values(col, a, b);
                if cmp != std::cmp::Ordering::Equal {
                    return if asc { cmp } else { cmp.reverse() };
                }
            }
            std::cmp::Ordering::Equal
        });

        if let Some(limit) = self.limit {
            indices.truncate(limit);
        }

        let indices_array = Int64Array::from(indices.iter().map(|&i| i as i64).collect::<Vec<_>>());

        let columns: Vec<ArrayRef> = batch
            .columns()
            .iter()
            .map(|c| take(c.as_ref(), &indices_array, None).unwrap())
            .collect();

        Ok(RecordBatch::try_new(batch.schema(), columns)?)
    }
}

fn compare_values(col: &ArrayRef, a: usize, b: usize) -> std::cmp::Ordering {
    use std::cmp::Ordering;

    if col.is_null(a) && col.is_null(b) {
        return Ordering::Equal;
    }
    if col.is_null(a) {
        return Ordering::Less;
    }
    if col.is_null(b) {
        return Ordering::Greater;
    }

    match col.data_type() {
        DataType::Int64 => {
            let arr = col.as_any().downcast_ref::<Int64Array>().unwrap();
            arr.value(a).cmp(&arr.value(b))
        }
        DataType::Float64 => {
            let arr = col.as_any().downcast_ref::<Float64Array>().unwrap();
            arr.value(a).partial_cmp(&arr.value(b)).unwrap_or(Ordering::Equal)
        }
        DataType::Utf8 => {
            let arr = col.as_any().downcast_ref::<arrow::array::StringArray>().unwrap();
            arr.value(a).cmp(arr.value(b))
        }
        _ => Ordering::Equal,
    }
}
