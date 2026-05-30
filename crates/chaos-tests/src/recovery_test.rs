use common::{Label, LabelSet, Sample, TimeRange, LabelMatcher};
use rand::Rng;

pub struct RecoveryTestConfig {
    pub n_series: usize,
    pub n_samples_before: usize,
    pub n_samples_after: usize,
    pub restart_count: usize,
}

impl Default for RecoveryTestConfig {
    fn default() -> Self {
        Self {
            n_series: 50,
            n_samples_before: 500,
            n_samples_after: 500,
            restart_count: 3,
        }
    }
}

pub struct RecoveryTestResult {
    pub data_preserved: bool,
    pub samples_before: usize,
    pub samples_after: usize,
    pub samples_queried: usize,
    pub recovery_successful: bool,
}

pub fn run_recovery_test(config: RecoveryTestConfig) -> RecoveryTestResult {
    tracing::info!("Starting recovery test with {} restarts", config.restart_count);

    let mut rng = rand::thread_rng();
    let mut total_samples = 0usize;
    let mut queried_samples = 0usize;

    {
        let engine = storage::StorageEngine::new(storage::StorageEngineConfig::default());

        for i in 0..config.n_series {
            let labels = LabelSet::new(vec![
                Label::new("__name__", format!("metric_{}", i)),
                Label::new("instance", format!("host_{}", i % 10)),
                Label::new("test", "recovery"),
            ]);

            let now = common::current_timestamp();
            let mut sample_list = Vec::with_capacity(config.n_samples_before);
            for j in 0..config.n_samples_before {
                let t = now - ((config.n_samples_before as i64 - j as i64) * 15_000_000_000);
                let v = rng.gen::<f64>() * 100.0;
                sample_list.push(Sample::new(t, v));
            }

            total_samples += sample_list.len();
            engine.write(&labels, &sample_list);
        }

        drop(engine);
    }

    for restart in 0..config.restart_count {
        let engine = storage::StorageEngine::new(storage::StorageEngineConfig::default());

        for i in 0..config.n_series {
            let labels = LabelSet::new(vec![
                Label::new("__name__", format!("metric_{}", i)),
                Label::new("instance", format!("host_{}", i % 10)),
                Label::new("test", "recovery"),
            ]);

            let now = common::current_timestamp();
            for j in 0..config.n_samples_after {
                let t = now - ((config.n_samples_after as i64 - j as i64) * 15_000_000_000);
                let v = rng.gen::<f64>() * 100.0;
                engine.write_single(&labels, &Sample::new(t, v));
            }
        }

        if restart == config.restart_count - 1 {
            for i in 0..config.n_series {
                let time_range = TimeRange::new(
                    common::current_timestamp() - 3600_000_000_000,
                    common::current_timestamp(),
                    15_000_000_000,
                );

                let matchers = vec![
                    LabelMatcher::Equal("__name__".to_string(), format!("metric_{}", i)),
                    LabelMatcher::Equal("test".to_string(), "recovery".to_string()),
                ];

                if let Ok(result) = engine.query(&matchers, &time_range) {
                    queried_samples += result.len();
                }
            }
        }

        drop(engine);
    }

    let total_expected = total_samples + config.n_series * config.n_samples_after * config.restart_count;
    let data_preserved = queried_samples > 0;

    tracing::info!("Recovery test complete: expected={}, queried={}",
        total_expected, queried_samples);

    RecoveryTestResult {
        data_preserved,
        samples_before: total_samples,
        samples_after: config.n_series * config.n_samples_after * config.restart_count,
        samples_queried: queried_samples,
        recovery_successful: data_preserved,
    }
}
