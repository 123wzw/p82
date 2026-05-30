use common::{Timestamp, TimeRange};

pub async fn execute(
    server: &str,
    query: String,
    start: Option<i64>,
    end: Option<i64>,
    step: i64,
    time: Option<i64>,
    timeout: Option<u64>,
) {
    if start.is_some() && end.is_some() {
        let time_range = TimeRange::new(start.unwrap(), end.unwrap(), step);
        let response = query_range(server, &query, time_range, timeout).await;
        match response {
            Ok(data) => print_query_result(&data),
            Err(e) => eprintln!("Error: {}", e),
        }
    } else {
        let query_time = time.unwrap_or_else(common::current_timestamp);
        let response = query_instant(server, &query, query_time, timeout).await;
        match response {
            Ok(data) => print_query_result(&data),
            Err(e) => eprintln!("Error: {}", e),
        }
    }
}

async fn query_instant(
    server: &str,
    query: &str,
    time: Timestamp,
    timeout: Option<u64>,
) -> Result<String, String> {
    let client = reqwest::Client::new();
    let mut params = vec![
        ("query", query.to_string()),
        ("time", time.to_string()),
    ];
    if let Some(ms) = timeout {
        params.push(("timeout", format!("{}ms", ms)));
    }

    let url = format!("{}/api/v1/query", server);
    let response = client
        .get(&url)
        .query(&params)
        .send()
        .await
        .map_err(|e| format!("Request failed: {}", e))?;

    if response.status().is_success() {
        let body = response
            .text()
            .await
            .map_err(|e| format!("Failed to read response: {}", e))?;
        Ok(body)
    } else {
        Err(format!("HTTP error: {}", response.status()))
    }
}

async fn query_range(
    server: &str,
    query: &str,
    time_range: TimeRange,
    timeout: Option<u64>,
) -> Result<String, String> {
    let client = reqwest::Client::new();
    let mut params = vec![
        ("query", query.to_string()),
        ("start", time_range.start.to_string()),
        ("end", time_range.end.to_string()),
        ("step", time_range.step.to_string()),
    ];
    if let Some(ms) = timeout {
        params.push(("timeout", format!("{}ms", ms)));
    }

    let url = format!("{}/api/v1/query_range", server);
    let response = client
        .get(&url)
        .query(&params)
        .send()
        .await
        .map_err(|e| format!("Request failed: {}", e))?;

    if response.status().is_success() {
        let body = response
            .text()
            .await
            .map_err(|e| format!("Failed to read response: {}", e))?;
        Ok(body)
    } else {
        Err(format!("HTTP error: {}", response.status()))
    }
}

fn print_query_result(json: &str) {
    let parsed: serde_json::Value =
        serde_json::from_str(json).unwrap_or(serde_json::Value::Null);

    println!("{}", serde_json::to_string_pretty(&parsed).unwrap_or_default());
}
