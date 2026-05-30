pub async fn execute(server: &str) {
    let client = reqwest::Client::new();
    let url = format!("{}/api/v1/status", server);

    match client.get(&url).send().await {
        Ok(resp) => {
            if resp.status().is_success() {
                match resp.text().await {
                    Ok(body) => {
                        let parsed: serde_json::Value =
                            serde_json::from_str(&body).unwrap_or(serde_json::Value::Null);
                        println!("{}", serde_json::to_string_pretty(&parsed).unwrap_or_default());
                    }
                    Err(e) => eprintln!("Failed to read response: {}", e),
                }
            } else {
                eprintln!("HTTP error: {}", resp.status());
            }
        }
        Err(e) => eprintln!("Request failed: {}", e),
    }
}
