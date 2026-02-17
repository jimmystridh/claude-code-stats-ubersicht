use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Result};

use crate::source::SourceError;
use crate::source::UsageSource;
use crate::types::{ApiResponse, CredentialsFile, KeychainPayload};

const USAGE_API_URL: &str = "https://api.anthropic.com/api/oauth/usage";

const KEYCHAIN_SERVICE_NAMES: &[&str] = &[
    "Claude Code-credentials",
    "Claude Code-local-oauth-credentials",
    "Claude Code",
    "Claude Code-local-oauth",
];

pub struct OauthSource;

impl UsageSource for OauthSource {
    fn name(&self) -> &'static str {
        "oauth_api"
    }

    fn try_fetch(&self) -> Result<ApiResponse, SourceError> {
        let token = get_oauth_token().map_err(SourceError::Failed)?;
        fetch_usage(&token).map_err(SourceError::Failed)
    }
}

fn get_oauth_token() -> Result<String> {
    // Try keychain first
    if let Some(token) = try_keychain_token() {
        return Ok(token);
    }

    // Try credentials file
    if let Some(token) = try_credentials_file_token()? {
        return Ok(token);
    }

    // Try delegated refresh via CLI
    if let Some(token) = try_delegated_refresh()? {
        return Ok(token);
    }

    Err(anyhow!(
        "Could not find OAuth token via keychain, credentials file, or delegated refresh"
    ))
}

fn try_keychain_token() -> Option<String> {
    let user = std::env::var("USER").unwrap_or_default();
    for service in KEYCHAIN_SERVICE_NAMES {
        if let Ok(token) = read_keychain_entry(service, &user) {
            return Some(token);
        }
    }
    None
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
        .map_err(|e| anyhow!("Failed to parse keychain payload: {e}"))?;

    payload
        .claude_ai_oauth
        .and_then(|oauth| oauth.access_token)
        .ok_or_else(|| anyhow!("No access token in keychain payload"))
}

fn credentials_file_path() -> Option<std::path::PathBuf> {
    dirs::home_dir().map(|h| h.join(".claude").join(".credentials.json"))
}

fn try_credentials_file_token() -> Result<Option<String>> {
    let path = match credentials_file_path() {
        Some(p) if p.exists() => p,
        _ => return Ok(None),
    };

    let contents = std::fs::read_to_string(&path)?;
    let creds: CredentialsFile = serde_json::from_str(&contents)
        .map_err(|e| anyhow!("Failed to parse credentials file: {e}"))?;

    let oauth = match creds.claude_ai_oauth {
        Some(o) => o,
        None => return Ok(None),
    };

    let token = match oauth.access_token {
        Some(t) => t,
        None => return Ok(None),
    };

    // Check expiry (expiresAt is milliseconds since epoch)
    if let Some(expires_at_ms) = oauth.expires_at {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        if expires_at_ms <= now_ms {
            eprintln!("claude-code-stats: credentials file token expired");
            return Ok(None);
        }
    }

    Ok(Some(token))
}

fn try_delegated_refresh() -> Result<Option<String>> {
    // Check claude CLI exists
    let which = Command::new("which").arg("claude").output()?;
    if !which.status.success() {
        return Ok(None);
    }

    eprintln!("claude-code-stats: attempting delegated token refresh via CLI");

    // Run `claude --version` to trigger a potential token refresh
    let _ = Command::new("claude")
        .arg("--version")
        .output();

    // Re-read credentials file after potential refresh
    try_credentials_file_token()
}

fn fetch_usage(token: &str) -> Result<ApiResponse> {
    let client = reqwest::blocking::Client::new();

    let response = client
        .get(USAGE_API_URL)
        .header("Authorization", format!("Bearer {token}"))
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
        return Err(anyhow!("API request failed with status {status}: {body}"));
    }

    let usage: ApiResponse = serde_json::from_str(&body)
        .map_err(|err| anyhow!("error decoding response body: {err}; body: {body}"))?;
    Ok(usage)
}
