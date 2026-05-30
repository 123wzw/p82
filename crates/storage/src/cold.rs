use std::collections::HashMap;
use std::sync::Arc;
use std::path::PathBuf;

use arrow::array::{Float64Array, Int64Array};
use arrow::datatypes::{DataType, Field, Schema, SchemaRef};
use arrow::record_batch::RecordBatch;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;
use serde::{Deserialize, Serialize};

use common::{Result, SeriesId, Timestamp, TsdbError};

pub const DEFAULT_SHARD_DURATION_NANOS: i64 = 3600 * 1_000_000_000;
pub const DEFAULT_PARQUET_COMPRESSION: &str = "snappy";
pub const MAX_ROWS_PER_QUERY: usize = 1_000_000;

#[derive(Debug, Clone)]
pub struct ColdStorageConfig {
    pub storage_path: PathBuf,
    pub shard_duration_nanos: i64,
    pub compression: String,
    pub max_shard_size_bytes: usize,
    pub s3_config: Option<S3Config>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct S3Config {
    pub bucket: String,
    pub region: String,
    pub endpoint: Option<String>,
    pub access_key: Option<String>,
    pub secret_key: Option<String>,
}

impl Default for ColdStorageConfig {
    fn default() -> Self {
        Self {
            storage_path: PathBuf::from("./cold_storage"),
            shard_duration_nanos: DEFAULT_SHARD_DURATION_NANOS,
            compression: DEFAULT_PARQUET_COMPRESSION.to_string(),
            max_shard_size_bytes: 256 * 1024 * 1024,
            s3_config: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShardMetadata {
    pub shard_id: String,
    pub series_id: SeriesId,
    pub start_time: Timestamp,
    pub end_time: Timestamp,
    pub row_count: usize,
    pub file_path: PathBuf,
    pub created_at: Timestamp,
    pub size_bytes: u64,
}

impl ShardMetadata {
    pub fn overlaps(&self, start: Timestamp, end: Timestamp) -> bool {
        self.start_time <= end && start <= self.end_time
    }
}

#[derive(Debug, Clone)]
pub struct ShardIndex {
    shards: Arc<parking_lot::RwLock<HashMap<SeriesId, Vec<ShardMetadata>>>>,
    storage_path: PathBuf,
}

impl ShardIndex {
    pub fn new(storage_path: PathBuf) -> Self {
        Self {
            shards: Arc::new(parking_lot::RwLock::new(HashMap::new())),
            storage_path,
        }
    }

    pub fn add_shard(&self, metadata: ShardMetadata) {
        let mut index = self.shards.write();
        index
            .entry(metadata.series_id)
            .or_default()
            .push(metadata);
    }

    pub fn get_shards(&self, series_id: SeriesId, start: Timestamp, end: Timestamp) -> Vec<ShardMetadata> {
        let index = self.shards.read();
        index
            .get(&series_id)
            .map(|shards| {
                shards
                    .iter()
                    .filter(|s| s.overlaps(start, end))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn get_all_shards(&self, series_id: SeriesId) -> Vec<ShardMetadata> {
        let index = self.shards.read();
        index.get(&series_id).cloned().unwrap_or_default()
    }

    pub fn series_count(&self) -> usize {
        self.shards.read().len()
    }

    pub fn total_shards(&self) -> usize {
        self.shards.read().values().map(|v| v.len()).sum()
    }
}

#[derive(Debug)]
pub struct ColdStorage {
    config: ColdStorageConfig,
    index: ShardIndex,
}

impl ColdStorage {
    pub fn new(config: ColdStorageConfig) -> Self {
        let index = ShardIndex::new(config.storage_path.clone());
        Self { config, index }
    }

    pub fn config(&self) -> &ColdStorageConfig {
        &self.config
    }

    pub fn index(&self) -> &ShardIndex {
        &self.index
    }

    pub fn write_shard(
        &self,
        series_id: SeriesId,
        timestamps: &[i64],
        values: &[f64],
    ) -> Result<ShardMetadata> {
        if timestamps.is_empty() {
            return Err(TsdbError::storage_error("Cannot write empty shard"));
        }

        let start_time = timestamps[0];
        let end_time = *timestamps.last().unwrap();

        let shard_id = format!("{}_{}_{}", series_id, start_time, end_time);
        let file_name = format!("{}.parquet", shard_id);
        let file_path = self.config.storage_path.join(file_name);

        if let Some(parent) = file_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| TsdbError::storage_error(format!("Failed to create directory: {}", e)))?;
        }

        let schema = time_series_schema();
        let timestamp_array = Int64Array::from(timestamps.to_vec());
        let value_array = Float64Array::from(values.to_vec());

        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(timestamp_array) as arrow::array::ArrayRef,
                Arc::new(value_array) as arrow::array::ArrayRef,
            ],
        )?;

        let compression = match self.config.compression.as_str() {
            "snappy" => Compression::SNAPPY,
            "gzip" => Compression::GZIP(Default::default()),
            "zstd" => Compression::ZSTD(Default::default()),
            "lz4" => Compression::LZ4,
            _ => Compression::UNCOMPRESSED,
        };

        let writer_props = WriterProperties::builder()
            .set_compression(compression)
            .build();

        let file = std::fs::File::create(&file_path)
            .map_err(|e| TsdbError::storage_error(format!("Failed to create file: {}", e)))?;

        let mut writer = ArrowWriter::try_new(file, batch.schema(), Some(writer_props))
            .map_err(|e| TsdbError::storage_error(format!("Failed to create Parquet writer: {}", e)))?;

        writer
            .write(&batch)
            .map_err(|e| TsdbError::storage_error(format!("Failed to write Parquet: {}", e)))?;

        writer
            .close()
            .map_err(|e| TsdbError::storage_error(format!("Failed to close Parquet writer: {}", e)))?;

        let size_bytes = std::fs::metadata(&file_path)
            .map(|m| m.len())
            .unwrap_or(0);

        let metadata = ShardMetadata {
            shard_id,
            series_id,
            start_time,
            end_time,
            row_count: timestamps.len(),
            file_path,
            created_at: common::current_timestamp(),
            size_bytes,
        };

        self.index.add_shard(metadata.clone());

        Ok(metadata)
    }

    pub fn read_shard(&self, metadata: &ShardMetadata) -> Result<RecordBatch> {
        let file = std::fs::File::open(&metadata.file_path)
            .map_err(|e| TsdbError::storage_error(format!("Failed to open file: {}", e)))?;

        let reader = ParquetRecordBatchReaderBuilder::try_new(file)
            .map_err(|e| TsdbError::storage_error(format!("Failed to create Parquet reader: {}", e)))?
            .build()
            .map_err(|e| TsdbError::storage_error(format!("Failed to build Parquet reader: {}", e)))?;

        let mut batches = Vec::new();
        for batch in reader {
            batches.push(batch.map_err(|e| {
                TsdbError::storage_error(format!("Failed to read batch: {}", e))
            })?);
        }

        if batches.len() == 1 {
            Ok(batches.into_iter().next().unwrap())
        } else {
            let schema = time_series_schema();
            let mut all_timestamps = Vec::new();
            let mut all_values = Vec::new();

            for batch in &batches {
                let timestamps = batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();
                let values = batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();

                for i in 0..batch.num_rows() {
                    all_timestamps.push(timestamps.value(i));
                    all_values.push(values.value(i));
                }
            }

            Ok(RecordBatch::try_new(
                schema,
                vec![
                    Arc::new(Int64Array::from(all_timestamps)) as arrow::array::ArrayRef,
                    Arc::new(Float64Array::from(all_values)) as arrow::array::ArrayRef,
                ],
            )?)
        }
    }

    pub fn read_shard_range(
        &self,
        metadata: &ShardMetadata,
        start: Timestamp,
        end: Timestamp,
    ) -> Result<RecordBatch> {
        let batch = self.read_shard(metadata)?;
        let timestamps = batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();
        let values = batch.column(1).as_any().downcast_ref::<Float64Array>().unwrap();

        let mut filtered_timestamps = Vec::new();
        let mut filtered_values = Vec::new();

        for i in 0..batch.num_rows() {
            let ts = timestamps.value(i);
            if ts >= start && ts <= end {
                filtered_timestamps.push(ts);
                filtered_values.push(values.value(i));
            }
        }

        let schema = time_series_schema();
        Ok(RecordBatch::try_new(
            schema,
            vec![
                Arc::new(Int64Array::from(filtered_timestamps)) as arrow::array::ArrayRef,
                Arc::new(Float64Array::from(filtered_values)) as arrow::array::ArrayRef,
            ],
        )?)
    }

    pub fn query(
        &self,
        series_ids: &[SeriesId],
        start: Timestamp,
        end: Timestamp,
    ) -> Result<Vec<(SeriesId, RecordBatch)>> {
        let mut results = Vec::new();
        let mut total_rows = 0usize;

        for series_id in series_ids {
            if total_rows >= MAX_ROWS_PER_QUERY {
                break;
            }
            let shards = self.index.get_shards(*series_id, start, end);
            for shard in shards {
                if total_rows >= MAX_ROWS_PER_QUERY {
                    break;
                }
                let batch = self.read_shard_range(&shard, start, end)?;
                let rows = batch.num_rows();
                if rows > 0 {
                    total_rows += rows;
                    results.push((*series_id, batch));
                }
            }
        }

        Ok(results)
    }

    pub fn delete_shard(&self, metadata: &ShardMetadata) -> Result<()> {
        if metadata.file_path.exists() {
            std::fs::remove_file(&metadata.file_path)
                .map_err(|e| TsdbError::storage_error(format!("Failed to delete file: {}", e)))?;
        }
        Ok(())
    }

    pub fn flush_to_s3(&self, metadata: &ShardMetadata) -> Result<()> {
        if let Some(s3_config) = &self.config.s3_config {
            let _ = s3_config;
            tracing::info!("Would upload shard {} to S3", metadata.shard_id);
        }
        Ok(())
    }
}

fn time_series_schema() -> SchemaRef {
    Arc::new(Schema::new(vec![
        Field::new("timestamp", DataType::Int64, false),
        Field::new("value", DataType::Float64, false),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cold_storage_write_read() {
        let temp_dir = std::env::temp_dir().join("tsdb_test_cold");
        let _ = std::fs::remove_dir_all(&temp_dir);

        let config = ColdStorageConfig {
            storage_path: temp_dir.clone(),
            ..Default::default()
        };

        let storage = ColdStorage::new(config);

        let timestamps = vec![1000i64, 2000, 3000, 4000, 5000];
        let values = vec![1.0f64, 2.0, 3.0, 4.0, 5.0];

        let metadata = storage.write_shard(1, &timestamps, &values).unwrap();
        assert_eq!(metadata.row_count, 5);
        assert_eq!(metadata.start_time, 1000);
        assert_eq!(metadata.end_time, 5000);

        let batch = storage.read_shard(&metadata).unwrap();
        assert_eq!(batch.num_rows(), 5);

        let filtered = storage.read_shard_range(&metadata, 2000, 4000).unwrap();
        assert_eq!(filtered.num_rows(), 3);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
