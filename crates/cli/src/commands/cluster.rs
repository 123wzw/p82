pub async fn info(server: &str) {
    let client = reqwest::Client::new();
    let url = format!("{}/api/v1/cluster/info", server);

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

pub async fn nodes(server: &str) {
    let client = reqwest::Client::new();
    let url = format!("{}/api/v1/cluster/nodes", server);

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

pub async fn shards(server: &str) {
    let client = reqwest::Client::new();
    let url = format!("{}/api/v1/cluster/shards", server);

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

pub async fn add_node(server: &str, node_id: &str, address: &str) {
    let client = reqwest::Client::new();
    let url = format!("{}/api/v1/cluster/nodes", server);

    let body = serde_json::json!({
        "node_id": node_id,
        "address": address,
    });

    match client.post(&url).json(&body).send().await {
        Ok(resp) => {
            if resp.status().is_success() {
                println!("Node {} added successfully", node_id);
            } else {
                eprintln!("HTTP error: {}", resp.status());
            }
        }
        Err(e) => eprintln!("Request failed: {}", e),
    }
}

pub async fn remove_node(server: &str, node_id: &str) {
    let client = reqwest::Client::new();
    let url = format!("{}/api/v1/cluster/nodes/{}", server, node_id);

    match client.delete(&url).send().await {
        Ok(resp) => {
            if resp.status().is_success() {
                println!("Node {} removed successfully", node_id);
            } else {
                eprintln!("HTTP error: {}", resp.status());
            }
        }
        Err(e) => eprintln!("Request failed: {}", e),
    }
}
