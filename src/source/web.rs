use anyhow::{anyhow, Result};
use serde::Deserialize;

use crate::source::SourceError;
use crate::source::UsageSource;
use crate::types::{ApiExtraUsage, ApiResponse, ApiWindow};

pub struct WebSource;

impl UsageSource for WebSource {
    fn name(&self) -> &'static str {
        "web_api"
    }

    fn try_fetch(&self) -> Result<ApiResponse, SourceError> {
        let session_key = get_session_key().map_err(|e| SourceError::NotAvailable(e.to_string()))?;
        fetch_web_usage(&session_key).map_err(SourceError::Failed)
    }
}

fn get_session_key() -> Result<String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let options = cookie_scoop::GetCookiesOptions::new("https://claude.ai")
        .names(vec!["sessionKey".into()])
        .mode(cookie_scoop::CookieMode::First);

    let result = rt.block_on(cookie_scoop::get_cookies(options));

    let cookie = result
        .cookies
        .into_iter()
        .find(|c| c.name == "sessionKey")
        .ok_or_else(|| anyhow!("sessionKey cookie not found in any browser"))?;

    if !cookie.value.starts_with("sk-ant-") {
        return Err(anyhow!("sessionKey cookie has unexpected format"));
    }

    Ok(cookie.value)
}

#[derive(Debug, Deserialize)]
struct Organization {
    uuid: String,
    capabilities: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct WebUsageWindow {
    utilization: Option<f64>,
    resets_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct WebUsageResponse {
    five_hour: Option<WebUsageWindow>,
    seven_day: Option<WebUsageWindow>,
    seven_day_opus: Option<WebUsageWindow>,
}

#[derive(Debug, Deserialize)]
struct OverageSpendLimit {
    is_enabled: bool,
    monthly_credit_limit: Option<f64>,
    used_credits: Option<f64>,
}

fn build_client(session_key: &str) -> reqwest::blocking::Client {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(
        reqwest::header::COOKIE,
        reqwest::header::HeaderValue::from_str(&format!("sessionKey={session_key}"))
            .unwrap_or_else(|_| reqwest::header::HeaderValue::from_static("")),
    );
    headers.insert(
        reqwest::header::ACCEPT,
        reqwest::header::HeaderValue::from_static("application/json"),
    );
    headers.insert(
        reqwest::header::CONTENT_TYPE,
        reqwest::header::HeaderValue::from_static("application/json"),
    );

    reqwest::blocking::Client::builder()
        .default_headers(headers)
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .expect("failed to build HTTP client")
}

fn fetch_org_id(client: &reqwest::blocking::Client) -> Result<String> {
    let resp = client
        .get("https://claude.ai/api/organizations")
        .send()?;

    let status = resp.status();
    let body = resp.text()?;

    if !status.is_success() {
        return Err(anyhow!("organizations API failed ({status}): {body}"));
    }

    let orgs: Vec<Organization> = serde_json::from_str(&body)
        .map_err(|e| anyhow!("failed to parse organizations: {e}; body: {body}"))?;

    orgs.into_iter()
        .find(|org| {
            org.capabilities
                .as_ref()
                .map_or(false, |caps| caps.iter().any(|c| c.contains("chat")))
        })
        .map(|org| org.uuid)
        .ok_or_else(|| anyhow!("no organization with chat capability found"))
}

fn fetch_web_usage(session_key: &str) -> Result<ApiResponse> {
    let client = build_client(session_key);
    let org_id = fetch_org_id(&client)?;

    let usage_url = format!("https://claude.ai/api/organizations/{org_id}/usage");
    let resp = client.get(&usage_url).send()?;
    let status = resp.status();
    let body = resp.text()?;

    if !status.is_success() {
        return Err(anyhow!("usage API failed ({status}): {body}"));
    }

    let web_usage: WebUsageResponse = serde_json::from_str(&body)
        .map_err(|e| anyhow!("failed to parse usage: {e}; body: {body}"))?;

    // Best-effort: fetch overage spend limit
    let extra_usage = fetch_overage_spend_limit(&client, &org_id);

    Ok(ApiResponse {
        five_hour: web_usage.five_hour.map(|w| ApiWindow {
            utilization: w.utilization,
            resets_at: w.resets_at,
        }),
        seven_day: web_usage.seven_day.map(|w| ApiWindow {
            utilization: w.utilization,
            resets_at: w.resets_at,
        }),
        seven_day_sonnet: None,
        seven_day_opus: web_usage.seven_day_opus.map(|w| ApiWindow {
            utilization: w.utilization,
            resets_at: w.resets_at,
        }),
        extra_usage,
    })
}

fn fetch_overage_spend_limit(
    client: &reqwest::blocking::Client,
    org_id: &str,
) -> Option<ApiExtraUsage> {
    let url = format!("https://claude.ai/api/organizations/{org_id}/overage_spend_limit");
    let resp = client.get(&url).send().ok()?;

    if !resp.status().is_success() {
        return None;
    }

    let body = resp.text().ok()?;
    let overage: OverageSpendLimit = serde_json::from_str(&body).ok()?;

    // API returns cents, convert to dollars
    let monthly_limit = overage.monthly_credit_limit.map(|c| c / 100.0);
    let used_credits = overage.used_credits.map(|c| c / 100.0);
    let utilization = match (monthly_limit, used_credits) {
        (Some(limit), Some(used)) if limit > 0.0 => Some((used / limit) * 100.0),
        _ => None,
    };

    Some(ApiExtraUsage {
        is_enabled: overage.is_enabled,
        monthly_limit,
        used_credits,
        utilization,
    })
}
