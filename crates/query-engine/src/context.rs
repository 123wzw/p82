use std::collections::HashMap;
use std::sync::Arc;

use common::{TimeRange, Timestamp};

#[derive(Debug, Clone)]
pub struct ExecutionContext {
    pub start_time: Timestamp,
    pub end_time: Timestamp,
    pub step: Timestamp,
    pub query_time: Timestamp,
    pub options: ExecutionOptions,
    pub metrics: Arc<ExecutionMetrics>,
}

impl ExecutionContext {
    pub fn new(time_range: TimeRange, query_time: Timestamp) -> Self {
        Self {
            start_time: time_range.start,
            end_time: time_range.end,
            step: time_range.step,
            query_time,
            options: ExecutionOptions::default(),
            metrics: Arc::new(ExecutionMetrics::default()),
        }
    }

    pub fn instant(query_time: Timestamp) -> Self {
        Self {
            start_time: query_time,
            end_time: query_time,
            step: 0,
            query_time,
            options: ExecutionOptions::default(),
            metrics: Arc::new(ExecutionMetrics::default()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExecutionOptions {
    pub max_points_per_series: usize,
    pub timeout_ms: u64,
    pub enable_parallel: bool,
    pub parallelism: usize,
    pub lookback_delta: Timestamp,
    pub data_source: DataSource,
}

impl Default for ExecutionOptions {
    fn default() -> Self {
        Self {
            max_points_per_series: 11000,
            timeout_ms: 30000,
            enable_parallel: true,
            parallelism: num_cpus::get(),
            lookback_delta: 5 * 60 * 1_000_000_000,
            data_source: DataSource::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataSource {
    Auto,
    HotOnly,
    ColdOnly,
}

#[derive(Debug, Default)]
pub struct ExecutionMetrics {
    pub series_read: std::sync::atomic::AtomicUsize,
    pub points_read: std::sync::atomic::AtomicUsize,
    pub rows_processed: std::sync::atomic::AtomicUsize,
    pub execution_time_ns: std::sync::atomic::AtomicI64,
}

impl ExecutionMetrics {
    pub fn record_series_read(&self, count: usize) {
        self.series_read
            .fetch_add(count, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn record_points_read(&self, count: usize) {
        self.points_read
            .fetch_add(count, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn record_rows_processed(&self, count: usize) {
        self.rows_processed
            .fetch_add(count, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn record_execution_time(&self, duration_ns: i64) {
        self.execution_time_ns
            .fetch_add(duration_ns, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> MetricsSnapshot {
        MetricsSnapshot {
            series_read: self.series_read.load(std::sync::atomic::Ordering::Relaxed),
            points_read: self.points_read.load(std::sync::atomic::Ordering::Relaxed),
            rows_processed: self
                .rows_processed
                .load(std::sync::atomic::Ordering::Relaxed),
            execution_time_ns: self
                .execution_time_ns
                .load(std::sync::atomic::Ordering::Relaxed),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricsSnapshot {
    pub series_read: usize,
    pub points_read: usize,
    pub rows_processed: usize,
    pub execution_time_ns: i64,
}

impl std::fmt::Display for MetricsSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "series_read={}, points_read={}, rows_processed={}, execution_time={}ms",
            self.series_read,
            self.points_read,
            self.rows_processed,
            self.execution_time_ns / 1_000_000
        )
    }
}

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct QueryPlannerContext {
    pub available_nodes: Vec<NodeInfo>,
    pub shard_mapping: HashMap<u32, Vec<u64>>,
    pub hot_data_window: Timestamp,
    pub cold_data_retention: Timestamp,
}

#[derive(Debug, Clone)]
pub struct NodeInfo {
    pub id: u64,
    pub address: String,
    pub is_healthy: bool,
    pub available_cores: usize,
    pub available_memory_bytes: u64,
}
