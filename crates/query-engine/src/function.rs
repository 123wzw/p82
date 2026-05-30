use std::sync::Arc;

use arrow::array::{
    Array, ArrayRef, Float64Array, Float64Builder, Int64Array,
};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use chrono::{Datelike, Timelike};

use common::{Result, Timestamp};

use crate::context::ExecutionContext;

pub struct FunctionExecutor {
    context: ExecutionContext,
}

impl FunctionExecutor {
    pub fn new(context: ExecutionContext) -> Self {
        Self { context }
    }

    pub fn execute(
        &self,
        name: &str,
        inputs: Vec<Vec<RecordBatch>>,
    ) -> Result<Vec<RecordBatch>> {
        match name {
            "rate" => self.execute_rate(&inputs),
            "irate" => self.execute_irate(&inputs),
            "increase" => self.execute_increase(&inputs),
            "delta" => self.execute_delta(&inputs),
            "idelta" => self.execute_idelta(&inputs),
            "deriv" => self.execute_deriv(&inputs),
            "sum_over_time" => self.execute_sum_over_time(&inputs),
            "avg_over_time" => self.execute_avg_over_time(&inputs),
            "min_over_time" => self.execute_min_over_time(&inputs),
            "max_over_time" => self.execute_max_over_time(&inputs),
            "count_over_time" => self.execute_count_over_time(&inputs),
            "quantile_over_time" => self.execute_quantile_over_time(&inputs),
            "stddev_over_time" => self.execute_stddev_over_time(&inputs),
            "stdvar_over_time" => self.execute_stdvar_over_time(&inputs),
            "changes" => self.execute_changes(&inputs),
            "resets" => self.execute_resets(&inputs),
            "abs" => self.execute_abs(&inputs),
            "ceil" => self.execute_ceil(&inputs),
            "floor" => self.execute_floor(&inputs),
            "exp" => self.execute_exp(&inputs),
            "ln" => self.execute_ln(&inputs),
            "log2" => self.execute_log2(&inputs),
            "log10" => self.execute_log10(&inputs),
            "sqrt" => self.execute_sqrt(&inputs),
            "sgn" => self.execute_sgn(&inputs),
            "round" => self.execute_round(&inputs),
            "clamp" => self.execute_clamp(&inputs),
            "clamp_max" => self.execute_clamp_max(&inputs),
            "clamp_min" => self.execute_clamp_min(&inputs),
            "sort" => self.execute_sort(&inputs),
            "sort_desc" => self.execute_sort_desc(&inputs),
            "absent" => self.execute_absent(&inputs),
            "time" => self.execute_time(),
            "timestamp" => self.execute_timestamp(&inputs),
            "vector" => self.execute_vector(&inputs),
            "scalar" => self.execute_scalar(&inputs),
            "year" => self.execute_year(&inputs),
            "month" => self.execute_month(&inputs),
            "day_of_month" => self.execute_day_of_month(&inputs),
            "day_of_week" => self.execute_day_of_week(&inputs),
            "hour" => self.execute_hour(&inputs),
            "minute" => self.execute_minute(&inputs),
            "second" => self.execute_second(&inputs),
            "days_in_month" => self.execute_days_in_month(&inputs),
            "predict_linear" => self.execute_predict_linear(&inputs),
            "holt_winters" => self.execute_holt_winters(&inputs),
            "histogram_quantile" => self.execute_histogram_quantile(&inputs),
            "label_replace" => self.execute_label_replace(&inputs),
            "label_join" => self.execute_label_join(&inputs),
            _ => Err(common::TsdbError::execution_error(format!(
                "Unknown function: {}",
                name
            ))),
        }
    }

    fn execute_rate(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        let batches = &inputs[0];
        let mut results = Vec::new();

        for batch in batches {
            let timestamps = batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();
            let values = batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();

            if values.len() < 2 {
                results.push(batch.clone());
                continue;
            }

            let mut result_values = Float64Builder::with_capacity(values.len());
            result_values.append_null();

            for i in 1..values.len() {
                if values.is_null(i) || values.is_null(i - 1) || timestamps.is_null(i) || timestamps.is_null(i - 1) {
                    result_values.append_null();
                    continue;
                }

                let dt = (timestamps.value(i) - timestamps.value(i - 1)) as f64 / 1e9;
                if dt > 0.0 {
                    let rate = (values.value(i) - values.value(i - 1)) / dt;
                    result_values.append_value(rate);
                } else {
                    result_values.append_null();
                }
            }

            let schema = Arc::new(Schema::new(vec![
                Field::new("timestamp", DataType::Int64, false),
                Field::new("value", DataType::Float64, true),
            ]));

            results.push(RecordBatch::try_new(
                schema,
                vec![
                    Arc::new(timestamps.clone()) as ArrayRef,
                    Arc::new(result_values.finish()) as ArrayRef,
                ],
            )?);
        }

        Ok(results)
    }

