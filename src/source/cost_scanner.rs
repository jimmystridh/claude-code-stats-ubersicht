use std::collections::HashSet;
use std::path::PathBuf;

use chrono::Utc;
use serde::Deserialize;
use walkdir::WalkDir;

use crate::types::CostData;

#[derive(Debug, Deserialize)]
struct JournalEntry {
    #[serde(rename = "type")]
    entry_type: Option<String>,
    message: Option<MessageData>,
}

#[derive(Debug, Deserialize)]
struct MessageData {
    id: Option<String>,
    model: Option<String>,
    usage: Option<UsageData>,
}

#[derive(Debug, Deserialize)]
struct UsageData {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
}

struct TokenCosts {
    input_per_mtok: f64,
    output_per_mtok: f64,
    cache_write_per_mtok: f64,
    cache_read_per_mtok: f64,
}

fn model_costs(model: &str) -> TokenCosts {
    let lower = model.to_lowercase();
    if lower.contains("opus") {
        TokenCosts {
            input_per_mtok: 15.0,
            output_per_mtok: 75.0,
            cache_write_per_mtok: 18.75,
            cache_read_per_mtok: 1.50,
        }
    } else if lower.contains("haiku") {
        TokenCosts {
            input_per_mtok: 0.80,
            output_per_mtok: 4.0,
            cache_write_per_mtok: 1.0,
            cache_read_per_mtok: 0.08,
        }
    } else {
        // Default to Sonnet pricing
        TokenCosts {
            input_per_mtok: 3.0,
            output_per_mtok: 15.0,
            cache_write_per_mtok: 3.75,
            cache_read_per_mtok: 0.30,
        }
    }
}

fn scan_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = dirs::home_dir() {
        dirs.push(home.join(".claude").join("projects"));
    }
    if let Some(config) = dirs::config_dir() {
        dirs.push(config.join("claude").join("projects"));
    }
    dirs
}

pub fn scan_cost_data() -> Option<CostData> {
    let thirty_days_ago = Utc::now() - chrono::Duration::days(30);
    let cutoff_ts = thirty_days_ago.timestamp();

    let mut total_cost = 0.0;
    let mut models_seen = HashSet::new();
    let mut seen_ids = HashSet::new();

    for dir in scan_dirs() {
        if !dir.exists() {
            continue;
        }

        for entry in WalkDir::new(&dir)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }

            // Check file modification time as a quick filter
            if let Ok(meta) = path.metadata() {
                if let Ok(modified) = meta.modified() {
                    let mod_secs = modified
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs() as i64;
                    if mod_secs < cutoff_ts {
                        continue;
                    }
                }
            }

            if let Ok(contents) = std::fs::read_to_string(path) {
                for line in contents.lines() {
                    let entry: JournalEntry = match serde_json::from_str(line) {
                        Ok(e) => e,
                        Err(_) => continue,
                    };

                    if entry.entry_type.as_deref() != Some("assistant") {
                        continue;
                    }

                    let message = match entry.message {
                        Some(m) => m,
                        None => continue,
                    };

                    let usage = match message.usage {
                        Some(u) => u,
                        None => continue,
                    };

                    // Deduplicate by message ID
                    if let Some(id) = &message.id {
                        if !seen_ids.insert(id.clone()) {
                            continue;
                        }
                    }

                    let model_name = message.model.as_deref().unwrap_or("unknown");
                    models_seen.insert(model_name.to_string());

                    let costs = model_costs(model_name);
                    let input = usage.input_tokens.unwrap_or(0) as f64;
                    let output = usage.output_tokens.unwrap_or(0) as f64;
                    let cache_write = usage.cache_creation_input_tokens.unwrap_or(0) as f64;
                    let cache_read = usage.cache_read_input_tokens.unwrap_or(0) as f64;

                    total_cost += input * costs.input_per_mtok / 1_000_000.0;
                    total_cost += output * costs.output_per_mtok / 1_000_000.0;
                    total_cost += cache_write * costs.cache_write_per_mtok / 1_000_000.0;
                    total_cost += cache_read * costs.cache_read_per_mtok / 1_000_000.0;
                }
            }
        }
    }

    if total_cost == 0.0 && models_seen.is_empty() {
        return None;
    }

    let mut models: Vec<String> = models_seen.into_iter().collect();
    models.sort();

    Some(CostData {
        last_30d_cost_usd: Some((total_cost * 100.0).round() / 100.0),
        models,
    })
}
