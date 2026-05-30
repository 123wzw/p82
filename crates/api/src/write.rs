use common::{Sample, Label, Timestamp, Result, TsdbError};

#[derive(Debug, Clone)]
pub struct WriteRequest {
    pub timeseries: Vec<TimeSeriesWrite>,
}

#[derive(Debug, Clone)]
pub struct TimeSeriesWrite {
    pub labels: Vec<LabelPair>,
    pub samples: Vec<SamplePair>,
}

#[derive(Debug, Clone)]
pub struct LabelPair {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone)]
pub struct SamplePair {
    pub timestamp: Timestamp,
    pub value: f64,
}

#[derive(Debug, Clone)]
pub struct WriteResponse {
    pub success: bool,
    pub written: usize,
    pub error: Option<String>,
}

impl WriteRequest {
    pub fn new() -> Self {
        Self {
            timeseries: Vec::new(),
        }
    }

    pub fn add_timeseries(&mut self, labels: Vec<LabelPair>, samples: Vec<SamplePair>) {
        self.timeseries.push(TimeSeriesWrite { labels, samples });
    }

    pub fn validate(&self) -> Result<()> {
        if self.timeseries.is_empty() {
            return Err(TsdbError::query_error("No timeseries in write request"));
        }
        for (i, ts) in self.timeseries.iter().enumerate() {
            if ts.labels.is_empty() {
                return Err(TsdbError::query_error(format!(
                    "Timeseries {} has no labels",
                    i
                )));
            }
            if ts.samples.is_empty() {
                return Err(TsdbError::query_error(format!(
                    "Timeseries {} has no samples",
                    i
                )));
            }
            for label in &ts.labels {
                if !common::is_valid_label_name(&label.name) {
                    return Err(TsdbError::query_error(format!(
                        "Invalid label name: {}",
                        label.name
                    )));
                }
            }
        }
        Ok(())
    }

    pub fn total_samples(&self) -> usize {
        self.timeseries.iter().map(|ts| ts.samples.len()).sum()
    }
}

impl Default for WriteRequest {
    fn default() -> Self {
        Self::new()
    }
}

impl WriteResponse {
    pub fn success(written: usize) -> Self {
        Self {
            success: true,
            written,
            error: None,
        }
    }

    pub fn error(error: String) -> Self {
        Self {
            success: false,
            written: 0,
            error: Some(error),
        }
    }
}

impl From<LabelPair> for Label {
    fn from(pair: LabelPair) -> Self {
        Label::new(pair.name, pair.value)
    }
}

impl From<SamplePair> for Sample {
    fn from(pair: SamplePair) -> Self {
        Sample::new(pair.timestamp, pair.value)
    }
}
