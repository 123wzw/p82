use std::collections::HashMap;

use common::{Result, Timestamp};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShardId(pub u32);

impl ShardId {
    pub fn new(id: u32) -> Self {
        ShardId(id)
    }

    pub fn from_series_id(series_id: u64, shard_count: u32) -> Self {
        ShardId((series_id % shard_count as u64) as u32)
    }
}

impl std::fmt::Display for ShardId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "shard_{}", self.0)
    }
}

#[derive(Debug, Clone)]
pub struct ShardMetadata {
    pub shard_id: ShardId,
    pub min_series_id: u64,
    pub max_series_id: u64,
    pub start_time: Timestamp,
    pub end_time: Timestamp,
    pub row_count: u64,
    pub is_hot: bool,
}

#[derive(Debug)]
pub struct ShardManager {
    shards: HashMap<ShardId, ShardInfo>,
    shard_count: u32,
}

#[derive(Debug)]
struct ShardInfo {
    metadata: ShardMetadata,
    status: ShardStatus,
    node_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShardStatus {
    Active,
    Migrating,
    Inactive,
    Failed,
}

impl ShardManager {
    pub fn new(shard_count: u32) -> Self {
        let mut shards = HashMap::new();
        for id in 0..shard_count {
            let shard_id = ShardId::new(id);
            shards.insert(
                shard_id,
                ShardInfo {
                    metadata: ShardMetadata {
                        shard_id,
                        min_series_id: id as u64,
                        max_series_id: id as u64 + 1000000,
                        start_time: 0,
                        end_time: 0,
                        row_count: 0,
                        is_hot: true,
                    },
                    status: ShardStatus::Active,
                    node_id: None,
                },
            );
        }

        Self {
            shards,
            shard_count,
        }
    }

    pub fn get_shard_for_series(&self, series_id: u64) -> ShardId {
        ShardId::from_series_id(series_id, self.shard_count)
    }

    pub fn get_shard_metadata(&self, shard_id: ShardId) -> Option<ShardMetadata> {
        self.shards.get(&shard_id).map(|info| info.metadata.clone())
    }

    pub fn get_shard_status(&self, shard_id: ShardId) -> Option<ShardStatus> {
        self.shards.get(&shard_id).map(|info| info.status.clone())
    }

    pub fn get_shard_node(&self, shard_id: ShardId) -> Option<String> {
        self.shards.get(&shard_id).and_then(|info| info.node_id.clone())
    }

    pub fn assign_shard_to_node(&mut self, shard_id: ShardId, node_id: String) -> Result<()> {
        if let Some(info) = self.shards.get_mut(&shard_id) {
            info.node_id = Some(node_id);
            Ok(())
        } else {
            Err(common::TsdbError::query_error(format!(
                "Shard {} not found",
                shard_id
            )))
        }
    }

    pub fn update_shard_status(&mut self, shard_id: ShardId, status: ShardStatus) -> Result<()> {
        if let Some(info) = self.shards.get_mut(&shard_id) {
            info.status = status;
            Ok(())
        } else {
            Err(common::TsdbError::query_error(format!(
                "Shard {} not found",
                shard_id
            )))
        }
    }

    pub fn get_active_shards(&self) -> Vec<ShardId> {
        self.shards
            .values()
            .filter(|info| info.status == ShardStatus::Active)
            .map(|info| info.metadata.shard_id)
            .collect()
    }

    pub fn get_shards_for_node(&self, node_id: &str) -> Vec<ShardId> {
        self.shards
            .values()
            .filter(|info| info.node_id.as_deref() == Some(node_id))
            .map(|info| info.metadata.shard_id)
            .collect()
    }

    pub fn shard_count(&self) -> u32 {
        self.shard_count
    }

    pub fn update_row_count(&mut self, shard_id: ShardId, count: u64) {
        if let Some(info) = self.shards.get_mut(&shard_id) {
            info.metadata.row_count = count;
        }
    }
}
