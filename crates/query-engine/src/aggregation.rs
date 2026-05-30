use std::any::Any;
use std::sync::Arc;

use arrow::array::{
    Array, ArrayRef, Float64Array, Float64Builder, Int64Array,
};
use arrow::datatypes::{DataType, Field, Schema, SchemaRef};
use arrow::record_batch::RecordBatch;

use common::Result;

use crate::plan::AggregateFunction;

#[derive(Debug, Clone)]
pub struct AggregateExpression {
    pub name: String,
    pub fun: AggregateFunction,
}

pub struct HashAggregateExecutor {
    group_expr: Vec<usize>,
    aggr_expr: Vec<AggregateExpression>,
    groups: Vec<GroupState>,
    schema: SchemaRef,
}

struct GroupState {
    key: u64,
    aggregators: Vec<Box<dyn Aggregator>>,
}

impl HashAggregateExecutor {
    pub fn new(
        group_expr: Vec<usize>,
        aggr_expr: Vec<AggregateExpression>,
        schema: SchemaRef,
    ) -> Self {
        Self {
            group_expr,
            aggr_expr,
            groups: Vec::new(),
            schema,
        }
    }

    pub fn execute(&mut self, batches: Vec<RecordBatch>) -> Result<RecordBatch> {
        for batch in &batches {
            self.process_batch(batch)?;
        }
        self.build_result()
    }

    fn process_batch(&mut self, batch: &RecordBatch) -> Result<()> {
        let num_rows = batch.num_rows();

        for row in 0..num_rows {
            let group_key = self.compute_group_key(batch, row);

            let group_idx = self
                .groups
                .iter()
                .position(|g| g.key == group_key)
                .unwrap_or_else(|| {
                    let aggregators = self
                        .aggr_expr
                        .iter()
                        .map(|expr| create_aggregator(&expr.fun))
                        .collect();
                    self.groups.push(GroupState {
                        key: group_key,
                        aggregators,
                    });
                    self.groups.len() - 1
                });

            let group = &mut self.groups[group_idx];

            for (i, agg) in group.aggregators.iter_mut().enumerate() {
                let value_col = batch.column(self.group_expr.len() + i);
                agg.accumulate(value_col, row);
            }
        }
        Ok(())
    }

    fn compute_group_key(&self, batch: &RecordBatch, row: usize) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();

        for &col_idx in &self.group_expr {
            let col = batch.column(col_idx);
            match col.data_type() {
                DataType::Int64 => {
                    let arr = col.as_any().downcast_ref::<Int64Array>().unwrap();
                    if !arr.is_null(row) {
                        arr.value(row).hash(&mut hasher);
                    }
                }
                DataType::Float64 => {
                    let arr = col.as_any().downcast_ref::<Float64Array>().unwrap();
                    if !arr.is_null(row) {
                        let v = arr.value(row).to_bits();
                        v.hash(&mut hasher);
                    }
                }
                _ => {}
            }
        }

        hasher.finish()
    }

    fn build_result(&mut self) -> Result<RecordBatch> {
        let fields: Vec<Field> = self
            .aggr_expr
            .iter()
            .map(|expr| Field::new(&expr.name, DataType::Float64, true))
            .collect();

        let schema = Arc::new(Schema::new(fields));

        let mut value_builders: Vec<Float64Builder> = (0..self.aggr_expr.len())
            .map(|_| Float64Builder::with_capacity(self.groups.len()))
            .collect();

        for group in &mut self.groups {
            for (i, agg) in group.aggregators.iter_mut().enumerate() {
                if let Some(v) = agg.finalize() {
                    value_builders[i].append_value(v);
                } else {
                    value_builders[i].append_null();
                }
            }
        }

        let arrays: Vec<ArrayRef> = value_builders
            .into_iter()
            .map(|mut b| Arc::new(b.finish()) as ArrayRef)
            .collect();

        Ok(RecordBatch::try_new(schema, arrays)?)
    }
}

trait Aggregator: Send + Sync {
    fn accumulate(&mut self, values: &ArrayRef, row: usize);
    fn merge(&mut self, other: &dyn Any);
    fn finalize(&mut self) -> Option<f64>;
    fn create() -> Self where Self: Sized;
}