    fn execute_irate(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_rate(inputs)
    }

    fn execute_increase(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        let batches = &inputs[0];
        let mut results = Vec::new();

        for batch in batches {
            let timestamps = batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();
            let values = batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();

            if values.len() < 2 {
                results.push(batch.clone());
                continue;
            }

            let mut result_values = Float64Builder::with_capacity(values.len());
            result_values.append_null();

            for i in 1..values.len() {
                if values.is_null(i) || values.is_null(i - 1) {
                    result_values.append_null();
                } else {
                    result_values.append_value(values.value(i) - values.value(i - 1));
                }
            }

            let schema = Arc::new(Schema::new(vec![
                Field::new("timestamp", DataType::Int64, false),
                Field::new("value", DataType::Float64, true),
            ]));

            results.push(RecordBatch::try_new(
                schema,
                vec![
                    Arc::new(timestamps.clone()) as ArrayRef,
                    Arc::new(result_values.finish()) as ArrayRef,
                ],
            )?);
        }

        Ok(results)
    }

    fn execute_delta(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_increase(inputs)
    }

    fn execute_idelta(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_increase(inputs)
    }

    fn execute_deriv(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        let batches = &inputs[0];
        let mut results = Vec::new();

        for batch in batches {
            let timestamps = batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();
            let values = batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();

            if values.len() < 2 {
                results.push(batch.clone());
                continue;
            }

            let mut sum_t = 0.0f64;
            let mut sum_v = 0.0f64;
            let mut sum_tv = 0.0f64;
            let mut sum_t2 = 0.0f64;
            let mut count = 0.0f64;

            for i in 0..values.len() {
                if !values.is_null(i) && !timestamps.is_null(i) {
                    let t = timestamps.value(i) as f64 / 1e9;
                    let v = values.value(i);
                    sum_t += t;
                    sum_v += v;
                    sum_tv += t * v;
                    sum_t2 += t * t;
                    count += 1.0;
                }
            }

            let deriv = if count > 1.0 {
                let denom = count * sum_t2 - sum_t * sum_t;
                if denom.abs() > f64::EPSILON {
                    (count * sum_tv - sum_t * sum_v) / denom
                } else {
                    f64::NAN
                }
            } else {
                f64::NAN
            };

            let mut result_values = Float64Builder::with_capacity(values.len());
            for i in 0..values.len() {
                if i == values.len() - 1 && !deriv.is_nan() {
                    result_values.append_value(deriv);
                } else {
                    result_values.append_null();
                }
            }

            let schema = Arc::new(Schema::new(vec![
                Field::new("timestamp", DataType::Int64, false),
                Field::new("value", DataType::Float64, true),
            ]));

            results.push(RecordBatch::try_new(
                schema,
                vec![
                    Arc::new(timestamps.clone()) as ArrayRef,
                    Arc::new(result_values.finish()) as ArrayRef,
                ],
            )?);
        }

        Ok(results)
    }

    fn execute_sum_over_time(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.aggregate_over_time(inputs, |values| values.iter().sum())
    }

    fn execute_avg_over_time(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.aggregate_over_time(inputs, |values| {
            let sum: f64 = values.iter().sum();
            sum / values.len() as f64
        })
    }

    fn execute_min_over_time(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.aggregate_over_time(inputs, |values| values.iter().cloned().fold(f64::INFINITY, f64::min))
    }

    fn execute_max_over_time(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.aggregate_over_time(inputs, |values| values.iter().cloned().fold(f64::NEG_INFINITY, f64::max))
    }

    fn execute_count_over_time(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.aggregate_over_time(inputs, |values| values.len() as f64)
    }

