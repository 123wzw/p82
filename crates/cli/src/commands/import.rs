pub async fn execute(
    server: &str,
    file: &str,
    format: &str,
    _batch_size: usize,
) {
    println!("Importing data from {} (format: {})", file, format);

    match format {
        "otlp" => import_otlp(server, file, _batch_size).await,
        "csv" => import_csv(server, file, _batch_size).await,
        "json" => import_json(server, file, _batch_size).await,
        other => {
            eprintln!("Unsupported format: {}", other);
            println!("Supported formats: otlp, csv, json");
        }
    }
}

async fn import_otlp(server: &str, file: &str, batch_size: usize) {
    println!(
        "Would import OTLP data from {} to {} with batch size {}",
        file, server, batch_size
    );
}

async fn import_csv(server: &str, file: &str, batch_size: usize) {
    println!(
        "Would import CSV data from {} to {} with batch size {}",
        file, server, batch_size
    );
}

async fn import_json(server: &str, file: &str, batch_size: usize) {
    println!(
        "Would import JSON data from {} to {} with batch size {}",
        file, server, batch_size
    );
}
