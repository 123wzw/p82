use criterion::{criterion_group, criterion_main, Criterion, BenchmarkId};
use rand::Rng;
use common::Label;

fn inverted_index_add(c: &mut Criterion) {
    let mut group = c.benchmark_group("inverted_index_add");

    for n_series in [100, 1000, 10000].iter() {
        group.bench_with_input(
            BenchmarkId::new("add_series", n_series),
            n_series,
            |b, &n_series| {
                b.iter(|| {
                    let mut index = inverted_index::InvertedIndex::new();
                    let mut rng = rand::thread_rng();

                    for i in 0..n_series {
                        let labels = vec![
                            Label::new("__name__", format!("metric_{}", i)),
                            Label::new("instance", format!("host_{}", rng.gen_range(0..100))),
                            Label::new("region", format!("region_{}", rng.gen_range(0..10))),
                            Label::new("status", if rng.gen_bool(0.5) { "ok" } else { "error" }),
                        ];
                        index.add_series(i, &labels);
                    }

                    index
                });
            },
        );
    }

    group.finish();
}

fn inverted_index_query(c: &mut Criterion) {
    let mut group = c.benchmark_group("inverted_index_query");

    let mut index = inverted_index::InvertedIndex::new();
    let mut rng = rand::thread_rng();

    for i in 0..10000 {
        let labels = vec![
            Label::new("__name__", format!("metric_{}", i)),
            Label::new("instance", format!("host_{}", rng.gen_range(0..100))),
            Label::new("region", format!("region_{}", rng.gen_range(0..10))),
            Label::new("status", if rng.gen_bool(0.5) { "ok" } else { "error" }),
        ];
        index.add_series(i, &labels);
    }

    group.bench_function("query_exact_match", |b| {
        b.iter(|| {
            let matchers = vec![
                common::LabelMatcher::Equal("__name__".to_string(), "metric_5000".to_string()),
            ];
            index.match_series(&matchers)
        });
    });

    group.bench_function("query_label_filter", |b| {
        b.iter(|| {
            let matchers = vec![
                common::LabelMatcher::Equal("region".to_string(), "region_0".to_string()),
            ];
            index.match_series(&matchers)
        });
    });

    group.bench_function("query_multi_filter", |b| {
        b.iter(|| {
            let matchers = vec![
                common::LabelMatcher::Equal("region".to_string(), "region_0".to_string()),
                common::LabelMatcher::Equal("status".to_string(), "ok".to_string()),
            ];
            index.match_series(&matchers)
        });
    });

    group.bench_function("query_regex", |b| {
        b.iter(|| {
            let matchers = vec![
                common::LabelMatcher::RegexMatch(
                    "instance".to_string(),
                    "host_([0-9]|1[0-9]|2[0-9])".to_string(),
                ),
            ];
            index.match_series(&matchers)
        });
    });

    group.finish();
}

fn inverted_index_snapshot(c: &mut Criterion) {
    let mut group = c.benchmark_group("inverted_index_snapshot");

    let mut index = inverted_index::InvertedIndex::new();
    let mut rng = rand::thread_rng();

    for i in 0..10000 {
        let labels = vec![
            Label::new("__name__", format!("metric_{}", i)),
            Label::new("instance", format!("host_{}", rng.gen_range(0..100))),
            Label::new("region", format!("region_{}", rng.gen_range(0..10))),
        ];
        index.add_series(i, &labels);
    }

    group.bench_function("snapshot_10000", |b| {
        b.iter(|| {
            index.snapshot();
        });
    });

    let snapshot = index.snapshot();
    group.bench_function("restore_10000", |b| {
        b.iter(|| {
            inverted_index::InvertedIndex::restore(&snapshot);
        });
    });

    group.finish();
}

criterion_group!(
    index_bench,
    inverted_index_add,
    inverted_index_query,
    inverted_index_snapshot
);
criterion_main!(index_bench);