    fn execute_quantile_over_time(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        if inputs.len() < 2 {
            return Err(common::TsdbError::execution_error("quantile_over_time requires 2 arguments"));
        }

        let quantile_batches = &inputs[0];
        let data_batches = &inputs[1];

        let mut results = Vec::new();

        for (q_batch, d_batch) in quantile_batches.iter().zip(data_batches.iter()) {
            let q_values = q_batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();
            let values = d_batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();
            let timestamps = d_batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();

            let mut collected: Vec<f64> = Vec::new();
            for i in 0..values.len() {
                if !values.is_null(i) {
                    collected.push(values.value(i));
                }
            }

            collected.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

            let q = if q_values.len() > 0 && !q_values.is_null(0) {
                q_values.value(0)
            } else {
                0.5
            };

            let result = if collected.is_empty() {
                f64::NAN
            } else {
                let n = collected.len() as f64;
                let pos = q * (n - 1.0);
                let lower = pos.floor() as usize;
                let upper = (lower + 1).min(collected.len() - 1);
                let frac = pos - lower as f64;
                if lower == upper {
                    collected[lower]
                } else {
                    collected[lower] * (1.0 - frac) + collected[upper] * frac
                }
            };

            let schema = Arc::new(Schema::new(vec![
                Field::new("timestamp", DataType::Int64, false),
                Field::new("value", DataType::Float64, true),
            ]));

            results.push(RecordBatch::try_new(
                schema,
                vec![
                    Arc::new(timestamps.clone()) as ArrayRef,
                    Arc::new(Float64Array::from(vec![result])) as ArrayRef,
                ],
            )?);
        }

        Ok(results)
    }

    fn execute_stddev_over_time(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.aggregate_over_time(inputs, |values| {
            let mean: f64 = values.iter().sum::<f64>() / values.len() as f64;
            let variance: f64 = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64;
            variance.sqrt()
        })
    }

    fn execute_stdvar_over_time(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.aggregate_over_time(inputs, |values| {
            let mean: f64 = values.iter().sum::<f64>() / values.len() as f64;
            values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64
        })
    }

    fn execute_changes(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        let batches = &inputs[0];
        let mut results = Vec::new();

        for batch in batches {
            let values = batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();
            let timestamps = batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();

            let mut changes = 0.0f64;
            for i in 1..values.len() {
                if !values.is_null(i) && !values.is_null(i - 1) {
                    if values.value(i) != values.value(i - 1) {
                        changes += 1.0;
                    }
                }
            }

            let schema = Arc::new(Schema::new(vec![
                Field::new("timestamp", DataType::Int64, false),
                Field::new("value", DataType::Float64, true),
            ]));

            results.push(RecordBatch::try_new(
                schema,
                vec![
                    Arc::new(timestamps.clone()) as ArrayRef,
                    Arc::new(Float64Array::from(vec![changes])) as ArrayRef,
                ],
            )?);
        }

        Ok(results)
    }

    fn execute_resets(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        let batches = &inputs[0];
        let mut results = Vec::new();

        for batch in batches {
            let values = batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();
            let timestamps = batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();

            let mut resets = 0.0f64;
            for i in 1..values.len() {
                if !values.is_null(i) && !values.is_null(i - 1) {
                    if values.value(i) < values.value(i - 1) {
                        resets += 1.0;
                    }
                }
            }

            let schema = Arc::new(Schema::new(vec![
                Field::new("timestamp", DataType::Int64, false),
                Field::new("value", DataType::Float64, true),
            ]));

            results.push(RecordBatch::try_new(
                schema,
                vec![
                    Arc::new(timestamps.clone()) as ArrayRef,
                    Arc::new(Float64Array::from(vec![resets])) as ArrayRef,
                ],
            )?);
        }

        Ok(results)
    }

    fn aggregate_over_time<F>(
        &self,
        inputs: &[Vec<RecordBatch>],
        agg_func: F,
    ) -> Result<Vec<RecordBatch>>
    where
        F: Fn(&Vec<f64>) -> f64,
    {
        let batches = &inputs[0];
        let mut results = Vec::new();

        for batch in batches {
            let values = batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();
            let timestamps = batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();

            let collected: Vec<f64> = (0..values.len())
                .filter(|&i| !values.is_null(i))
                .map(|i| values.value(i))
                .collect();

            let result = if collected.is_empty() {
                f64::NAN
            } else {
                agg_func(&collected)
            };

            let schema = Arc::new(Schema::new(vec![
                Field::new("timestamp", DataType::Int64, false),
                Field::new("value", DataType::Float64, true),
            ]));

            results.push(RecordBatch::try_new(
                schema,
                vec![
                    Arc::new(timestamps.clone()) as ArrayRef,
                    Arc::new(Float64Array::from(vec![result])) as ArrayRef,
                ],
            )?);
        }

        Ok(results)
    }

