use std::sync::Arc;
use std::pin::Pin;

use arrow::array::{Array, Float64Array, Int64Array};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use futures::future;
use futures::stream::{Stream, StreamExt};

use common::{QueryResult, Result, VectorResult, VectorSample, MatrixResult, MatrixSeries, LabelSet, TimeSeries, Sample, TimeRange};

use crate::context::ExecutionContext;
use crate::plan::PhysicalPlan;

const MAX_RESULT_ROWS: usize = 1_000_000;
const DEFAULT_CHUNK_SIZE_NANOS: i64 = 3600 * 1_000_000_000;

pub struct QueryExecutor {
    parallelism: usize,
    storage: Option<Arc<storage::StorageEngine>>,
}

impl QueryExecutor {
    pub fn new(parallelism: usize) -> Self {
        Self {
            parallelism,
            storage: None,
        }
    }

    pub fn with_storage(mut self, storage: Arc<storage::StorageEngine>) -> Self {
        self.storage = Some(storage);
        self
    }

    pub async fn execute(
        &self,
        plan: PhysicalPlan,
        context: ExecutionContext,
    ) -> Result<QueryResult> {
        let start_time = std::time::Instant::now();
        let batches = self.execute_plan(plan, &context).await?;
        let result = self.convert_to_query_result(batches, &context)?;
        let elapsed = start_time.elapsed().as_nanos() as i64;
        context.metrics.record_execution_time(elapsed);
        Ok(result)
    }

    fn execute_plan<'a>(
        &'a self,
        plan: PhysicalPlan,
        context: &'a ExecutionContext,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Vec<RecordBatch>>> + Send + 'a>> {
        Box::pin(async move {
        match plan {
            PhysicalPlan::Scan(scan) => {
                let batches = self.execute_scan(&scan, context).await?;
                Ok(batches)
            }
            PhysicalPlan::Filter(filter) => {
                let input_batches = self.execute_plan(*filter.input, context).await?;
                Ok(input_batches)
            }
            PhysicalPlan::Aggregate(agg) => {
                let input_batches = self.execute_plan(*agg.input, context).await?;
                Ok(input_batches)
            }
            PhysicalPlan::Binary(binary) => {
                let left_fut = self.execute_plan(*binary.left, context);
                let right_fut = self.execute_plan(*binary.right, context);
                let (left_batches, right_batches) = future::try_join(left_fut, right_fut).await?;
                let mut result = Vec::new();
                result.extend(left_batches);
                result.extend(right_batches);
                Ok(result)
            }
            PhysicalPlan::Union(union) => {
                let mut all_batches = Vec::new();
                for input in union.inputs {
                    let batches = self.execute_plan(input, context).await?;
                    all_batches.extend(batches);
                }
                Ok(all_batches)
            }
            PhysicalPlan::Project(project) => {
                let input_batches = self.execute_plan(*project.input, context).await?;
                Ok(input_batches)
            }
            PhysicalPlan::Sort(sort) => {
                let input_batches = self.execute_plan(*sort.input, context).await?;
                Ok(input_batches)
            }
            PhysicalPlan::Limit(limit) => {
                let input_batches = self.execute_plan(*limit.input, context).await?;
                Ok(input_batches)
            }
            PhysicalPlan::Function(func) => {
                let mut input_results = Vec::new();
                for input in func.input {
                    let batches = self.execute_plan(input, context).await?;
                    input_results.extend(batches);
                }
                Ok(input_results)
            }
        }
        })
    }

    async fn execute_scan(
        &self,
        scan: &crate::plan::ScanExec,
        context: &ExecutionContext,
    ) -> Result<Vec<RecordBatch>> {
        let storage = match &self.storage {
            Some(s) => s,
            None => return Ok(Vec::new()),
        };

        let time_range = scan.time_range.unwrap_or_else(|| {
            TimeRange::new(context.start_time, context.end_time, context.step)
        });

        let results = storage.query(&scan.label_matchers, &time_range)?;
        Ok(results.into_iter().map(|(_, batch)| batch).collect())
    }

