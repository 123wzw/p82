use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use arrow::array::{Float64Array, Int64Array};
use arrow::datatypes::{DataType, Field, Schema, SchemaRef};
use serde::{Deserialize, Serialize};

pub type Timestamp = i64;
pub type Value = f64;
pub type LabelName = String;
pub type LabelValue = String;
pub type SeriesId = u64;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Label {
    pub name: LabelName,
    pub value: LabelValue,
}

impl Label {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct LabelSet(pub Vec<Label>);

impl LabelSet {
    pub fn new(labels: Vec<Label>) -> Self {
        let mut sorted = labels;
        sorted.sort_by(|a, b| a.name.cmp(&b.name));
        Self(sorted)
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|l| l.name == name)
            .map(|l| l.value.as_str())
    }

    pub fn metric_name(&self) -> Option<&str> {
        self.get("__name__")
    }

    pub fn to_map(&self) -> HashMap<String, String> {
        self.0
            .iter()
            .map(|l| (l.name.clone(), l.value.clone()))
            .collect()
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.hash(&mut hasher);
        hasher.finish()
    }
}

impl Hash for LabelSet {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for label in &self.0 {
            label.name.hash(state);
            label.value.hash(state);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Sample {
    pub timestamp: Timestamp,
    pub value: Value,
}

impl Sample {
    pub fn new(timestamp: Timestamp, value: Value) -> Self {
        Self { timestamp, value }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TimeSeries {
    pub labels: LabelSet,
    pub samples: Vec<Sample>,
}

impl TimeSeries {
    pub fn new(labels: LabelSet, samples: Vec<Sample>) -> Self {
        Self { labels, samples }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum QueryResult {
    Vector(VectorResult),
    Matrix(MatrixResult),
    Scalar(ScalarResult),
    String(StringResult),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VectorResult {
    pub data: Vec<VectorSample>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VectorSample {
    pub labels: LabelSet,
    pub timestamp: Timestamp,
    pub value: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatrixResult {
    pub data: Vec<MatrixSeries>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatrixSeries {
    pub labels: LabelSet,
    pub values: Vec<(Timestamp, Value)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScalarResult {
    pub timestamp: Timestamp,
    pub value: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StringResult {
    pub timestamp: Timestamp,
    pub value: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct TimeRange {
    pub start: Timestamp,
    pub end: Timestamp,
    pub step: Timestamp,
}

impl TimeRange {
    pub fn new(start: Timestamp, end: Timestamp, step: Timestamp) -> Self {
        Self { start, end, step }
    }

    pub fn contains(&self, ts: Timestamp) -> bool {
        ts >= self.start && ts <= self.end
    }

    pub fn points(&self) -> usize {
        if self.step <= 0 {
            return 1;
        }
        ((self.end - self.start) / self.step) as usize + 1
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SeriesBatch {
    pub series_id: SeriesId,
    pub timestamps: Arc<Int64Array>,
    pub values: Arc<Float64Array>,
}

impl SeriesBatch {
    pub fn new(series_id: SeriesId, timestamps: Arc<Int64Array>, values: Arc<Float64Array>) -> Self {
        Self {
            series_id,
            timestamps,
            values,
        }
    }

    pub fn len(&self) -> usize {
        self.timestamps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

pub fn time_series_schema() -> SchemaRef {
    Arc::new(Schema::new(vec![
        Field::new("timestamp", DataType::Int64, false),
        Field::new("value", DataType::Float64, false),
    ]))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum LabelMatcher {
    Equal(LabelName, LabelValue),
    NotEqual(LabelName, LabelValue),
    RegexMatch(LabelName, String),
    RegexNoMatch(LabelName, String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StorageNode {
    pub id: NodeId,
    pub address: String,
    pub status: NodeStatus,
}

pub type NodeId = u64;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum NodeStatus {
    Healthy,
    Unhealthy,
    Degraded,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterMetadata {
    pub nodes: Vec<StorageNode>,
    pub shard_count: u32,
    pub replication_factor: u32,
}
