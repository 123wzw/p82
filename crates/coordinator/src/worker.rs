use std::collections::HashMap;

use common::{Result, TimeRange};
use query_engine::plan::PhysicalPlan;
use query_engine::context::ExecutionContext;

#[derive(Debug, Clone)]
pub struct WorkerConfig {
    pub worker_id: String,
    pub address: String,
    pub max_concurrent_tasks: usize,
    pub task_timeout_ms: u64,
}

impl Default for WorkerConfig {
    fn default() -> Self {
        Self {
            worker_id: generate_id(),
            address: "127.0.0.1:0".to_string(),
            max_concurrent_tasks: 10,
            task_timeout_ms: 30000,
        }
    }
}

#[derive(Debug, Clone)]
pub struct QueryTask {
    pub task_id: String,
    pub shard_ids: Vec<u32>,
    pub plan: PhysicalPlan,
    pub time_range: TimeRange,
    pub status: TaskStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskStatus {
    Pending,
    Running,
    Completed,
    Failed(String),
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct TaskResult {
    pub task_id: String,
    pub worker_id: String,
    pub status: TaskStatus,
    pub execution_time_ms: u64,
    pub rows_processed: u64,
}

pub struct WorkerManager {
    config: WorkerConfig,
    active_tasks: parking_lot::Mutex<HashMap<String, QueryTask>>,
    completed_tasks: parking_lot::Mutex<HashMap<String, TaskResult>>,
}

impl WorkerManager {
    pub fn new(config: WorkerConfig) -> Self {
        Self {
            config,
            active_tasks: parking_lot::Mutex::new(HashMap::new()),
            completed_tasks: parking_lot::Mutex::new(HashMap::new()),
        }
    }

    pub fn submit_task(&self, task: QueryTask) -> Result<String> {
        let mut active = self.active_tasks.lock();
        if active.len() >= self.config.max_concurrent_tasks {
            return Err(common::TsdbError::query_error(
                "Worker is at capacity",
            ));
        }
        let task_id = task.task_id.clone();
        active.insert(task_id.clone(), task);
        Ok(task_id)
    }

    pub fn cancel_task(&self, task_id: &str) -> bool {
        let mut active = self.active_tasks.lock();
        if let Some(task) = active.get_mut(task_id) {
            task.status = TaskStatus::Cancelled;
            true
        } else {
            false
        }
    }

    pub fn complete_task(&self, task_id: &str, result: TaskResult) {
        let mut active = self.active_tasks.lock();
        active.remove(task_id);
        let mut completed = self.completed_tasks.lock();
        completed.insert(task_id.to_string(), result);
    }

    pub fn fail_task(&self, task_id: &str, error: String) {
        let mut active = self.active_tasks.lock();
        if let Some(task) = active.get_mut(task_id) {
            task.status = TaskStatus::Failed(error);
        }
    }

    pub fn get_task_status(&self, task_id: &str) -> Option<TaskStatus> {
        let active = self.active_tasks.lock();
        if let Some(task) = active.get(task_id) {
            return Some(task.status.clone());
        }
        let completed = self.completed_tasks.lock();
        completed.get(task_id).map(|r| r.status.clone())
    }

    pub fn active_task_count(&self) -> usize {
        self.active_tasks.lock().len()
    }

    pub fn can_accept_tasks(&self) -> bool {
        self.active_tasks.lock().len() < self.config.max_concurrent_tasks
    }

    pub fn cleanup_completed(&self) {
        let mut completed = self.completed_tasks.lock();
        completed.clear();
    }

    pub fn get_worker_id(&self) -> &str {
        &self.config.worker_id
    }

    pub fn get_config(&self) -> &WorkerConfig {
        &self.config
    }
}

#[derive(Debug, Clone)]
pub struct TaskAssignment {
    pub task_id: String,
    pub worker_id: String,
    pub shard_ids: Vec<u32>,
    pub time_range: TimeRange,
}

pub struct TaskScheduler {
    task_counter: parking_lot::Mutex<u64>,
}

impl TaskScheduler {
    pub fn new() -> Self {
        Self {
            task_counter: parking_lot::Mutex::new(0),
        }
    }

    pub fn assign_tasks(
        &self,
        shards_by_node: &HashMap<String, Vec<u32>>,
        time_range: TimeRange,
    ) -> Vec<TaskAssignment> {
        let mut counter = self.task_counter.lock();
        shards_by_node
            .iter()
            .map(|(node_id, shard_ids)| {
                *counter += 1;
                TaskAssignment {
                    task_id: format!("task_{}", *counter),
                    worker_id: node_id.clone(),
                    shard_ids: shard_ids.clone(),
                    time_range,
                }
            })
            .collect()
    }

    pub fn generate_task_id(&self) -> String {
        let mut counter = self.task_counter.lock();
        *counter += 1;
        format!("task_{}", *counter)
    }
}

#[inline]
fn generate_id() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("{:032x}", now)
}
