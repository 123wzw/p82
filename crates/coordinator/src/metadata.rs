use std::collections::HashMap;

use common::{Result, Timestamp};

#[derive(Debug, Clone)]
pub struct ClusterMetadata {
    pub cluster_id: String,
    pub nodes: HashMap<String, NodeInfo>,
    pub shard_assignment: HashMap<u32, String>,
    pub version: u64,
}

#[derive(Debug, Clone)]
pub struct NodeInfo {
    pub node_id: String,
    pub address: String,
    pub status: NodeStatus,
    pub last_heartbeat: Timestamp,
    pub shards: Vec<u32>,
    pub metadata: NodeMetadata,
}

#[derive(Debug, Clone)]
pub struct NodeMetadata {
    pub cpu_cores: u32,
    pub memory_gb: u32,
    pub disk_gb: u32,
    pub role: NodeRole,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeStatus {
    Online,
    Offline,
    Draining,
    Maintenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeRole {
    Coordinator,
    Storage,
    Query,
    Mixed,
}

#[derive(Debug)]
pub struct MetadataStore {
    metadata: parking_lot::RwLock<ClusterMetadata>,
}

impl MetadataStore {
    pub fn new(cluster_id: String) -> Self {
        Self {
            metadata: parking_lot::RwLock::new(ClusterMetadata {
                cluster_id,
                nodes: HashMap::new(),
                shard_assignment: HashMap::new(),
                version: 0,
            }),
        }
    }

    pub fn register_node(&self, node: NodeInfo) -> Result<()> {
        let mut metadata = self.metadata.write();
        if metadata.nodes.contains_key(&node.node_id) {
            return Err(common::TsdbError::query_error(format!(
                "Node {} already registered",
                node.node_id
            )));
        }
        metadata.nodes.insert(node.node_id.clone(), node);
        metadata.version += 1;
        Ok(())
    }

    pub fn deregister_node(&self, node_id: &str) -> Result<()> {
        let mut metadata = self.metadata.write();
        if !metadata.nodes.contains_key(node_id) {
            return Err(common::TsdbError::query_error(format!(
                "Node {} not found",
                node_id
            )));
        }
        let removed_shards: Vec<u32> = metadata
            .shard_assignment
            .iter()
            .filter(|(_, assigned_node)| *assigned_node == node_id)
            .map(|(shard, _)| *shard)
            .collect();
        for shard in &removed_shards {
            metadata.shard_assignment.remove(shard);
        }
        metadata.nodes.remove(node_id);
        metadata.version += 1;
        Ok(())
    }

    pub fn update_node_status(&self, node_id: &str, status: NodeStatus) -> Result<()> {
        let mut metadata = self.metadata.write();
        if let Some(node) = metadata.nodes.get_mut(node_id) {
            node.status = status;
            node.last_heartbeat = common::current_timestamp();
            metadata.version += 1;
            Ok(())
        } else {
            Err(common::TsdbError::query_error(format!(
                "Node {} not found",
                node_id
            )))
        }
    }

    pub fn get_node(&self, node_id: &str) -> Option<NodeInfo> {
        self.metadata.read().nodes.get(node_id).cloned()
    }

    pub fn get_online_nodes(&self) -> Vec<NodeInfo> {
        self.metadata
            .read()
            .nodes
            .values()
            .filter(|n| n.status == NodeStatus::Online)
            .cloned()
            .collect()
    }

    pub fn get_storage_nodes(&self) -> Vec<NodeInfo> {
        self.metadata
            .read()
            .nodes
            .values()
            .filter(|n| {
                n.status == NodeStatus::Online
                    && (n.metadata.role == NodeRole::Storage
                        || n.metadata.role == NodeRole::Mixed)
            })
            .cloned()
            .collect()
    }

    pub fn assign_shard(&self, shard_id: u32, node_id: &str) -> Result<()> {
        let mut metadata = self.metadata.write();
        if !metadata.nodes.contains_key(node_id) {
            return Err(common::TsdbError::query_error(format!(
                "Node {} not found",
                node_id
            )));
        }
        metadata
            .shard_assignment
            .insert(shard_id, node_id.to_string());
        metadata.version += 1;
        Ok(())
    }

    pub fn get_shard_assignment(&self, shard_id: u32) -> Option<String> {
        self.metadata
            .read()
            .shard_assignment
            .get(&shard_id)
            .cloned()
    }

    pub fn get_version(&self) -> u64 {
        self.metadata.read().version
    }

    pub fn get_cluster_metadata(&self) -> ClusterMetadata {
        self.metadata.read().clone()
    }

    pub fn get_nodes_for_shards(
        &self,
        shard_ids: &[u32],
    ) -> HashMap<String, Vec<u32>> {
        let metadata = self.metadata.read();
        let mut result = HashMap::new();
        for shard_id in shard_ids {
            if let Some(node_id) = metadata.shard_assignment.get(shard_id) {
                result
                    .entry(node_id.clone())
                    .or_insert_with(Vec::new)
                    .push(*shard_id);
            }
        }
        result
    }
}
