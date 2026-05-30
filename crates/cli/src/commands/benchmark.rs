use common::{Label, LabelSet, Sample, TimeRange, LabelMatcher};

pub async fn execute(samples: usize, series: usize, duration_secs: u64) {
    println!("Running benchmark...");
    println!("  Series count: {}", series);
    println!("  Samples per series: {}", samples);
    println!("  Duration: {} seconds", duration_secs);

    let start = std::time::Instant::now();

    let engine = storage::StorageEngine::new(storage::StorageEngineConfig::default());

    let mut all_sample_count = 0usize;
    let ingest_start = std::time::Instant::now();
    for i in 0..series {
        let labels = LabelSet::new(vec![
            Label::new("__name__", format!("metric_{}", i)),
            Label::new("instance", format!("host_{}", i % 10)),
            Label::new("region", format!("region_{}", i % 3)),
        ]);

        let now = common::current_timestamp();
        let mut sample_list = Vec::with_capacity(samples);
        for j in 0..samples {
            let t = now - ((samples as i64 - j as i64) * 15_000_000_000);
            let v = (i as f64 * 100.0) + (j as f64 * 0.1);
            sample_list.push(Sample::new(t, v));
        }
        all_sample_count += sample_list.len();
        engine.write(&labels, &sample_list);
    }
    let ingest_duration = ingest_start.elapsed();

    println!("\nIngestion Results:");
    println!("  Time: {:.2} ms", ingest_duration.as_secs_f64() * 1000.0);
    println!("  Samples: {}", all_sample_count);
    println!(
        "  Throughput: {:.0} samples/sec",
        all_sample_count as f64 / ingest_duration.as_secs_f64().max(0.001)
    );

    let query_start = std::time::Instant::now();
    for i in 0..10 {
        let time_range = TimeRange::new(
            common::current_timestamp() - 3600_000_000_000,
            common::current_timestamp(),
            15_000_000_000,
        );

        let label_matchers = vec![
            LabelMatcher::Equal("__name__".to_string(), format!("metric_{}", i % series)),
        ];

        match engine.query(&label_matchers, &time_range) {
            Ok(result) => {
                let _ = result;
            }
            Err(e) => eprintln!("Query error: {}", e),
        }
    }
    let query_duration = query_start.elapsed();

    println!("\nQuery Results (10 queries):");
    println!("  Time: {:.2} ms", query_duration.as_secs_f64() * 1000.0);
    println!(
        "  Average: {:.2} ms/query",
        query_duration.as_secs_f64() * 1000.0 / 10.0
    );

    println!("\nTotal time: {:.2} ms", start.elapsed().as_secs_f64() * 1000.0);
}