    fn execute_unary_function<F>(
        &self,
        inputs: &[Vec<RecordBatch>],
        func: F,
    ) -> Result<Vec<RecordBatch>>
    where
        F: Fn(f64) -> f64,
    {
        let batches = &inputs[0];
        let mut results = Vec::new();

        for batch in batches {
            let values = batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();
            let timestamps = batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();

            let mut result_values = Float64Builder::with_capacity(values.len());
            for i in 0..values.len() {
                if values.is_null(i) {
                    result_values.append_null();
                } else {
                    result_values.append_value(func(values.value(i)));
                }
            }

            let schema = Arc::new(Schema::new(vec![
                Field::new("timestamp", DataType::Int64, false),
                Field::new("value", DataType::Float64, true),
            ]));

            results.push(RecordBatch::try_new(
                schema,
                vec![
                    Arc::new(timestamps.clone()) as ArrayRef,
                    Arc::new(result_values.finish()) as ArrayRef,
                ],
            )?);
        }

        Ok(results)
    }

    fn execute_abs(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_unary_function(inputs, |v| v.abs())
    }

    fn execute_ceil(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_unary_function(inputs, |v| v.ceil())
    }

    fn execute_floor(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_unary_function(inputs, |v| v.floor())
    }

    fn execute_exp(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_unary_function(inputs, |v| v.exp())
    }

    fn execute_ln(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_unary_function(inputs, |v| v.ln())
    }

    fn execute_log2(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_unary_function(inputs, |v| v.log2())
    }

    fn execute_log10(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_unary_function(inputs, |v| v.log10())
    }

    fn execute_sqrt(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_unary_function(inputs, |v| v.sqrt())
    }

    fn execute_sgn(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_unary_function(inputs, |v| v.signum())
    }

    fn execute_round(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        if inputs.len() >= 2 {
            let to_nearest = 1.0;
            self.execute_unary_function(inputs, |v| (v / to_nearest).round() * to_nearest)
        } else {
            self.execute_unary_function(inputs, |v| v.round())
        }
    }

    fn execute_clamp(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        if inputs.len() < 3 {
            return Err(common::TsdbError::execution_error("clamp requires 3 arguments"));
        }

        let min_batches = &inputs[1];
        let max_batches = &inputs[2];
        let data_batches = &inputs[0];

        let mut results = Vec::new();

        for ((min_batch, max_batch), data_batch) in min_batches.iter().zip(max_batches.iter()).zip(data_batches.iter()) {
            let min_vals = min_batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();
            let max_vals = max_batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();
            let values = data_batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();
            let timestamps = data_batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();

            let min = if min_vals.len() > 0 && !min_vals.is_null(0) {
                min_vals.value(0)
            } else {
                f64::NEG_INFINITY
            };
            let max = if max_vals.len() > 0 && !max_vals.is_null(0) {
                max_vals.value(0)
            } else {
                f64::INFINITY
            };

            let mut result_values = Float64Builder::with_capacity(values.len());
            for i in 0..values.len() {
                if values.is_null(i) {
                    result_values.append_null();
                } else {
                    result_values.append_value(values.value(i).clamp(min, max));
                }
            }

            let schema = Arc::new(Schema::new(vec![
                Field::new("timestamp", DataType::Int64, false),
                Field::new("value", DataType::Float64, true),
            ]));

            results.push(RecordBatch::try_new(
                schema,
                vec![
                    Arc::new(timestamps.clone()) as ArrayRef,
                    Arc::new(result_values.finish()) as ArrayRef,
                ],
            )?);
        }

        Ok(results)
    }

