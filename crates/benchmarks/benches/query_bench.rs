use criterion::{criterion_group, criterion_main, Criterion, BenchmarkId};
use rand::Rng;
use common::{Label, Sample, Timestamp, TimeSeries, TimeRange, LabelMatcher};

fn setup_test_data(n_series: usize, n_samples: usize) -> storage::StorageEngine {
    let mut engine = storage::StorageEngine::new(storage::StorageConfig::default());
    let mut rng = rand::thread_rng();

    for i in 0..n_series {
        let mut ts = TimeSeries::new(vec![
            Label::new("__name__", format!("metric_{}", i)),
            Label::new("instance", format!("host_{}", i % 10)),
            Label::new("region", format!("region_{}", i % 3)),
            Label::new("status", if i % 2 == 0 { "ok" } else { "error" }),
        ]);

        let now = common::current_timestamp();
        for j in 0..n_samples {
            let t = now - ((n_samples as i64 - j as i64) * 15_000_000_000);
            let v = rng.gen::<f64>() * 100.0;
            ts.add_sample(Sample::new(t, v));
        }

        engine.write_batch(&ts).unwrap();
    }

    engine
}

fn query_single_series(c: &mut Criterion) {
    let mut group = c.benchmark_group("query_single_series");

    for n_series in [10, 100, 1000].iter() {
        group.bench_with_input(
            BenchmarkId::new("exact_match", n_series),
            n_series,
            |b, &n_series| {
                let engine = setup_test_data(n_series, 100);
                b.iter(|| {
                    let time_range = TimeRange::new(
                        common::current_timestamp() - 3600_000_000_000,
                        common::current_timestamp(),
                        15_000_000_000,
                    );

                    let matchers = vec![
                        LabelMatcher::Equal("__name__".to_string(), "metric_0".to_string()),
                    ];

                    engine.query(&matchers, time_range)
                });
            },
        );
    }

    group.finish();
}

fn query_label_filter(c: &mut Criterion) {
    let mut group = c.benchmark_group("query_label_filter");

    for n_series in [10, 100, 1000].iter() {
        group.bench_with_input(
            BenchmarkId::new("label_filter", n_series),
            n_series,
            |b, &n_series| {
                let engine = setup_test_data(n_series, 100);
                b.iter(|| {
                    let time_range = TimeRange::new(
                        common::current_timestamp() - 3600_000_000_000,
                        common::current_timestamp(),
                        15_000_000_000,
                    );

                    let matchers = vec![
                        LabelMatcher::Equal("region".to_string(), "region_0".to_string()),
                        LabelMatcher::Equal("status".to_string(), "ok".to_string()),
                    ];

                    engine.query(&matchers, time_range)
                });
            },
        );
    }

    group.finish();
}

fn query_regex_filter(c: &mut Criterion) {
    let mut group = c.benchmark_group("query_regex_filter");

    for n_series in [10, 100, 1000].iter() {
        group.bench_with_input(
            BenchmarkId::new("regex_filter", n_series),
            n_series,
            |b, &n_series| {
                let engine = setup_test_data(n_series, 100);
                b.iter(|| {
                    let time_range = TimeRange::new(
                        common::current_timestamp() - 3600_000_000_000,
                        common::current_timestamp(),
                        15_000_000_000,
                    );

                    let matchers = vec![
                        LabelMatcher::RegexMatch("instance".to_string(), "host_[0-2]".to_string()),
                    ];

                    engine.query(&matchers, time_range)
                });
            },
        );
    }

    group.finish();
}

fn query_large_range(c: &mut Criterion) {
    let mut group = c.benchmark_group("query_large_range");

    for hours in [1, 6, 24].iter() {
        group.bench_with_input(
            BenchmarkId::new("large_range", hours),
            hours,
            |b, &hours| {
                let engine = setup_test_data(100, 1000);
                b.iter(|| {
                    let time_range = TimeRange::new(
                        common::current_timestamp() - hours as i64 * 3600_000_000_000,
                        common::current_timestamp(),
                        15_000_000_000,
                    );

                    let matchers = vec![
                        LabelMatcher::Equal("__name__".to_string(), "metric_0".to_string()),
                    ];

                    engine.query(&matchers, time_range)
                });
            },
        );
    }

    group.finish();
}

criterion_group!(
    query_bench,
    query_single_series,
    query_label_filter,
    query_regex_filter,
    query_large_range
);
criterion_main!(query_bench);
