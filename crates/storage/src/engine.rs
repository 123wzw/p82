use std::sync::Arc;

use arrow::record_batch::RecordBatch;

use common::{LabelMatcher, LabelSet, Result, Sample, SeriesId, TimeRange, Timestamp};
use inverted_index::InvertedIndex;

use crate::cold::{ColdStorage, ColdStorageConfig, MAX_ROWS_PER_QUERY};
use crate::hot::HotStorage;

#[derive(Debug, Clone)]
pub struct StorageEngineConfig {
    pub hot_window_nanos: i64,
    pub cold_config: ColdStorageConfig,
}

impl Default for StorageEngineConfig {
    fn default() -> Self {
        Self {
            hot_window_nanos: 6 * 3600 * 1_000_000_000,
            cold_config: ColdStorageConfig::default(),
        }
    }
}

pub struct StorageEngine {
    index: Arc<InvertedIndex>,
    hot: HotStorage,
    cold: ColdStorage,
    config: StorageEngineConfig,
}

impl StorageEngine {
    pub fn new(config: StorageEngineConfig) -> Self {
        let index = Arc::new(InvertedIndex::new());
        let hot = HotStorage::with_window(index.clone(), config.hot_window_nanos);
        let cold = ColdStorage::new(config.cold_config.clone());

        Self {
            index,
            hot,
            cold,
            config,
        }
    }

    pub fn index(&self) -> &Arc<InvertedIndex> {
        &self.index
    }

    pub fn hot(&self) -> &HotStorage {
        &self.hot
    }

    pub fn cold(&self) -> &ColdStorage {
        &self.cold
    }

    pub fn config(&self) -> &StorageEngineConfig {
        &self.config
    }

    pub fn write(&self, labels: &LabelSet, samples: &[Sample]) -> SeriesId {
        let series_id = self.index.add_series(labels);
        self.hot.write_batch(series_id, samples);
        series_id
    }

    pub fn write_single(&self, labels: &LabelSet, sample: &Sample) -> SeriesId {
        let series_id = self.index.add_series(labels);
        self.hot.write(series_id, sample);
        series_id
    }

    pub fn query(
        &self,
        matchers: &[LabelMatcher],
        time_range: &TimeRange,
    ) -> Result<Vec<(SeriesId, RecordBatch)>> {
        let mut results = self.hot.query_batch(matchers, time_range)?;
        let mut total_rows: usize = results.iter().map(|(_, b)| b.num_rows()).sum();

        if total_rows < MAX_ROWS_PER_QUERY {
            let series_ids: Vec<SeriesId> = self.index.match_series(matchers);
            if !series_ids.is_empty() {
                let cold_results = self.cold.query(&series_ids, time_range.start, time_range.end)?;
                for (sid, batch) in cold_results {
                    total_rows += batch.num_rows();
                    if total_rows > MAX_ROWS_PER_QUERY {
                        break;
                    }
                    results.push((sid, batch));
                }
            }
        }

        Ok(results)
    }

    pub fn query_hot(
        &self,
        matchers: &[LabelMatcher],
        time_range: &TimeRange,
    ) -> Result<Vec<(SeriesId, RecordBatch)>> {
        self.hot.query_batch(matchers, time_range)
    }

    pub fn query_cold(
        &self,
        matchers: &[LabelMatcher],
        time_range: &TimeRange,
    ) -> Result<Vec<(SeriesId, RecordBatch)>> {
        let series_ids: Vec<SeriesId> = self.index.match_series(matchers);
        self.cold.query(&series_ids, time_range.start, time_range.end)
    }

    pub fn get_series_labels(&self, series_id: SeriesId) -> Option<LabelSet> {
        self.index.get_series_labels(series_id)
    }

    pub fn series_count(&self) -> usize {
        self.index.series_count()
    }

    pub fn label_names(&self) -> Vec<String> {
        self.index.label_names()
    }

    pub fn label_values(&self, label_name: &str) -> Vec<String> {
        self.index.label_values(label_name)
    }

    pub fn flush_to_cold(&self, series_id: SeriesId) -> Result<()> {
        if let Some(data) = self.hot.read_all(series_id) {
            if !data.is_empty() {
                let timestamps: Vec<i64> = data.iter().map(|(ts, _)| *ts).collect();
                let values: Vec<f64> = data.iter().map(|(_, v)| *v).collect();
                let _ = self.cold.write_shard(series_id, &timestamps, &values)?;
            }
        }
        Ok(())
    }

    pub fn flush_all_to_cold(&self) -> Result<usize> {
        let all_data = self.hot.get_all_series_data();
        let mut count = 0;

        for (series_id, data) in all_data {
            if !data.is_empty() {
                let timestamps: Vec<i64> = data.iter().map(|(ts, _)| *ts).collect();
                let values: Vec<f64> = data.iter().map(|(_, v)| *v).collect();
                let _ = self.cold.write_shard(series_id, &timestamps, &values)?;
                count += 1;
            }
        }

        Ok(count)
    }

    pub fn evict_expired(&self, current_time: Timestamp) {
        self.hot.evict_expired(current_time);
    }
}

impl Default for StorageEngine {
    fn default() -> Self {
        Self::new(StorageEngineConfig::default())
    }
}