    fn execute_clamp_max(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        if inputs.len() < 2 {
            return Err(common::TsdbError::execution_error("clamp_max requires 2 arguments"));
        }

        let max_batches = &inputs[1];
        let data_batches = &inputs[0];

        let mut results = Vec::new();

        for (max_batch, data_batch) in max_batches.iter().zip(data_batches.iter()) {
            let max_vals = max_batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();
            let values = data_batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();
            let timestamps = data_batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();

            let max = if max_vals.len() > 0 && !max_vals.is_null(0) {
                max_vals.value(0)
            } else {
                f64::INFINITY
            };

            let mut result_values = Float64Builder::with_capacity(values.len());
            for i in 0..values.len() {
                if values.is_null(i) {
                    result_values.append_null();
                } else {
                    result_values.append_value(values.value(i).min(max));
                }
            }

            let schema = Arc::new(Schema::new(vec![
                Field::new("timestamp", DataType::Int64, false),
                Field::new("value", DataType::Float64, true),
            ]));

            results.push(RecordBatch::try_new(
                schema,
                vec![
                    Arc::new(timestamps.clone()) as ArrayRef,
                    Arc::new(result_values.finish()) as ArrayRef,
                ],
            )?);
        }

        Ok(results)
    }

    fn execute_clamp_min(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        if inputs.len() < 2 {
            return Err(common::TsdbError::execution_error("clamp_min requires 2 arguments"));
        }

        let min_batches = &inputs[1];
        let data_batches = &inputs[0];

        let mut results = Vec::new();

        for (min_batch, data_batch) in min_batches.iter().zip(data_batches.iter()) {
            let min_vals = min_batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();
            let values = data_batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();
            let timestamps = data_batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();

            let min = if min_vals.len() > 0 && !min_vals.is_null(0) {
                min_vals.value(0)
            } else {
                f64::NEG_INFINITY
            };

            let mut result_values = Float64Builder::with_capacity(values.len());
            for i in 0..values.len() {
                if values.is_null(i) {
                    result_values.append_null();
                } else {
                    result_values.append_value(values.value(i).max(min));
                }
            }

            let schema = Arc::new(Schema::new(vec![
                Field::new("timestamp", DataType::Int64, false),
                Field::new("value", DataType::Float64, true),
            ]));

            results.push(RecordBatch::try_new(
                schema,
                vec![
                    Arc::new(timestamps.clone()) as ArrayRef,
                    Arc::new(result_values.finish()) as ArrayRef,
                ],
            )?);
        }

        Ok(results)
    }

    fn execute_sort(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        Ok(inputs[0].clone())
    }

    fn execute_sort_desc(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        Ok(inputs[0].clone())
    }

    fn execute_absent(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        let batches = &inputs[0];
        let empty = batches.is_empty() || batches.iter().all(|b| b.num_rows() == 0);

        let schema = Arc::new(Schema::new(vec![
            Field::new("timestamp", DataType::Int64, false),
            Field::new("value", DataType::Float64, true),
        ]));

        if empty {
            Ok(vec![RecordBatch::try_new(
                schema,
                vec![
                    Arc::new(Int64Array::from(vec![self.context.query_time])) as ArrayRef,
                    Arc::new(Float64Array::from(vec![1.0])) as ArrayRef,
                ],
            )?])
        } else {
            Ok(Vec::new())
        }
    }

    fn execute_time(&self) -> Result<Vec<RecordBatch>> {
        let schema = Arc::new(Schema::new(vec![
            Field::new("timestamp", DataType::Int64, false),
            Field::new("value", DataType::Float64, true),
        ]));

        Ok(vec![RecordBatch::try_new(
            schema,
            vec![
                Arc::new(Int64Array::from(vec![self.context.query_time])) as ArrayRef,
                Arc::new(Float64Array::from(vec![self.context.query_time as f64 / 1e9])) as ArrayRef,
            ],
        )?])
    }

    fn execute_timestamp(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        let batches = &inputs[0];
        let mut results = Vec::new();

        for batch in batches {
            let timestamps = batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();

            let mut result_values = Float64Builder::with_capacity(timestamps.len());
            for i in 0..timestamps.len() {
                if timestamps.is_null(i) {
                    result_values.append_null();
                } else {
                    result_values.append_value(timestamps.value(i) as f64 / 1e9);
                }
            }

            let schema = Arc::new(Schema::new(vec![
                Field::new("timestamp", DataType::Int64, false),
                Field::new("value", DataType::Float64, true),
            ]));

            results.push(RecordBatch::try_new(
                schema,
                vec![
                    Arc::new(timestamps.clone()) as ArrayRef,
                    Arc::new(result_values.finish()) as ArrayRef,
                ],
            )?);
        }

        Ok(results)
    }

