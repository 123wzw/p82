use std::sync::Arc;

use arrow::record_batch::RecordBatch;
use parking_lot::RwLock;

use common::{Result, Sample, SeriesId, TimeRange, Timestamp};
use inverted_index::InvertedIndex;

use crate::buffer::{BufferPool, DEFAULT_BUFFER_CAPACITY, DEFAULT_HOT_WINDOW_NANOS, CircularBuffer};

#[derive(Debug)]
pub struct HotStorage {
    buffers: BufferPool,
    index: Arc<InvertedIndex>,
    window_nanos: i64,
    last_eviction: RwLock<Timestamp>,
}

impl HotStorage {
    pub fn new(index: Arc<InvertedIndex>) -> Self {
        Self {
            buffers: BufferPool::new(DEFAULT_BUFFER_CAPACITY, DEFAULT_HOT_WINDOW_NANOS),
            index,
            window_nanos: DEFAULT_HOT_WINDOW_NANOS,
            last_eviction: RwLock::new(0),
        }
    }

    pub fn with_window(index: Arc<InvertedIndex>, window_nanos: i64) -> Self {
        Self {
            buffers: BufferPool::new(DEFAULT_BUFFER_CAPACITY, window_nanos),
            index,
            window_nanos,
            last_eviction: RwLock::new(0),
        }
    }

    pub fn write(&self, series_id: SeriesId, sample: &Sample) {
        let buffer = self.buffers.get_or_create(series_id);
        buffer.write(sample.timestamp, sample.value);
    }

    pub fn write_batch(&self, series_id: SeriesId, samples: &[Sample]) {
        let buffer = self.buffers.get_or_create(series_id);
        buffer.write_batch(samples);
    }

    pub fn read(&self, series_id: SeriesId, start: Timestamp, end: Timestamp) -> Option<Vec<(Timestamp, f64)>> {
        let buffer = self.buffers.get(series_id)?;
        Some(buffer.read(start, end))
    }

    pub fn read_batch(&self, series_id: SeriesId, start: Timestamp, end: Timestamp) -> Option<RecordBatch> {
        let buffer = self.buffers.get(series_id)?;
        buffer.read_batch(start, end).ok()
    }

    pub fn read_all(&self, series_id: SeriesId) -> Option<Vec<(Timestamp, f64)>> {
        let buffer = self.buffers.get(series_id)?;
        Some(buffer.read_all())
    }

    pub fn query(&self, matchers: &[common::LabelMatcher], time_range: &TimeRange) -> Result<Vec<(SeriesId, Vec<(Timestamp, f64)>)>> {
        let series_ids = self.index.match_series(matchers);

        let mut results = Vec::new();
        for series_id in series_ids {
            if let Some(data) = self.read(series_id, time_range.start, time_range.end) {
                if !data.is_empty() {
                    results.push((series_id, data));
                }
            }
        }

        Ok(results)
    }

    pub fn query_batch(&self, matchers: &[common::LabelMatcher], time_range: &TimeRange) -> Result<Vec<(SeriesId, RecordBatch)>> {
        let series_ids = self.index.match_series(matchers);

        let mut results = Vec::new();
        for series_id in series_ids {
            if let Some(batch) = self.read_batch(series_id, time_range.start, time_range.end) {
                if batch.num_rows() > 0 {
                    results.push((series_id, batch));
                }
            }
        }

        Ok(results)
    }

    pub fn series_count(&self) -> usize {
        self.buffers.series_count()
    }

    pub fn get_buffer(&self, series_id: SeriesId) -> Option<Arc<CircularBuffer>> {
        self.buffers.get(series_id)
    }

    pub fn window_nanos(&self) -> i64 {
        self.window_nanos
    }

    pub fn evict_expired(&self, current_time: Timestamp) {
        let mut last = self.last_eviction.write();
        if current_time - *last > 60 * 1_000_000_000 {
            self.buffers.evict_expired(current_time);
            *last = current_time;
        }
    }

    pub fn get_all_series_data(&self) -> Vec<(SeriesId, Vec<(Timestamp, f64)>)> {
        let series_ids = self.buffers.get_all_series_ids();
        series_ids
            .into_iter()
            .filter_map(|id| {
                self.read_all(id).map(|data| (id, data))
            })
            .collect()
    }

    pub fn total_points(&self) -> usize {
        let series_ids = self.buffers.get_all_series_ids();
        series_ids
            .iter()
            .filter_map(|id| self.buffers.get(*id))
            .map(|buf| buf.len())
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::{Label, LabelMatcher, LabelSet, TimeRange};

    #[test]
    fn test_hot_storage_write_read() {
        let index = Arc::new(InvertedIndex::new());
        let storage = HotStorage::new(index);

        let labels = LabelSet::new(vec![
            Label::new("__name__", "test_metric"),
            Label::new("host", "server1"),
        ]);
        let series_id = index.add_series(&labels);

        storage.write(series_id, &Sample::new(1000, 1.0));
        storage.write(series_id, &Sample::new(2000, 2.0));
        storage.write(series_id, &Sample::new(3000, 3.0));

        let data = storage.read(series_id, 1500, 2500).unwrap();
        assert_eq!(data.len(), 1);
        assert_eq!(data[0].1, 2.0);
    }

    #[test]
    fn test_hot_storage_query() {
        let index = Arc::new(InvertedIndex::new());
        let storage = HotStorage::new(index);

        let labels1 = LabelSet::new(vec![
            Label::new("__name__", "cpu_usage"),
            Label::new("host", "server1"),
        ]);
        let id1 = index.add_series(&labels1);

        let labels2 = LabelSet::new(vec![
            Label::new("__name__", "cpu_usage"),
            Label::new("host", "server2"),
        ]);
        let id2 = index.add_series(&labels2);

        storage.write(id1, &Sample::new(1000, 50.0));
        storage.write(id2, &Sample::new(1000, 80.0));

        let matchers = vec![
            LabelMatcher::Equal("__name__".to_string(), "cpu_usage".to_string()),
        ];
        let time_range = TimeRange::new(0, 2000, 0);

        let results = storage.query(&matchers, &time_range).unwrap();
        assert_eq!(results.len(), 2);
    }
}