    fn convert_to_query_result(
        &self,
        batches: Vec<RecordBatch>,
        context: &ExecutionContext,
    ) -> Result<QueryResult> {
        let total_rows: usize = batches.iter().map(|b| b.num_rows()).sum();
        if total_rows > MAX_RESULT_ROWS {
            return Err(common::TsdbError::query_error(format!(
                "query result exceeds maximum of {} rows (got {}). Refine your query with a larger step or narrower time range",
                MAX_RESULT_ROWS, total_rows
            )));
        }

        if context.step == 0 {
            let mut samples = Vec::new();
            for batch in &batches {
                let timestamps = batch
                    .column(0)
                    .as_any()
                    .downcast_ref::<Int64Array>()
                    .unwrap();
                let values = batch
                    .column(1)
                    .as_any()
                    .downcast_ref::<Float64Array>()
                    .unwrap();

                for i in 0..batch.num_rows() {
                    if !timestamps.is_null(i) && !values.is_null(i) {
                        samples.push(VectorSample {
                            labels: LabelSet::default(),
                            timestamp: timestamps.value(i),
                            value: values.value(i),
                        });
                    }
                }
            }
            Ok(QueryResult::Vector(VectorResult { data: samples }))
        } else {
            let mut series_list = Vec::new();
            for batch in &batches {
                let timestamps = batch
                    .column(0)
                    .as_any()
                    .downcast_ref::<Int64Array>()
                    .unwrap();
                let values = batch
                    .column(1)
                    .as_any()
                    .downcast_ref::<Float64Array>()
                    .unwrap();

                let mut points = Vec::new();
                for i in 0..batch.num_rows() {
                    if !timestamps.is_null(i) && !values.is_null(i) {
                        points.push((timestamps.value(i), values.value(i)));
                    }
                }
                series_list.push(MatrixSeries {
                    labels: LabelSet::default(),
                    values: points,
                });
            }
            Ok(QueryResult::Matrix(MatrixResult { data: series_list }))
        }
    }

    pub fn execute_streaming<'a>(
        &'a self,
        plans: Vec<PhysicalPlan>,
        context: ExecutionContext,
    ) -> Pin<Box<dyn Stream<Item = Result<QueryResult>> + Send + 'a>> {
        let stream = futures::stream::iter(plans)
            .then(move |plan| {
                let context_clone = ExecutionContext::new(
                    TimeRange::new(context.start_time, context.end_time, context.step),
                    context.query_time,
                );
                async move {
                    self.execute(plan, context_clone).await
                }
            });

        Box::pin(stream)
    }

    pub fn split_time_range(time_range: TimeRange, chunk_size: i64) -> Vec<TimeRange> {
        let mut chunks = Vec::new();
        let mut current = time_range.start;

        while current < time_range.end {
            let next = (current + chunk_size).min(time_range.end);
            chunks.push(TimeRange::new(current, next, time_range.step));
            current = next;
        }

        chunks
    }
}

pub fn create_time_series_batch(timestamps: &[i64], values: &[f64]) -> Result<RecordBatch> {
    let schema = Arc::new(Schema::new(vec![
        Field::new("timestamp", DataType::Int64, false),
        Field::new("value", DataType::Float64, false),
    ]));

    let timestamp_array = Int64Array::from(timestamps.to_vec());
    let value_array = Float64Array::from(values.to_vec());

    Ok(RecordBatch::try_new(
        schema,
        vec![
            Arc::new(timestamp_array) as arrow::array::ArrayRef,
            Arc::new(value_array) as arrow::array::ArrayRef,
        ],
    )?)
}

pub fn batch_to_time_series(batch: &RecordBatch) -> Result<TimeSeries> {
    let timestamps = batch
        .column(0)
        .as_any()
        .downcast_ref::<Int64Array>()
        .unwrap();
    let values = batch
        .column(1)
        .as_any()
        .downcast_ref::<Float64Array>()
        .unwrap();

    let mut samples = Vec::with_capacity(batch.num_rows());
    for i in 0..batch.num_rows() {
        if !timestamps.is_null(i) && !values.is_null(i) {
            samples.push(Sample::new(timestamps.value(i), values.value(i)));
        }
    }

    Ok(TimeSeries::new(LabelSet::default(), samples))
}