    fn execute_vector(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        let batches = &inputs[0];
        let mut results = Vec::new();

        for batch in batches {
            let values = batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();

            let schema = Arc::new(Schema::new(vec![
                Field::new("timestamp", DataType::Int64, false),
                Field::new("value", DataType::Float64, true),
            ]));

            results.push(RecordBatch::try_new(
                schema,
                vec![
                    Arc::new(Int64Array::from(vec![self.context.query_time])) as ArrayRef,
                    Arc::new(values.clone()) as ArrayRef,
                ],
            )?);
        }

        Ok(results)
    }

    fn execute_scalar(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        let batches = &inputs[0];
        let mut results = Vec::new();

        for batch in batches {
            let values = batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();

            if values.len() > 0 && !values.is_null(0) {
                let schema = Arc::new(Schema::new(vec![
                    Field::new("timestamp", DataType::Int64, false),
                    Field::new("value", DataType::Float64, true),
                ]));

                results.push(RecordBatch::try_new(
                    schema,
                    vec![
                        Arc::new(Int64Array::from(vec![self.context.query_time])) as ArrayRef,
                        Arc::new(Float64Array::from(vec![values.value(0)])) as ArrayRef,
                    ],
                )?);
            }
        }

        Ok(results)
    }

    fn execute_year(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_time_function(inputs, |ts| {
            let secs = ts / 1_000_000_000;
            let dt = chrono::DateTime::from_timestamp(secs, 0);
            dt.map(|d| d.year() as f64).unwrap_or(f64::NAN)
        })
    }

    fn execute_month(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_time_function(inputs, |ts| {
            let secs = ts / 1_000_000_000;
            let dt = chrono::DateTime::from_timestamp(secs, 0);
            dt.map(|d| d.month() as f64).unwrap_or(f64::NAN)
        })
    }

    fn execute_day_of_month(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_time_function(inputs, |ts| {
            let secs = ts / 1_000_000_000;
            let dt = chrono::DateTime::from_timestamp(secs, 0);
            dt.map(|d| d.day() as f64).unwrap_or(f64::NAN)
        })
    }

    fn execute_day_of_week(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_time_function(inputs, |ts| {
            let secs = ts / 1_000_000_000;
            let dt = chrono::DateTime::from_timestamp(secs, 0);
            dt.map(|d| d.weekday().num_days_from_sunday() as f64).unwrap_or(f64::NAN)
        })
    }

    fn execute_hour(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_time_function(inputs, |ts| {
            let secs = ts / 1_000_000_000;
            let dt = chrono::DateTime::from_timestamp(secs, 0);
            dt.map(|d| d.hour() as f64).unwrap_or(f64::NAN)
        })
    }

    fn execute_minute(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_time_function(inputs, |ts| {
            let secs = ts / 1_000_000_000;
            let dt = chrono::DateTime::from_timestamp(secs, 0);
            dt.map(|d| d.minute() as f64).unwrap_or(f64::NAN)
        })
    }

    fn execute_second(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_time_function(inputs, |ts| {
            let secs = ts / 1_000_000_000;
            let dt = chrono::DateTime::from_timestamp(secs, 0);
            dt.map(|d| d.second() as f64).unwrap_or(f64::NAN)
        })
    }

    fn execute_days_in_month(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        self.execute_time_function(inputs, |ts| {
            let secs = ts / 1_000_000_000;
            let dt = chrono::DateTime::from_timestamp(secs, 0);
            dt.map(|d| {
                let month = d.month();
                let year = d.year();
                chrono::NaiveDate::from_ymd_opt(year, month, 1)
                    .and_then(|first| {
                        let next_month = if month == 12 {
                            chrono::NaiveDate::from_ymd_opt(year + 1, 1, 1)
                        } else {
                            chrono::NaiveDate::from_ymd_opt(year, month + 1, 1)
                        };
                        next_month.map(|nm| (nm - first).num_days() as f64)
                    })
                    .unwrap_or(f64::NAN)
            })
            .unwrap_or(f64::NAN)
        })
    }

