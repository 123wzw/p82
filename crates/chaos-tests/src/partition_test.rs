use common::{Label, LabelSet, Sample, TimeRange, LabelMatcher};
use rand::Rng;

pub struct PartitionTestConfig {
    pub n_series: usize,
    pub n_samples: usize,
    pub partition_interval_ms: u64,
    pub recovery_time_ms: u64,
}

impl Default for PartitionTestConfig {
    fn default() -> Self {
        Self {
            n_series: 100,
            n_samples: 1000,
            partition_interval_ms: 1000,
            recovery_time_ms: 500,
        }
    }
}

pub struct PartitionTestResult {
    pub total_writes: usize,
    pub successful_writes: usize,
    pub failed_writes: usize,
    pub total_queries: usize,
    pub successful_queries: usize,
    pub failed_queries: usize,
    pub data_consistent: bool,
}

pub fn run_partition_test(config: PartitionTestConfig) -> PartitionTestResult {
    tracing::info!("Starting partition test with {} series, {} samples", config.n_series, config.n_samples);

    let engine = storage::StorageEngine::new(storage::StorageEngineConfig::default());
    let mut rng = rand::thread_rng();

    let mut result = PartitionTestResult {
        total_writes: 0,
        successful_writes: 0,
        failed_writes: 0,
        total_queries: 0,
        successful_queries: 0,
        failed_queries: 0,
        data_consistent: true,
    };

    for i in 0..config.n_series {
        let labels = LabelSet::new(vec![
            Label::new("__name__", format!("metric_{}", i)),
            Label::new("instance", format!("host_{}", i % 10)),
            Label::new("region", format!("region_{}", i % 3)),
        ]);

        let now = common::current_timestamp();
        let mut partitioned = false;

        for j in 0..config.n_samples {
            result.total_writes += 1;

            if j > 0 && j % (config.n_samples / 10) == 0 {
                partitioned = !partitioned;
                if partitioned {
                    tracing::debug!("Simulating partition at sample {}", j);
                } else {
                    tracing::debug!("Recovery at sample {}", j);
                }
            }

            if partitioned && rng.gen_bool(0.3) {
                result.failed_writes += 1;
                continue;
            }

            let t = now - ((config.n_samples as i64 - j as i64) * 15_000_000_000);
            let v = rng.gen::<f64>() * 100.0;
            let sample = Sample::new(t, v);

            engine.write_single(&labels, &sample);
            result.successful_writes += 1;
        }
    }

    for i in 0..config.n_series {
        result.total_queries += 1;

        let time_range = TimeRange::new(
            common::current_timestamp() - 3600_000_000_000,
            common::current_timestamp(),
            15_000_000_000,
        );

        let matchers = vec![
            LabelMatcher::Equal("__name__".to_string(), format!("metric_{}", i)),
        ];

        match engine.query(&matchers, &time_range) {
            Ok(_) => result.successful_queries += 1,
            Err(_) => result.failed_queries += 1,
        }
    }

    tracing::info!("Partition test complete: writes={}/{}, queries={}/{}",
        result.successful_writes, result.total_writes,
        result.successful_queries, result.total_queries);

    result
}

pub fn run_rapid_partition_test() -> PartitionTestResult {
    let config = PartitionTestConfig {
        n_series: 50,
        n_samples: 500,
        partition_interval_ms: 100,
        recovery_time_ms: 50,
    };
    run_partition_test(config)
}
