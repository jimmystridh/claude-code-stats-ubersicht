use std::fs;
use std::path::PathBuf;
use std::process::Command;

use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

const USAGE_API_URL: &str = "https://api.anthropic.com/api/oauth/usage";
const CACHE_MAX_AGE_SECS: i64 = 4 * 60; // 4 minutes
const CACHE_FILE_NAME: &str = "claude-code-stats-cache.json";

const KEYCHAIN_SERVICE_NAMES: &[&str] = &[
    "Claude Code-credentials",
    "Claude Code-local-oauth-credentials",
    "Claude Code",
    "Claude Code-local-oauth",
];

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum WidgetPayload {
    Active { data: Box<ActivePayload> },
    Error { title: String, message: String },
}

#[derive(Serialize)]
struct ActivePayload {
    five_hour: Option<UsageWindow>,
    seven_day: Option<UsageWindow>,
    seven_day_sonnet: Option<UsageWindow>,
    seven_day_opus: Option<UsageWindow>,
    extra_usage: Option<ExtraUsage>,
    updated_at: String,
}

#[derive(Serialize, Clone)]
struct UsageWindow {
    utilization: f64,
    resets_at: Option<String>,
    resets_in_minutes: Option<f64>,
    usage_level: UsageLevel,
}

#[derive(Serialize, Clone)]
struct ExtraUsage {
    is_enabled: bool,
    monthly_limit: Option<f64>,
    used_credits: Option<f64>,
    utilization: Option<f64>,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum UsageLevel {
    Normal,
    Warn,
    Danger,
    Over,
}

#[derive(Debug, Deserialize, Serialize)]
struct ApiResponse {
    five_hour: Option<ApiWindow>,
    seven_day: Option<ApiWindow>,
    seven_day_sonnet: Option<ApiWindow>,
    seven_day_opus: Option<ApiWindow>,
    extra_usage: Option<ApiExtraUsage>,
}

#[derive(Debug, Deserialize, Serialize)]
struct CachedResponse {
    cached_at: String,
    response: ApiResponse,
}

#[derive(Debug, Deserialize, Serialize)]
struct ApiWindow {
    // API sometimes returns null for these fields; keep them optional to avoid decode errors
    utilization: Option<f64>,
    resets_at: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
struct ApiExtraUsage {
    is_enabled: bool,
    monthly_limit: Option<f64>,
    used_credits: Option<f64>,
    utilization: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct KeychainPayload {
    #[serde(rename = "claudeAiOauth")]
    claude_ai_oauth: Option<OAuthData>,
}

#[derive(Debug, Deserialize)]
struct OAuthData {
    #[serde(rename = "accessToken")]
    access_token: Option<String>,
}

fn main() {
    let payload = match run() {
        Ok(payload) => payload,
        Err(err) => {
            eprintln!("claude-code-stats error: {err:?}");
            WidgetPayload::Error {
                title: "Claude usage error".to_string(),
                message: err.to_string(),
            }
        }
    };

    match serde_json::to_string(&payload) {
        Ok(json) => println!("{json}"),
        Err(err) => {
            eprintln!("claude-code-stats serialization error: {err:?}");
            println!(
                "{{\"status\":\"error\",\"title\":\"claude-code-stats\",\"message\":\"serialization failure\"}}"
            );
        }
    }
}

fn run() -> Result<WidgetPayload> {
    let now = Utc::now();
    let (usage, cached_at) = get_usage_with_cache(now)?;

    let data = ActivePayload {
        five_hour: usage.five_hour.map(|w| to_usage_window(&w, now)),
        seven_day: usage.seven_day.map(|w| to_usage_window(&w, now)),
        seven_day_sonnet: usage.seven_day_sonnet.map(|w| to_usage_window(&w, now)),
        seven_day_opus: usage.seven_day_opus.map(|w| to_usage_window(&w, now)),
        extra_usage: usage.extra_usage.map(|e| ExtraUsage {
            is_enabled: e.is_enabled,
            monthly_limit: e.monthly_limit,
            used_credits: e.used_credits,
            utilization: e.utilization,
        }),
        updated_at: cached_at.to_rfc3339(),
    };

    Ok(WidgetPayload::Active {
        data: Box::new(data),
    })
}

fn get_cache_path() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join(CACHE_FILE_NAME)
}

fn get_usage_with_cache(now: DateTime<Utc>) -> Result<(ApiResponse, DateTime<Utc>)> {
    let cache_path = get_cache_path();

    if let Ok(contents) = fs::read_to_string(&cache_path) {
        if let Ok(cached) = serde_json::from_str::<CachedResponse>(&contents) {
            if let Some(cached_at) = parse_reset_time(&cached.cached_at) {
                let age = now.signed_duration_since(cached_at).num_seconds();
                if age < CACHE_MAX_AGE_SECS {
                    return Ok((cached.response, cached_at));
                }
            }
        }
    }

    let token = get_oauth_token()?;
    let usage = fetch_usage(&token)?;

    let cached = CachedResponse {
        cached_at: now.to_rfc3339(),
        response: usage,
    };

    if let Ok(json) = serde_json::to_string(&cached) {
        let _ = fs::write(&cache_path, json);
    }

    Ok((cached.response, now))
}

fn to_usage_window(api: &ApiWindow, now: DateTime<Utc>) -> UsageWindow {
    let utilization = api.utilization.unwrap_or(0.0);

    let reset_dt = api.resets_at.as_deref().and_then(parse_reset_time);

    let resets_in_minutes = reset_dt.map(|reset| {
        let delta = reset.signed_duration_since(now);
        (delta.num_seconds() as f64 / 60.0).max(0.0)
    });

    UsageWindow {
        utilization,
        resets_at: api.resets_at.clone(),
        resets_in_minutes,
        usage_level: usage_level(utilization),
    }
}

fn parse_reset_time(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

fn usage_level(percent: f64) -> UsageLevel {
    if percent >= 100.0 {
        UsageLevel::Over
    } else if percent >= 80.0 {
        UsageLevel::Danger
    } else if percent >= 60.0 {
        UsageLevel::Warn
    } else {
        UsageLevel::Normal
    }
}

fn get_oauth_token() -> Result<String> {
    let user = std::env::var("USER").unwrap_or_else(|_| "".to_string());

    for service in KEYCHAIN_SERVICE_NAMES {
        if let Ok(token) = read_keychain_entry(service, &user) {
            return Ok(token);
        }
    }

    Err(anyhow!(
        "Could not find Claude Code OAuth token in keychain. Ensure you're logged in via Claude Code."
    ))
}

fn read_keychain_entry(service: &str, user: &str) -> Result<String> {
    let output = Command::new("security")
        .args(["find-generic-password", "-a", user, "-s", service, "-w"])
        .output()?;

    if !output.status.success() {
        return Err(anyhow!("Keychain entry not found: {}", service));
    }

    let payload_str = String::from_utf8(output.stdout)?.trim().to_string();

    let payload: KeychainPayload = serde_json::from_str(&payload_str)
        .map_err(|e| anyhow!("Failed to parse keychain payload: {}", e))?;

    payload
        .claude_ai_oauth
        .and_then(|oauth| oauth.access_token)
        .ok_or_else(|| anyhow!("No access token in keychain payload"))
}

fn fetch_usage(token: &str) -> Result<ApiResponse> {
    let client = reqwest::blocking::Client::new();

    let response = client
        .get(USAGE_API_URL)
        .header("Authorization", format!("Bearer {}", token))
        .header("Accept", "application/json, text/plain, */*")
        .header("Content-Type", "application/json")
        .header("anthropic-version", "2023-06-01")
        .header(
            "anthropic-beta",
            "oauth-2025-04-20,fine-grained-tool-streaming-2025-05-14",
        )
        .header("anthropic-dangerous-direct-browser-access", "true")
        .timeout(std::time::Duration::from_secs(30))
        .send()?;

    let status = response.status();
    let body = response.text()?;

    if !status.is_success() {
        return Err(anyhow!(
            "API request failed with status {}: {}",
            status,
            body
        ));
    }

    let usage: ApiResponse = serde_json::from_str(&body)
        .map_err(|err| anyhow!("error decoding response body: {err}; body: {body}"))?;
    Ok(usage)
}
