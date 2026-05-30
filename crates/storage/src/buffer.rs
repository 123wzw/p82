use std::sync::Arc;

use arrow::array::{Float64Array, Int64Array};
use arrow::datatypes::{DataType, Field, Schema, SchemaRef};
use arrow::record_batch::RecordBatch;
use parking_lot::RwLock;

use common::{Result, Sample, SeriesId, Timestamp};

pub const DEFAULT_BUFFER_CAPACITY: usize = 65536;
pub const DEFAULT_HOT_WINDOW_NANOS: i64 = 6 * 3600 * 1_000_000_000;

#[derive(Debug)]
pub struct CircularBuffer {
    timestamps: RwLock<Vec<Timestamp>>,
    values: RwLock<Vec<f64>>,
    capacity: usize,
    head: RwLock<usize>,
    count: RwLock<usize>,
    min_timestamp: RwLock<Option<Timestamp>>,
    max_timestamp: RwLock<Option<Timestamp>>,
}

impl CircularBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            timestamps: RwLock::new(Vec::with_capacity(capacity)),
            values: RwLock::new(Vec::with_capacity(capacity)),
            capacity,
            head: RwLock::new(0),
            count: RwLock::new(0),
            min_timestamp: RwLock::new(None),
            max_timestamp: RwLock::new(None),
        }
    }

    pub fn write(&self, timestamp: Timestamp, value: f64) {
        let mut head = self.head.write();
        let mut count = self.count.write();
        let mut timestamps = self.timestamps.write();
        let mut values = self.values.write();
        let mut min_ts = self.min_timestamp.write();
        let mut max_ts = self.max_timestamp.write();

        if timestamps.len() < self.capacity {
            timestamps.push(timestamp);
            values.push(value);
        } else {
            timestamps[*head] = timestamp;
            values[*head] = value;
        }

        *head = (*head + 1) % self.capacity;
        *count = (*count + 1).min(self.capacity);

        *min_ts = Some(min_ts.map_or(timestamp, |m| m.min(timestamp)));
        *max_ts = Some(max_ts.map_or(timestamp, |m| m.max(timestamp)));
    }

    pub fn write_batch(&self, samples: &[Sample]) {
        for sample in samples {
            self.write(sample.timestamp, sample.value);
        }
    }

    pub fn read(&self, start: Timestamp, end: Timestamp) -> Vec<(Timestamp, f64)> {
        let head = *self.head.read();
        let count = *self.count.read();
        let timestamps = self.timestamps.read();
        let values = self.values.read();

        let mut result = Vec::new();

        for i in 0..count {
            let idx = (head + self.capacity - count + i) % self.capacity.min(timestamps.len());
            if idx < timestamps.len() {
                let ts = timestamps[idx];
                if ts >= start && ts <= end {
                    result.push((ts, values[idx]));
                }
            }
        }

        result.sort_by_key(|(ts, _)| *ts);
        result
    }

    pub fn read_all(&self) -> Vec<(Timestamp, f64)> {
        let head = *self.head.read();
        let count = *self.count.read();
        let timestamps = self.timestamps.read();
        let values = self.values.read();

        let mut result = Vec::with_capacity(count);

        for i in 0..count {
            let idx = (head + self.capacity - count + i) % self.capacity.min(timestamps.len());
            if idx < timestamps.len() {
                result.push((timestamps[idx], values[idx]));
            }
        }

        result
    }

    pub fn read_batch(&self, start: Timestamp, end: Timestamp) -> Result<RecordBatch> {
        let data = self.read(start, end);
        let timestamps: Vec<i64> = data.iter().map(|(ts, _)| *ts).collect();
        let values: Vec<f64> = data.iter().map(|(_, v)| *v).collect();

        let schema = Arc::new(Schema::new(vec![
            Field::new("timestamp", DataType::Int64, false),
            Field::new("value", DataType::Float64, false),
        ]));

        Ok(RecordBatch::try_new(
            schema,
            vec![
                Arc::new(Int64Array::from(timestamps)) as arrow::array::ArrayRef,
                Arc::new(Float64Array::from(values)) as arrow::array::ArrayRef,
            ],
        )?)
    }

    pub fn len(&self) -> usize {
        *self.count.read()
    }

    pub fn is_empty(&self) -> bool {
        *self.count.read() == 0
    }

    pub fn min_timestamp(&self) -> Option<Timestamp> {
        *self.min_timestamp.read()
    }

    pub fn max_timestamp(&self) -> Option<Timestamp> {
        *self.max_timestamp.read()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn clear(&self) {
        self.timestamps.write().clear();
        self.values.write().clear();
        *self.head.write() = 0;
        *self.count.write() = 0;
        *self.min_timestamp.write() = None;
        *self.max_timestamp.write() = None;
    }
}

