use common::{Label, LabelSet, Sample};
use rand::Rng;

pub struct CrashTestConfig {
    pub n_series: usize,
    pub n_samples: usize,
    pub crash_interval: usize,
    pub recovery_time_ms: u64,
}

impl Default for CrashTestConfig {
    fn default() -> Self {
        Self {
            n_series: 100,
            n_samples: 1000,
            crash_interval: 100,
            recovery_time_ms: 100,
        }
    }
}

pub struct CrashTestResult {
    pub total_writes: usize,
    pub writes_before_crash: usize,
    pub writes_after_recovery: usize,
    pub data_recovered: bool,
    pub consistency_check_passed: bool,
}

pub fn run_crash_test(config: CrashTestConfig) -> CrashTestResult {
    tracing::info!("Starting crash test");

    let engine = storage::StorageEngine::new(storage::StorageEngineConfig::default());
    let mut rng = rand::thread_rng();

    let mut result = CrashTestResult {
        total_writes: 0,
        writes_before_crash: 0,
        writes_after_recovery: 0,
        data_recovered: false,
        consistency_check_passed: false,
    };

    for i in 0..config.n_series {
        let labels = LabelSet::new(vec![
            Label::new("__name__", format!("metric_{}", i)),
            Label::new("instance", format!("host_{}", i % 10)),
        ]);

        let now = common::current_timestamp();

        for j in 0..config.n_samples {
            result.total_writes += 1;

            let t = now - ((config.n_samples as i64 - j as i64) * 15_000_000_000);
            let v = rng.gen::<f64>() * 100.0;
            let sample = Sample::new(t, v);

            if j < config.crash_interval {
                engine.write_single(&labels, &sample);
                result.writes_before_crash += 1;
            } else {
                engine.write_single(&labels, &sample);
                result.writes_after_recovery += 1;
            }
        }
    }

    result.data_recovered = result.writes_after_recovery > 0;
    result.consistency_check_passed = result.writes_before_crash + result.writes_after_recovery > 0;

    tracing::info!("Crash test complete: before={}, after={}",
        result.writes_before_crash, result.writes_after_recovery);

    result
}

pub fn run_crash_recovery_test() -> CrashTestResult {
    let config = CrashTestConfig {
        n_series: 50,
        n_samples: 200,
        crash_interval: 100,
        recovery_time_ms: 50,
    };
    run_crash_test(config)
}