struct SumAggregator {
    sum: f64,
    count: usize,
}

impl Aggregator for SumAggregator {
    fn accumulate(&mut self, values: &ArrayRef, row: usize) {
        if let Some(arr) = values.as_any().downcast_ref::<Float64Array>() {
            if !arr.is_null(row) {
                self.sum += arr.value(row);
                self.count += 1;
            }
        }
    }

    fn merge(&mut self, other: &dyn Any) {
        if let Some(other) = other.downcast_ref::<SumAggregator>() {
            self.sum += other.sum;
            self.count += other.count;
        }
    }

    fn finalize(&mut self) -> Option<f64> {
        if self.count > 0 {
            Some(self.sum)
        } else {
            None
        }
    }

    fn create() -> Self {
        Self { sum: 0.0, count: 0 }
    }
}

struct AvgAggregator {
    sum: f64,
    count: usize,
}

impl Aggregator for AvgAggregator {
    fn accumulate(&mut self, values: &ArrayRef, row: usize) {
        if let Some(arr) = values.as_any().downcast_ref::<Float64Array>() {
            if !arr.is_null(row) {
                self.sum += arr.value(row);
                self.count += 1;
            }
        }
    }

    fn merge(&mut self, other: &dyn Any) {
        if let Some(other) = other.downcast_ref::<AvgAggregator>() {
            self.sum += other.sum;
            self.count += other.count;
        }
    }

    fn finalize(&mut self) -> Option<f64> {
        if self.count > 0 {
            Some(self.sum / self.count as f64)
        } else {
            None
        }
    }

    fn create() -> Self {
        Self { sum: 0.0, count: 0 }
    }
}

struct CountAggregator {
    count: usize,
}

impl Aggregator for CountAggregator {
    fn accumulate(&mut self, values: &ArrayRef, row: usize) {
        if !values.is_null(row) {
            self.count += 1;
        }
    }

    fn merge(&mut self, other: &dyn Any) {
        if let Some(other) = other.downcast_ref::<CountAggregator>() {
            self.count += other.count;
        }
    }

    fn finalize(&mut self) -> Option<f64> {
        Some(self.count as f64)
    }

    fn create() -> Self {
        Self { count: 0 }
    }
}

struct MinAggregator {
    min: Option<f64>,
}

impl Aggregator for MinAggregator {
    fn accumulate(&mut self, values: &ArrayRef, row: usize) {
        if let Some(arr) = values.as_any().downcast_ref::<Float64Array>() {
            if !arr.is_null(row) {
                let v = arr.value(row);
                self.min = Some(self.min.map_or(v, |current| current.min(v)));
            }
        }
    }

    fn merge(&mut self, other: &dyn Any) {
        if let Some(other) = other.downcast_ref::<MinAggregator>() {
            if let Some(other_min) = other.min {
                self.min = Some(self.min.map_or(other_min, |current| current.min(other_min)));
            }
        }
    }

    fn finalize(&mut self) -> Option<f64> {
        self.min
    }

    fn create() -> Self {
        Self { min: None }
    }
}

struct MaxAggregator {
    max: Option<f64>,
}

impl Aggregator for MaxAggregator {
    fn accumulate(&mut self, values: &ArrayRef, row: usize) {
        if let Some(arr) = values.as_any().downcast_ref::<Float64Array>() {
            if !arr.is_null(row) {
                let v = arr.value(row);
                self.max = Some(self.max.map_or(v, |current| current.max(v)));
            }
        }
    }

    fn merge(&mut self, other: &dyn Any) {
        if let Some(other) = other.downcast_ref::<MaxAggregator>() {
            if let Some(other_max) = other.max {
                self.max = Some(self.max.map_or(other_max, |current| current.max(other_max)));
            }
        }
    }

    fn finalize(&mut self) -> Option<f64> {
        self.max
    }

    fn create() -> Self {
        Self { max: None }
    }
}

struct StddevAggregator {
    sum: f64,
    sum_sq: f64,
    count: usize,
}

