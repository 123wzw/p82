use common::{TimeRange, Timestamp, QueryResult, Result, TsdbError};
use serde::{Serialize, Deserialize};

#[derive(Debug, Clone)]
pub struct QueryRequest {
    pub query: String,
    pub time: Option<Timestamp>,
    pub timeout: Option<Duration>,
}

pub const MAX_POINTS_PER_SERIES: usize = 1_000_000;
pub const MAX_TOTAL_POINTS: usize = 10_000_000;
pub const MIN_STEP_FOR_LARGE_RANGES_NANOS: i64 = 60_000_000_000;

#[derive(Debug, Clone)]
pub struct QueryRangeRequest {
    pub query: String,
    pub start: Timestamp,
    pub end: Timestamp,
    pub step: i64,
    pub timeout: Option<Duration>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryResponse {
    pub status: String,
    pub data: Option<QueryResultData>,
    pub error: Option<String>,
    pub error_type: Option<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryResultData {
    pub resultType: String,
    pub result: Vec<ResultItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultItem {
    pub metric: std::collections::HashMap<String, String>,
    pub values: Vec<(Timestamp, f64)>,
    pub value: Option<(Timestamp, f64)>,
}

#[derive(Debug, Clone)]
pub struct Duration(pub i64);

impl QueryRequest {
    pub fn new(query: String) -> Self {
        Self {
            query,
            time: None,
            timeout: None,
        }
    }

    pub fn with_time(mut self, time: Timestamp) -> Self {
        self.time = Some(time);
        self
    }

    pub fn with_timeout(mut self, timeout_ms: u64) -> Self {
        self.timeout = Some(Duration(timeout_ms as i64 * 1_000_000));
        self
    }

    pub fn to_time_range(&self, step: i64) -> TimeRange {
        let query_time = self.time.unwrap_or_else(common::current_timestamp);
        TimeRange::new(query_time - 300_000_000_000, query_time, step)
    }
}

impl QueryRangeRequest {
    pub fn new(query: String, start: Timestamp, end: Timestamp, step: i64) -> Self {
        Self {
            query,
            start,
            end,
            step,
            timeout: None,
        }
    }

    pub fn with_timeout(mut self, timeout_ms: u64) -> Self {
        self.timeout = Some(Duration(timeout_ms as i64 * 1_000_000));
        self
    }

    pub fn to_time_range(&self) -> TimeRange {
        TimeRange::new(self.start, self.end, self.step)
    }

    pub fn validate(&self) -> Result<()> {
        if self.query.is_empty() {
            return Err(TsdbError::query_error("Query cannot be empty"));
        }
        if self.start >= self.end {
            return Err(TsdbError::query_error("start must be before end"));
        }
        if self.step <= 0 {
            return Err(TsdbError::query_error("step must be positive"));
        }

        let range_nanos = self.end - self.start;
        let estimated_points = (range_nanos / self.step) as usize + 1;
        if estimated_points > MAX_POINTS_PER_SERIES {
            return Err(TsdbError::query_error(format!(
                "range query would produce {} points per series, exceeding the limit of {}. Increase the step or reduce the time range",
                estimated_points, MAX_POINTS_PER_SERIES
            )));
        }

        Ok(())
    }

    pub fn effective_step(&self) -> i64 {
        let range_nanos = self.end - self.start;
        let min_step_needed = range_nanos / MAX_POINTS_PER_SERIES as i64;
        self.step.max(min_step_needed).max(1)
    }
}

impl QueryResponse {
    pub fn success(data: QueryResultData) -> Self {
        Self {
            status: "success".to_string(),
            data: Some(data),
            error: None,
            error_type: None,
            warnings: Vec::new(),
        }
    }

    pub fn error(error: String, error_type: String) -> Self {
        Self {
            status: "error".to_string(),
            data: None,
            error: Some(error),
            error_type: Some(error_type),
            warnings: Vec::new(),
        }
    }

    pub fn timeout() -> Self {
        Self::error("query timed out".to_string(), "timeout".to_string())
    }

    pub fn parse_error(msg: String) -> Self {
        Self::error(format!("parse error: {}", msg), "bad_data".to_string())
    }

    pub fn execution_error(msg: String) -> Self {
        Self::error(format!("execution error: {}", msg), "execution".to_string())
    }
}

impl From<QueryResult> for QueryResultData {
    fn from(result: QueryResult) -> Self {
        match result {
            QueryResult::Vector(vector) => {
                let result = vector
                    .data
                    .into_iter()
                    .map(|s| ResultItem {
                        metric: s.labels.0.into_iter().map(|l| (l.name, l.value)).collect(),
                        values: vec![(s.timestamp, s.value)],
                        value: Some((s.timestamp, s.value)),
                    })
                    .collect();
                QueryResultData {
                    resultType: "vector".to_string(),
                    result,
                }
            }
            QueryResult::Matrix(matrix) => {
                let result = matrix
                    .data
                    .into_iter()
                    .map(|ts| ResultItem {
                        metric: ts.labels.0.into_iter().map(|l| (l.name, l.value)).collect(),
                        values: ts
                            .values
                            .into_iter()
                            .collect(),
                        value: None,
                    })
                    .collect();
                QueryResultData {
                    resultType: "matrix".to_string(),
                    result,
                }
            }
            QueryResult::Scalar(scalar) => {
                let result = vec![ResultItem {
                    metric: std::collections::HashMap::new(),
                    values: vec![(scalar.timestamp, scalar.value)],
                    value: Some((scalar.timestamp, scalar.value)),
                }];
                QueryResultData {
                    resultType: "scalar".to_string(),
                    result,
                }
            }
            QueryResult::String(s) => {
                let result = vec![ResultItem {
                    metric: std::collections::HashMap::new(),
                    values: vec![(s.timestamp, 0.0)],
                    value: None,
                }];
                QueryResultData {
                    resultType: "string".to_string(),
                    result,
                }
            }
        }
    }
}