    fn execute_time_function<F>(
        &self,
        inputs: &[Vec<RecordBatch>],
        func: F,
    ) -> Result<Vec<RecordBatch>>
    where
        F: Fn(Timestamp) -> f64,
    {
        let batches = &inputs[0];
        let mut results = Vec::new();

        for batch in batches {
            let timestamps = batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();

            let mut result_values = Float64Builder::with_capacity(timestamps.len());
            for i in 0..timestamps.len() {
                if timestamps.is_null(i) {
                    result_values.append_null();
                } else {
                    result_values.append_value(func(timestamps.value(i)));
                }
            }

            let schema = Arc::new(Schema::new(vec![
                Field::new("timestamp", DataType::Int64, false),
                Field::new("value", DataType::Float64, true),
            ]));

            results.push(RecordBatch::try_new(
                schema,
                vec![
                    Arc::new(timestamps.clone()) as ArrayRef,
                    Arc::new(result_values.finish()) as ArrayRef,
                ],
            )?);
        }

        Ok(results)
    }

    fn execute_predict_linear(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        if inputs.len() < 2 {
            return Err(common::TsdbError::execution_error("predict_linear requires 2 arguments"));
        }
        Ok(inputs[0].clone())
    }

    fn execute_holt_winters(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        if inputs.len() < 3 {
            return Err(common::TsdbError::execution_error("holt_winters requires 3 arguments"));
        }
        Ok(inputs[0].clone())
    }

    fn execute_histogram_quantile(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        if inputs.len() < 2 {
            return Err(common::TsdbError::execution_error("histogram_quantile requires 2 arguments"));
        }

        let q_batches = &inputs[0];
        let data_batches = &inputs[1];

        let quantile = if q_batches.is_empty() {
            0.5
        } else {
            let q_batch = &q_batches[0];
            if q_batch.num_rows() == 0 {
                0.5
            } else {
                let q_vals = q_batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();
                if q_vals.is_null(0) { 0.5 } else { q_vals.value(0) }
            }
        };

        if quantile < 0.0 || quantile > 1.0 {
            return Err(common::TsdbError::execution_error(
                format!("histogram_quantile: quantile {} out of range [0, 1]", quantile)));
        }

        let schema = Arc::new(Schema::new(vec![
            Field::new("timestamp", DataType::Int64, false),
            Field::new("value", DataType::Float64, true),
        ]));

        let mut results = Vec::new();

        for batch in data_batches {
            let timestamps = batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();
            let values = batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();

            let mut buckets: Vec<(f64, f64)> = Vec::new();
            for i in 0..batch.num_rows() {
                if !values.is_null(i) && !timestamps.is_null(i) {
                    let le = timestamps.value(i) as f64;
                    let count = values.value(i);
                    buckets.push((le, count));
                }
            }

            buckets.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

            let result = self.buckets_quantile(quantile, &buckets);

            let ts = if timestamps.len() > 0 { timestamps.value(0) } else { self.context.query_time };
            results.push(RecordBatch::try_new(
                schema.clone(),
                vec![
                    Arc::new(Int64Array::from(vec![ts])) as ArrayRef,
                    Arc::new(Float64Array::from(vec![result])) as ArrayRef,
                ],
            )?);
        }

        Ok(results)
    }

    fn buckets_quantile(&self, quantile: f64, buckets: &[(f64, f64)]) -> f64 {
        if buckets.is_empty() {
            return f64::NAN;
        }

        if quantile <= 0.0 {
            return buckets[0].0;
        }

        let mut counts: Vec<f64> = Vec::with_capacity(buckets.len());
        let mut prev_count = 0.0f64;
        for (_, count) in buckets {
            let delta = count - prev_count;
            if delta < 0.0 {
                return f64::NAN;
            }
            counts.push(delta);
            prev_count = *count;
        }

        let total_count: f64 = counts.iter().sum();
        if total_count == 0.0 {
            return f64::NAN;
        }

        let rank = quantile * total_count;

        let mut cumulative = 0.0f64;
        let mut prev_le = 0.0f64;

        for (i, (le, _)) in buckets.iter().enumerate() {
            cumulative += counts[i];
            if cumulative >= rank {
                let count_in_bucket = counts[i];
                if count_in_bucket == 0.0 {
                    return *le;
                }
                let fraction = (rank - (cumulative - count_in_bucket)) / count_in_bucket;
                return prev_le + fraction * (le - prev_le);
            }
            prev_le = *le;
        }

        buckets.last().map(|(le, _)| *le).unwrap_or(f64::NAN)
    }

    fn execute_label_replace(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        Ok(inputs[0].clone())
    }

    fn execute_label_join(&self, inputs: &[Vec<RecordBatch>]) -> Result<Vec<RecordBatch>> {
        Ok(inputs[0].clone())
    }
}