impl Aggregator for StddevAggregator {
    fn accumulate(&mut self, values: &ArrayRef, row: usize) {
        if let Some(arr) = values.as_any().downcast_ref::<Float64Array>() {
            if !arr.is_null(row) {
                let v = arr.value(row);
                self.sum += v;
                self.sum_sq += v * v;
                self.count += 1;
            }
        }
    }

    fn merge(&mut self, other: &dyn Any) {
        if let Some(other) = other.downcast_ref::<StddevAggregator>() {
            self.sum += other.sum;
            self.sum_sq += other.sum_sq;
            self.count += other.count;
        }
    }

    fn finalize(&mut self) -> Option<f64> {
        if self.count > 1 {
            let mean = self.sum / self.count as f64;
            let variance = (self.sum_sq / self.count as f64) - mean * mean;
            Some(variance.sqrt())
        } else {
            None
        }
    }

    fn create() -> Self {
        Self {
            sum: 0.0,
            sum_sq: 0.0,
            count: 0,
        }
    }
}

struct StdvarAggregator {
    sum: f64,
    sum_sq: f64,
    count: usize,
}

impl Aggregator for StdvarAggregator {
    fn accumulate(&mut self, values: &ArrayRef, row: usize) {
        if let Some(arr) = values.as_any().downcast_ref::<Float64Array>() {
            if !arr.is_null(row) {
                let v = arr.value(row);
                self.sum += v;
                self.sum_sq += v * v;
                self.count += 1;
            }
        }
    }

    fn merge(&mut self, other: &dyn Any) {
        if let Some(other) = other.downcast_ref::<StdvarAggregator>() {
            self.sum += other.sum;
            self.sum_sq += other.sum_sq;
            self.count += other.count;
        }
    }

    fn finalize(&mut self) -> Option<f64> {
        if self.count > 1 {
            let mean = self.sum / self.count as f64;
            Some((self.sum_sq / self.count as f64) - mean * mean)
        } else {
            None
        }
    }

    fn create() -> Self {
        Self {
            sum: 0.0,
            sum_sq: 0.0,
            count: 0,
        }
    }
}

struct QuantileAggregator {
    quantile: f64,
    values: Vec<f64>,
}

impl Aggregator for QuantileAggregator {
    fn accumulate(&mut self, values: &ArrayRef, row: usize) {
        if let Some(arr) = values.as_any().downcast_ref::<Float64Array>() {
            if !arr.is_null(row) {
                self.values.push(arr.value(row));
            }
        }
    }

    fn merge(&mut self, other: &dyn Any) {
        if let Some(other) = other.downcast_ref::<QuantileAggregator>() {
            self.values.extend_from_slice(&other.values);
        }
    }

    fn finalize(&mut self) -> Option<f64> {
        if self.values.is_empty() {
            return None;
        }
        self.values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let n = self.values.len() as f64;
        let pos = self.quantile * (n - 1.0);
        let lower = pos.floor() as usize;
        let upper = (lower + 1).min(self.values.len() - 1);
        let frac = pos - lower as f64;
        if lower == upper {
            Some(self.values[lower])
        } else {
            Some(self.values[lower] * (1.0 - frac) + self.values[upper] * frac)
        }
    }

    fn create() -> Self {
        Self {
            quantile: 0.5,
            values: Vec::new(),
        }
    }
}

fn create_aggregator(fun: &AggregateFunction) -> Box<dyn Aggregator> {
    match fun {
        AggregateFunction::Sum => Box::new(SumAggregator::create()),
        AggregateFunction::Avg => Box::new(AvgAggregator::create()),
        AggregateFunction::Count => Box::new(CountAggregator::create()),
        AggregateFunction::Min => Box::new(MinAggregator::create()),
        AggregateFunction::Max => Box::new(MaxAggregator::create()),
        AggregateFunction::Stddev => Box::new(StddevAggregator::create()),
        AggregateFunction::Stdvar => Box::new(StdvarAggregator::create()),
        AggregateFunction::Quantile(q) => Box::new(QuantileAggregator {
            quantile: *q,
            values: Vec::new(),
        }),
    }
}