impl Default for CircularBuffer {
    fn default() -> Self {
        Self::new(DEFAULT_BUFFER_CAPACITY)
    }
}

#[derive(Debug)]
pub struct BufferPool {
    buffers: RwLock<std::collections::HashMap<SeriesId, Arc<CircularBuffer>>>,
    capacity: usize,
    window_nanos: i64,
}

impl BufferPool {
    pub fn new(capacity: usize, window_nanos: i64) -> Self {
        Self {
            buffers: RwLock::new(std::collections::HashMap::new()),
            capacity,
            window_nanos,
        }
    }

    pub fn get_or_create(&self, series_id: SeriesId) -> Arc<CircularBuffer> {
        self.buffers
            .write()
            .entry(series_id)
            .or_insert_with(|| Arc::new(CircularBuffer::new(self.capacity)))
            .clone()
    }

    pub fn get(&self, series_id: SeriesId) -> Option<Arc<CircularBuffer>> {
        self.buffers.read().get(&series_id).cloned()
    }

    pub fn series_count(&self) -> usize {
        self.buffers.read().len()
    }

    pub fn window_nanos(&self) -> i64 {
        self.window_nanos
    }

    pub fn evict_expired(&self, current_time: Timestamp) {
        let mut buffers = self.buffers.write();
        let cutoff = current_time - self.window_nanos;

        buffers.retain(|_, buffer| {
            buffer
                .max_timestamp()
                .map(|max_ts| max_ts >= cutoff)
                .unwrap_or(false)
        });
    }

    pub fn get_all_series_ids(&self) -> Vec<SeriesId> {
        self.buffers.read().keys().copied().collect()
    }
}

impl Default for BufferPool {
    fn default() -> Self {
        Self::new(DEFAULT_BUFFER_CAPACITY, DEFAULT_HOT_WINDOW_NANOS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_circular_buffer_basic() {
        let buffer = CircularBuffer::new(10);

        buffer.write(100, 1.0);
        buffer.write(200, 2.0);
        buffer.write(300, 3.0);

        assert_eq!(buffer.len(), 3);
        assert_eq!(buffer.min_timestamp(), Some(100));
        assert_eq!(buffer.max_timestamp(), Some(300));

        let data = buffer.read(150, 250);
        assert_eq!(data.len(), 1);
        assert_eq!(data[0], (200, 2.0));
    }

    #[test]
    fn test_circular_buffer_overflow() {
        let buffer = CircularBuffer::new(5);

        for i in 0..10 {
            buffer.write(i * 100, i as f64);
        }

        assert_eq!(buffer.len(), 5);
        let data = buffer.read_all();
        assert_eq!(data.len(), 5);
        assert_eq!(data[0], (500, 5.0));
        assert_eq!(data[4], (900, 9.0));
    }

    #[test]
    fn test_buffer_pool() {
        let pool = BufferPool::new(100, 3600 * 1_000_000_000);

        let buf1 = pool.get_or_create(1);
        buf1.write(100, 1.0);

        let buf2 = pool.get_or_create(2);
        buf2.write(200, 2.0);

        assert_eq!(pool.series_count(), 2);

        let buf1_again = pool.get_or_create(1);
        assert_eq!(buf1_again.len(), 1);
    }
}
