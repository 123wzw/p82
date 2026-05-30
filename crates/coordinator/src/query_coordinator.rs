use std::collections::HashMap;
use std::pin::Pin;
use std::sync::Arc;

use common::{Result, TimeRange, Timestamp};
use futures::Stream;
use query_engine::plan::PhysicalPlan;
use query_engine::executor::QueryExecutor;
use query_engine::context::ExecutionContext;
use optimizer::QueryPlanner;
use storage::StorageEngine;
use promql_parser;

#[derive(Debug, Clone)]
pub struct QueryCoordinatorConfig {
    pub max_concurrent_queries: usize,
    pub query_timeout_ms: u64,
    pub enable_distributed: bool,
    pub shard_count: u32,
}

impl Default for QueryCoordinatorConfig {
    fn default() -> Self {
        Self {
            max_concurrent_queries: 100,
            query_timeout_ms: 30000,
            enable_distributed: false,
            shard_count: 1,
        }
    }
}

pub type QueryResultStream<'a> =
    Pin<Box<dyn Stream<Item = Result<common::QueryResult>> + Send + 'a>>;

pub struct QueryCoordinator {
    config: QueryCoordinatorConfig,
    planner: QueryPlanner,
    executor: QueryExecutor,
    storage: Arc<StorageEngine>,
    active_queries: Arc<parking_lot::Mutex<HashMap<String, QueryStatus>>>,
}

#[derive(Debug, Clone)]
pub struct QueryStatus {
    pub id: String,
    pub query: String,
    pub start_time: Timestamp,
    pub state: QueryState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryState {
    Running,
    Completed,
    Failed(String),
    Cancelled,
}

impl QueryCoordinator {
    pub fn new(config: QueryCoordinatorConfig, storage: Arc<StorageEngine>) -> Self {
        let planner = QueryPlanner::new();
        let executor = QueryExecutor::new(num_cpus::get())
            .with_storage(storage.clone());

        Self {
            config,
            planner,
            executor,
            storage,
            active_queries: Arc::new(parking_lot::Mutex::new(HashMap::new())),
        }
    }

    pub async fn execute_query(
        &self,
        query: &str,
        time_range: TimeRange,
    ) -> Result<common::QueryResult> {
        let query_id = format!("{:x}", std::time::Instant::now().elapsed().as_nanos());

        {
            let mut queries = self.active_queries.lock();
            if queries.len() >= self.config.max_concurrent_queries {
                return Err(common::TsdbError::query_error(
                    "Too many concurrent queries",
                ));
            }
            queries.insert(
                query_id.clone(),
                QueryStatus {
                    id: query_id.clone(),
                    query: query.to_string(),
                    start_time: common::current_timestamp(),
                    state: QueryState::Running,
                },
            );
        }

        let result = self
            .execute_query_internal(query, time_range)
            .await;

        {
            let mut queries = self.active_queries.lock();
            if let Some(status) = queries.get_mut(&query_id) {
                status.state = match &result {
                    Ok(_) => QueryState::Completed,
                    Err(e) => QueryState::Failed(e.to_string()),
                };
            }
        }

        result
    }

    pub async fn execute_query_streaming<'a>(
        &'a self,
        query: &'a str,
        time_range: TimeRange,
        chunk_size_nanos: Option<i64>,
    ) -> Result<QueryResultStream<'a>> {
        let expr = promql_parser::parse(query)
            .map_err(|e| common::TsdbError::query_error(format!("Parse error: {}", e)))?;

        let plan = self.planner.plan(&expr, time_range.clone());

        let context = query_engine::context::ExecutionContext::new(
            time_range.clone(),
            common::current_timestamp(),
        );

        let chunk_size = chunk_size_nanos.unwrap_or(3600 * 1_000_000_000);
        let chunks = QueryExecutor::split_time_range(
            time_range,
            chunk_size,
        );

        let mut plans = Vec::with_capacity(chunks.len());
        for chunk in chunks {
            let pruned = self.planner.apply_time_range_pruning(
                plan.clone(),
                chunk.start,
                chunk.end,
            );
            plans.push(pruned);
        }

        Ok(self.executor.execute_streaming(plans, context))
    }

    async fn execute_query_internal(
        &self,
        query: &str,
        time_range: TimeRange,
    ) -> Result<common::QueryResult> {
        let expr = promql_parser::parse(query)
            .map_err(|e| common::TsdbError::query_error(format!("Parse error: {}", e)))?;

        let plan = self.planner.plan(&expr, time_range);

        let context = ExecutionContext::new(time_range, common::current_timestamp());

        self.executor
            .execute(plan, context)
            .await
            .map_err(|e| common::TsdbError::query_error(format!("Execution error: {}", e)))
    }

    pub fn cancel_query(&self, query_id: &str) -> bool {
        let mut queries = self.active_queries.lock();
        if let Some(status) = queries.get_mut(query_id) {
            status.state = QueryState::Cancelled;
            true
        } else {
            false
        }
    }

    pub fn get_query_status(&self, query_id: &str) -> Option<QueryStatus> {
        self.active_queries.lock().get(query_id).cloned()
    }

    pub fn active_query_count(&self) -> usize {
        self.active_queries
            .lock()
            .values()
            .filter(|s| s.state == QueryState::Running)
            .count()
    }

    pub fn cleanup_completed(&self) {
        let mut queries = self.active_queries.lock();
        queries.retain(|_, status| status.state == QueryState::Running);
    }

    pub fn split_query_by_time(
        &self,
        plan: &PhysicalPlan,
        num_splits: usize,
    ) -> Vec<PhysicalPlan> {
        if num_splits <= 1 {
            return vec![plan.clone()];
        }

        let time_range = self.extract_time_range(plan);
        if time_range.is_none() {
            return vec![plan.clone()];
        }

        let tr = time_range.unwrap();
        let range = tr.end - tr.start;
        let step = range / num_splits as i64;

        (0..num_splits)
            .map(|i| {
                let start = tr.start + i as i64 * step;
                let end = if i == num_splits - 1 {
                    tr.end
                } else {
                    start + step
                };
                self.planner
                    .apply_time_range_pruning(plan.clone(), start, end)
            })
            .collect()
    }

    fn extract_time_range(&self, plan: &PhysicalPlan) -> Option<TimeRange> {
        match plan {
            PhysicalPlan::Scan(scan) => scan.time_range,
            PhysicalPlan::Filter(filter) => self.extract_time_range(&filter.input),
            PhysicalPlan::Aggregate(agg) => self.extract_time_range(&agg.input),
            PhysicalPlan::Binary(bin) => self.extract_time_range(&bin.left),
            PhysicalPlan::Function(func) => {
                func.input.iter().find_map(|p| self.extract_time_range(p))
            }
            _ => None,
        }
    }

    pub fn estimate_query_cost(&self, plan: &PhysicalPlan) -> f64 {
        self.planner.estimate_cost(plan)
    }
}
