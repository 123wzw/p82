use criterion::{criterion_group, criterion_main, Criterion, BenchmarkId};

fn parse_simple_query(c: &mut Criterion) {
    let mut group = c.benchmark_group("parse_simple_query");

    let queries = vec![
        "metric",
        "metric{instance=\"localhost\"}",
        "metric{instance=~\"host.*\"}",
        "metric{region=\"us-east\", status=\"ok\"}",
    ];

    for query in queries.iter() {
        group.bench_with_input(
            BenchmarkId::from_parameter(query),
            query,
            |b, query| {
                b.iter(|| {
                    promql_parser::parse(query).unwrap();
                });
            },
        );
    }

    group.finish();
}

fn parse_binary_expr(c: &mut Criterion) {
    let mut group = c.benchmark_group("parse_binary_expr");

    let queries = vec![
        "metric_a + metric_b",
        "metric_a - metric_b",
        "metric_a * metric_b",
        "metric_a / metric_b",
        "metric_a > 0",
        "metric_a == metric_b",
        "metric_a and metric_b",
        "metric_a or metric_b",
        "metric_a unless metric_b",
    ];

    for query in queries.iter() {
        group.bench_with_input(
            BenchmarkId::from_parameter(query),
            query,
            |b, query| {
                b.iter(|| {
                    promql_parser::parse(query).unwrap();
                });
            },
        );
    }

    group.finish();
}

fn parse_aggregate(c: &mut Criterion) {
    let mut group = c.benchmark_group("parse_aggregate");

    let queries = vec![
        "sum(metric)",
        "avg(metric) by (instance)",
        "max(metric) without (region)",
        "count(metric{status=\"ok\"})",
        "topk(10, metric)",
        "quantile(0.95, metric)",
    ];

    for query in queries.iter() {
        group.bench_with_input(
            BenchmarkId::from_parameter(query),
            query,
            |b, query| {
                b.iter(|| {
                    promql_parser::parse(query).unwrap();
                });
            },
        );
    }

    group.finish();
}

fn parse_functions(c: &mut Criterion) {
    let mut group = c.benchmark_group("parse_functions");

    let queries = vec![
        "rate(metric[5m])",
        "irate(metric[5m])",
        "increase(metric[5m])",
        "delta(metric[1h])",
        "deriv(metric[5m])",
        "sum_over_time(metric[1h])",
        "abs(metric)",
        "ceil(metric)",
        "floor(metric)",
        "sqrt(metric)",
    ];

    for query in queries.iter() {
        group.bench_with_input(
            BenchmarkId::from_parameter(query),
            query,
            |b, query| {
                b.iter(|| {
                    promql_parser::parse(query).unwrap();
                });
            },
        );
    }

    group.finish();
}

fn parse_complex_query(c: &mut Criterion) {
    let mut group = c.benchmark_group("parse_complex_query");

    let queries = vec![
        "sum(rate(http_requests_total{status=\"200\"}[5m])) by (instance)",
        "histogram_quantile(0.99, sum(rate(http_request_duration_seconds_bucket[5m])) by (le))",
        "metric_a / on(instance) metric_b",
        "sum by (cluster) (rate(http_requests_total[5m])) * on(cluster) group_left() sum by (cluster) (cpu_usage)",
        "absent(metric{instance=\"nonexistent\"})",
    ];

    for query in queries.iter() {
        group.bench_with_input(
            BenchmarkId::from_parameter(query),
            query,
            |b, query| {
                b.iter(|| {
                    promql_parser::parse(query).unwrap();
                });
            },
        );
    }

    group.finish();
}

criterion_group!(
    parser_bench,
    parse_simple_query,
    parse_binary_expr,
    parse_aggregate,
    parse_functions,
    parse_complex_query
);
criterion_main!(parser_bench);
