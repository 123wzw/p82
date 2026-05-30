use common::{Label, LabelSet, Sample, TimeRange, LabelMatcher};
use rand::Rng;

pub struct NetworkTestConfig {
    pub n_series: usize,
    pub n_samples: usize,
    pub latency_ms: u64,
    pub packet_loss_rate: f64,
}

impl Default for NetworkTestConfig {
    fn default() -> Self {
        Self {
            n_series: 100,
            n_samples: 1000,
            latency_ms: 100,
            packet_loss_rate: 0.1,
        }
    }
}

pub struct NetworkTestResult {
    pub total_writes: usize,
    pub successful_writes: usize,
    pub lost_writes: usize,
    pub total_latency_ms: u64,
    pub average_latency_ms: f64,
    pub query_success_rate: f64,
}

pub fn run_network_latency_test(config: NetworkTestConfig) -> NetworkTestResult {
    tracing::info!("Starting network latency test with {}ms latency, {}% loss",
        config.latency_ms, config.packet_loss_rate * 100.0);

    let engine = storage::StorageEngine::new(storage::StorageEngineConfig::default());
    let mut rng = rand::thread_rng();

    let mut result = NetworkTestResult {
        total_writes: 0,
        successful_writes: 0,
        lost_writes: 0,
        total_latency_ms: 0,
        average_latency_ms: 0.0,
        query_success_rate: 0.0,
    };

    let mut total_latency = 0u64;

    for i in 0..config.n_series {
        let labels = LabelSet::new(vec![
            Label::new("__name__", format!("metric_{}", i)),
            Label::new("instance", format!("host_{}", i % 10)),
        ]);

        let now = common::current_timestamp();

        for j in 0..config.n_samples {
            result.total_writes += 1;

            if rng.gen::<f64>() < config.packet_loss_rate {
                result.lost_writes += 1;
                continue;
            }

            let latency = config.latency_ms + rng.gen_range(0..config.latency_ms);
            total_latency += latency;

            let t = now - ((config.n_samples as i64 - j as i64) * 15_000_000_000);
            let v = rng.gen::<f64>() * 100.0;
            let sample = Sample::new(t, v);

            engine.write_single(&labels, &sample);
            result.successful_writes += 1;
        }
    }

    result.total_latency_ms = total_latency;
    result.average_latency_ms = if result.successful_writes > 0 {
        total_latency as f64 / result.successful_writes as f64
    } else {
        0.0
    };

    let mut successful_queries = 0;
    let total_queries = 50;

    for i in 0..total_queries {
        let time_range = TimeRange::new(
            common::current_timestamp() - 3600_000_000_000,
            common::current_timestamp(),
            15_000_000_000,
        );

        let matchers = vec![
            LabelMatcher::Equal("__name__".to_string(), format!("metric_{}", i % config.n_series)),
        ];

        if engine.query(&matchers, &time_range).is_ok() {
            successful_queries += 1;
        }
    }

    result.query_success_rate = successful_queries as f64 / total_queries as f64;

    tracing::info!("Network test complete: success_rate={:.2}%, avg_latency={:.2}ms",
        result.query_success_rate * 100.0, result.average_latency_ms);

    result
}

pub fn run_high_latency_test() -> NetworkTestResult {
    let config = NetworkTestConfig {
        n_series: 50,
        n_samples: 500,
        latency_ms: 500,
        packet_loss_rate: 0.05,
    };
    run_network_latency_test(config)
}

pub fn run_high_loss_test() -> NetworkTestResult {
    let config = NetworkTestConfig {
        n_series: 50,
        n_samples: 500,
        latency_ms: 50,
        packet_loss_rate: 0.3,
    };
    run_network_latency_test(config)
}
