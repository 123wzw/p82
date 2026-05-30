use criterion::{criterion_group, criterion_main, Criterion, BenchmarkId};
use rand::Rng;
use common::{Label, Sample, Timestamp, TimeSeries};

fn ingest_single_series(c: &mut Criterion) {
    let mut group = c.benchmark_group("ingest_single_series");

    for n_samples in [100, 1000, 10000].iter() {
        group.bench_with_input(
            BenchmarkId::new("single_series", n_samples),
            n_samples,
            |b, &n_samples| {
                b.iter(|| {
                    let mut engine = storage::StorageEngine::new(storage::StorageConfig::default());
                    let mut ts = TimeSeries::new(vec![
                        Label::new("__name__", "test_metric"),
                        Label::new("instance", "test_host"),
                    ]);

                    let now = common::current_timestamp();
                    for i in 0..n_samples {
                        let t = now - ((n_samples as i64 - i as i64) * 15_000_000_000);
                        let v = i as f64;
                        ts.add_sample(Sample::new(t, v));
                    }

                    engine.write_batch(&ts)
                });
            },
        );
    }

    group.finish();
}

fn ingest_multiple_series(c: &mut Criterion) {
    let mut group = c.benchmark_group("ingest_multiple_series");

    for n_series in [10, 100, 1000].iter() {
        group.bench_with_input(
            BenchmarkId::new("multiple_series", n_series),
            n_series,
            |b, &n_series| {
                b.iter(|| {
                    let mut engine = storage::StorageEngine::new(storage::StorageConfig::default());
                    let mut rng = rand::thread_rng();

                    for i in 0..n_series {
                        let mut ts = TimeSeries::new(vec![
                            Label::new("__name__", format!("metric_{}", i)),
                            Label::new("instance", format!("host_{}", rng.gen_range(0..10))),
                            Label::new("region", format!("region_{}", rng.gen_range(0..3))),
                        ]);

                        let now = common::current_timestamp();
                        for j in 0..100 {
                            let t = now - ((100 - j) * 15_000_000_000);
                            let v = rng.gen::<f64>() * 100.0;
                            ts.add_sample(Sample::new(t, v));
                        }

                        engine.write_batch(&ts).unwrap();
                    }
                });
            },
        );
    }

    group.finish();
}

fn ingest_high_cardinality(c: &mut Criterion) {
    let mut group = c.benchmark_group("ingest_high_cardinality");

    for n_labels in [5, 10, 20].iter() {
        group.bench_with_input(
            BenchmarkId::new("high_cardinality", n_labels),
            n_labels,
            |b, &n_labels| {
                b.iter(|| {
                    let mut engine = storage::StorageEngine::new(storage::StorageConfig::default());
                    let mut labels = vec![Label::new("__name__", "test_metric")];

                    for i in 0..n_labels {
                        labels.push(Label::new(
                            format!("label_{}", i),
                            format!("value_{}", i),
                        ));
                    }

                    let mut ts = TimeSeries::new(labels);
                    let now = common::current_timestamp();
                    for i in 0..100 {
                        let t = now - ((100 - i) * 15_000_000_000);
                        ts.add_sample(Sample::new(t, i as f64));
                    }

                    engine.write_batch(&ts)
                });
            },
        );
    }

    group.finish();
}

criterion_group!(
    ingest_bench,
    ingest_single_series,
    ingest_multiple_series,
    ingest_high_cardinality
);
criterion_main!(ingest_bench);
