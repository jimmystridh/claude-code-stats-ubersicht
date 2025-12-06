use std::collections::{BTreeSet, HashSet};
use std::env;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow, bail};
use chrono::{DateTime, Duration, SecondsFormat, TimeZone, Utc};
use clap::Parser;
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

const CLAUDE_PROJECTS_DIR: &str = "projects";

#[derive(Parser, Debug)]
#[command(
    name = "claude-code-stats",
    about = "Generate HTML for the Claude usage Übersicht widget"
)]
struct Args {
    #[arg(
        long = "token-limit",
        default_value = "max",
        help = "Token limit number or 'max'"
    )]
    token_limit: String,
    #[arg(
        long = "session-hours",
        default_value = "5",
        help = "5-hour block length in hours"
    )]
    session_hours: f64,
    #[arg(
        long = "lookback-hours",
        default_value = "72",
        help = "Number of hours of history to scan"
    )]
    lookback_hours: u64,
    #[arg(
        long = "claude-dir",
        value_name = "DIR",
        help = "Override Claude config dir (repeatable)"
    )]
    claude_dirs: Vec<PathBuf>,
}

const CACHE_READ_WEIGHT: f64 = 0.09;

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum WidgetPayload {
    Active { data: ActivePayload },
    Waiting { title: String, message: String },
    Error { title: String, message: String },
}

#[derive(Serialize)]
struct ActivePayload {
    session_hours: f64,
    session_label: String,
    token_limit: u64,
    tokens_used: u64,
    tokens_remaining: u64,
    used_percent: f64,
    remaining_percent: f64,
    usage_level: UsageLevel,
    block_duration_minutes: f64,
    elapsed_minutes: f64,
    remaining_minutes: f64,
    last_activity_minutes: f64,
    block_start: String,
    block_end: String,
    last_activity: String,
    updated_at: String,
    cost_usd: f64,
    models: Vec<String>,
    warning: Option<WarningPayload>,
    burn_rate: Option<BurnRatePayload>,
    projection: Option<ProjectionPayload>,
}

#[derive(Serialize)]
struct BurnRatePayload {
    tokens_per_minute: f64,
    indicator_rate: f64,
    cost_per_hour: f64,
}

#[derive(Serialize)]
struct ProjectionPayload {
    projected_tokens: u64,
    projected_cost: f64,
    remaining_minutes: f64,
}

#[derive(Serialize)]
struct WarningPayload {
    severity: WarningSeverity,
    message: String,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum UsageLevel {
    Normal,
    Warn,
    Danger,
    Over,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum WarningSeverity {
    Moderate,
    High,
    Critical,
}

#[derive(Clone, Copy, Default)]
struct TokenTotals {
    input: u64,
    output: u64,
    cache_creation: u64,
    cache_read: u64,
}

impl TokenTotals {
    fn total_weighted(&self) -> f64 {
        (self.input + self.output + self.cache_creation) as f64
            + (self.cache_read as f64 * CACHE_READ_WEIGHT)
    }

    fn total_weighted_rounded(&self) -> u64 {
        self.total_weighted().round() as u64
    }
}

struct Entry {
    timestamp: DateTime<Utc>,
    tokens: TokenTotals,
    cost_usd: f64,
    model: Option<String>,
}

struct SessionBlock {
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    first_entry: DateTime<Utc>,
    last_entry: DateTime<Utc>,
    totals: TokenTotals,
    cost_usd: f64,
    models: BTreeSet<String>,
    entry_count: usize,
}

struct SessionBuilder {
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    first_entry: DateTime<Utc>,
    last_entry: DateTime<Utc>,
    totals: TokenTotals,
    cost_usd: f64,
    models: BTreeSet<String>,
    entry_count: usize,
}

impl SessionBuilder {
    fn new(entry: &Entry, session_duration: Duration) -> Self {
        let start = floor_to_hour(entry.timestamp);
        let end = start + session_duration;
        let mut models = BTreeSet::new();
        if let Some(model) = &entry.model {
            models.insert(model.clone());
        }
        Self {
            start,
            end,
            first_entry: entry.timestamp,
            last_entry: entry.timestamp,
            totals: entry.tokens,
            cost_usd: entry.cost_usd,
            models,
            entry_count: 1,
        }
    }

    fn push(&mut self, entry: &Entry) {
        self.last_entry = entry.timestamp;
        self.totals.input += entry.tokens.input;
        self.totals.output += entry.tokens.output;
        self.totals.cache_creation += entry.tokens.cache_creation;
        self.totals.cache_read += entry.tokens.cache_read;
        self.cost_usd += entry.cost_usd;
        if let Some(model) = &entry.model {
            self.models.insert(model.clone());
        }
        self.entry_count += 1;
    }

    fn build(self) -> SessionBlock {
        SessionBlock {
            start: self.start,
            end: self.end,
            first_entry: self.first_entry,
            last_entry: self.last_entry,
            totals: self.totals,
            cost_usd: self.cost_usd,
            models: self.models,
            entry_count: self.entry_count,
        }
    }
}

impl SessionBlock {
    fn total_tokens(&self) -> u64 {
        self.totals.total_weighted_rounded()
    }

    fn is_active(&self, now: DateTime<Utc>, session_duration: Duration) -> bool {
        if now >= self.end {
            return false;
        }
        let since_last = now.signed_duration_since(self.last_entry);
        since_last < session_duration
    }
}

#[derive(Debug, Deserialize)]
struct UsageRecord {
    timestamp: String,
    #[serde(default)]
    message: UsageMessage,
    #[serde(rename = "costUSD")]
    cost_usd: Option<f64>,
    #[serde(rename = "requestId")]
    request_id: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct UsageMessage {
    #[serde(default)]
    usage: Option<UsageStats>,
    #[serde(rename = "id")]
    id: Option<String>,
    model: Option<String>,
}

#[derive(Debug, Deserialize)]
struct UsageStats {
    #[serde(rename = "input_tokens")]
    input_tokens: Option<u64>,
    #[serde(rename = "output_tokens")]
    output_tokens: Option<u64>,
    #[serde(rename = "cache_creation_input_tokens")]
    cache_creation_input_tokens: Option<u64>,
    #[serde(rename = "cache_read_input_tokens")]
    cache_read_input_tokens: Option<u64>,
}

enum TokenLimitArg {
    Value(u64),
    Max,
}

impl TokenLimitArg {
    fn parse(input: &str) -> Result<Self> {
        let trimmed = input.trim();
        if trimmed.eq_ignore_ascii_case("max") || trimmed.eq_ignore_ascii_case("auto") {
            return Ok(Self::Max);
        }
        let sanitized: String = trimmed
            .chars()
            .filter(|c| !matches!(c, ',' | '_'))
            .collect();
        let value = sanitized
            .parse::<u64>()
            .map_err(|_| anyhow!("token-limit must be a positive number or 'max'"))?;
        if value == 0 {
            bail!("token-limit must be greater than zero");
        }
        Ok(Self::Value(value))
    }
}

#[derive(Clone, Copy)]
struct BurnRate {
    tokens_per_minute: f64,
    indicator_rate: f64,
    cost_per_hour: f64,
}

#[derive(Clone, Copy)]
struct Projection {
    projected_tokens: u64,
    projected_cost: f64,
    remaining_minutes: f64,
}

fn main() {
    let payload = match run_cli() {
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

fn run_cli() -> Result<WidgetPayload> {
    let args = Args::parse();
    build_widget_payload(&args)
}

fn build_widget_payload(args: &Args) -> Result<WidgetPayload> {
    let token_limit_arg = TokenLimitArg::parse(&args.token_limit)?;
    if args.session_hours <= 0.0 {
        bail!("session-hours must be positive");
    }
    if args.lookback_hours == 0 {
        bail!("lookback-hours must be at least 1");
    }

    let session_duration_ms = (args.session_hours * 3_600_000.0).round() as i64;
    let session_duration = Duration::milliseconds(session_duration_ms.max(1));
    let lookback = Duration::hours(args.lookback_hours as i64);

    let projects_dirs = resolve_projects_dirs(&args.claude_dirs)?;
    if projects_dirs.is_empty() {
        bail!("No Claude projects directories found");
    }

    let entries = load_entries(&projects_dirs, lookback)?;
    if entries.is_empty() {
        return Ok(WidgetPayload::Waiting {
            title: "Waiting for Claude activity".to_string(),
            message: "Open a Claude Code project to start populating usage data.".to_string(),
        });
    }

    let blocks = build_session_blocks(&entries, session_duration);
    if blocks.is_empty() {
        return Ok(WidgetPayload::Waiting {
            title: "No session blocks detected".to_string(),
            message: "Claude usage data was parsed, but no active 5-hour window is available yet."
                .to_string(),
        });
    }

    let token_limit = match token_limit_arg {
        TokenLimitArg::Value(value) => value,
        TokenLimitArg::Max => blocks
            .iter()
            .map(SessionBlock::total_tokens)
            .max()
            .unwrap_or(0),
    };

    if token_limit == 0 {
        return Ok(WidgetPayload::Waiting {
            title: "Token limit unavailable".to_string(),
            message: "No previous blocks could determine a limit. Provide --token-limit manually."
                .to_string(),
        });
    }

    let now = Utc::now();
    let active_block = blocks
        .iter()
        .rev()
        .find(|block| block.is_active(now, session_duration));

    match active_block {
        Some(block) => {
            let data = build_active_payload(
                block,
                token_limit,
                now,
                session_duration,
                args.session_hours,
            );
            Ok(WidgetPayload::Active { data })
        }
        None => Ok(WidgetPayload::Waiting {
            title: "No active Claude block".to_string(),
            message: "Blocks refresh automatically once Claude starts processing code.".to_string(),
        }),
    }
}

fn resolve_projects_dirs(overrides: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if !overrides.is_empty() {
        candidates.extend(overrides.iter().map(expand_home));
    } else if let Ok(env_dirs) = env::var("CLAUDE_CONFIG_DIR") {
        for part in env_dirs.split(|c| matches!(c, ',' | ';' | ':')) {
            if part.trim().is_empty() {
                continue;
            }
            candidates.push(expand_home(&PathBuf::from(part.trim())));
        }
    } else {
        if let Some(home) = home_dir() {
            candidates.push(home.join(".claude"));
            candidates.push(home.join(".config/claude"));
            candidates.push(home.join("Library/Application Support/Claude"));
        }
    }

    let mut projects = Vec::new();
    let mut seen = HashSet::new();
    for base in candidates {
        let dir = base.join(CLAUDE_PROJECTS_DIR);
        if dir.is_dir() {
            let canonical = dir.canonicalize().unwrap_or(dir.clone());
            if seen.insert(canonical.clone()) {
                projects.push(canonical);
            }
        }
    }

    Ok(projects)
}

fn home_dir() -> Option<PathBuf> {
    env::var("HOME").ok().map(PathBuf::from)
}

fn expand_home<P: AsRef<Path>>(path: P) -> PathBuf {
    let path = path.as_ref();
    let path_str = path.to_string_lossy();
    if let Some(stripped) = path_str.strip_prefix("~/") {
        if let Some(home) = home_dir() {
            return home.join(stripped);
        }
    }
    path.to_path_buf()
}

fn load_entries(project_dirs: &[PathBuf], lookback: Duration) -> Result<Vec<Entry>> {
    let cutoff = Utc::now() - lookback;
    let mut entries: Vec<Entry> = Vec::new();
    let mut processed = HashSet::new();

    for dir in project_dirs {
        for entry in WalkDir::new(dir)
            .follow_links(false)
            .max_depth(6)
            .into_iter()
            .filter_map(|res| res.ok())
        {
            let path = entry.path();
            if !entry.file_type().is_file() {
                continue;
            }
            if path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("jsonl"))
                != Some(true)
            {
                continue;
            }
            parse_file(path, cutoff, &mut processed, &mut entries)?;
        }
    }

    entries.sort_by_key(|entry| entry.timestamp);
    Ok(entries)
}

fn parse_file(
    path: &Path,
    cutoff: DateTime<Utc>,
    processed: &mut HashSet<String>,
    entries: &mut Vec<Entry>,
) -> Result<()> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(err) => {
            eprintln!("claude-code-stats: unable to read {path:?}: {err}");
            return Ok(());
        }
    };
    let reader = BufReader::new(file);

    for line_result in reader.lines() {
        let line = match line_result {
            Ok(line) => line,
            Err(_) => continue,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let record: UsageRecord = match serde_json::from_str(trimmed) {
            Ok(record) => record,
            Err(_) => continue,
        };
        let usage = match record.message.usage {
            Some(usage) => usage,
            None => continue,
        };
        let timestamp = match DateTime::parse_from_rfc3339(&record.timestamp) {
            Ok(ts) => ts.with_timezone(&Utc),
            Err(_) => continue,
        };
        if timestamp < cutoff {
            continue;
        }
        let hash = record.message.id.as_ref().and_then(|message_id| {
            record
                .request_id
                .as_ref()
                .map(|req| format!("{message_id}:{req}"))
        });
        if let Some(key) = hash {
            if !processed.insert(key) {
                continue;
            }
        }
        let tokens = TokenTotals {
            input: usage.input_tokens.unwrap_or(0),
            output: usage.output_tokens.unwrap_or(0),
            cache_creation: usage.cache_creation_input_tokens.unwrap_or(0),
            cache_read: usage.cache_read_input_tokens.unwrap_or(0),
        };
        let entry = Entry {
            timestamp,
            tokens,
            cost_usd: record.cost_usd.unwrap_or(0.0),
            model: record.message.model.clone(),
        };
        entries.push(entry);
    }

    Ok(())
}

fn build_session_blocks(entries: &[Entry], session_duration: Duration) -> Vec<SessionBlock> {
    let mut blocks: Vec<SessionBlock> = Vec::new();
    let mut builder: Option<SessionBuilder> = None;

    for entry in entries {
        if let Some(current) = builder.as_mut() {
            let since_start = entry.timestamp.signed_duration_since(current.start);
            let since_last = entry.timestamp.signed_duration_since(current.last_entry);
            if since_start > session_duration || since_last > session_duration {
                if let Some(prev) = builder.take() {
                    blocks.push(prev.build());
                }
                builder = Some(SessionBuilder::new(entry, session_duration));
            } else {
                current.push(entry);
            }
        } else {
            builder = Some(SessionBuilder::new(entry, session_duration));
        }
    }

    if let Some(prev) = builder {
        blocks.push(prev.build());
    }

    blocks
}

fn floor_to_hour(timestamp: DateTime<Utc>) -> DateTime<Utc> {
    let seconds = timestamp.timestamp();
    let floored = seconds - (seconds % 3600);
    Utc.timestamp_opt(floored, 0).single().unwrap_or(timestamp)
}

fn build_active_payload(
    block: &SessionBlock,
    token_limit: u64,
    now: DateTime<Utc>,
    session_duration: Duration,
    session_hours: f64,
) -> ActivePayload {
    let tokens_used = block.total_tokens();
    let tokens_remaining = token_limit.saturating_sub(tokens_used);
    let used_percent = if token_limit > 0 {
        (tokens_used as f64 / token_limit as f64) * 100.0
    } else {
        0.0
    };
    let remaining_percent = (100.0 - used_percent).max(0.0);
    let elapsed_minutes =
        (now.signed_duration_since(block.start).num_seconds() as f64 / 60.0).max(0.0);
    let remaining_minutes =
        (block.end.signed_duration_since(now).num_seconds() as f64 / 60.0).max(0.0);
    let last_activity_minutes =
        (now.signed_duration_since(block.last_entry).num_seconds() as f64 / 60.0).max(0.0);
    let block_duration_minutes = session_duration.num_minutes().max(0) as f64;

    let burn_rate_data = calculate_burn_rate(block);
    let projection_data = burn_rate_data
        .as_ref()
        .and_then(|rate| project_usage(block, rate, now));

    ActivePayload {
        session_hours,
        session_label: format_session_label(session_hours),
        token_limit,
        tokens_used,
        tokens_remaining,
        used_percent,
        remaining_percent,
        usage_level: usage_level(used_percent),
        block_duration_minutes,
        elapsed_minutes,
        remaining_minutes,
        last_activity_minutes,
        block_start: iso_string(block.start),
        block_end: iso_string(block.end),
        last_activity: iso_string(block.last_entry),
        updated_at: iso_string(now),
        cost_usd: block.cost_usd,
        models: block.models.iter().cloned().collect(),
        warning: usage_warning(used_percent),
        burn_rate: burn_rate_data.map(BurnRatePayload::from),
        projection: projection_data.map(ProjectionPayload::from),
    }
}

fn calculate_burn_rate(block: &SessionBlock) -> Option<BurnRate> {
    if block.entry_count < 1 {
        return None;
    }
    let duration_minutes = (block
        .last_entry
        .signed_duration_since(block.first_entry)
        .num_seconds() as f64
        / 60.0)
        .max(0.0);
    if duration_minutes <= 0.0 {
        return None;
    }
    let tokens_per_minute = block.total_tokens() as f64 / duration_minutes;
    let indicator_rate = (block.totals.input + block.totals.output) as f64 / duration_minutes;
    let cost_per_hour = if duration_minutes > 0.0 {
        (block.cost_usd / duration_minutes) * 60.0
    } else {
        0.0
    };

    Some(BurnRate {
        tokens_per_minute,
        indicator_rate,
        cost_per_hour,
    })
}

fn project_usage(block: &SessionBlock, rate: &BurnRate, now: DateTime<Utc>) -> Option<Projection> {
    if now >= block.end {
        return None;
    }
    let remaining_minutes =
        (block.end.signed_duration_since(now).num_seconds() as f64 / 60.0).max(0.0);
    if remaining_minutes <= 0.0 {
        return None;
    }
    let projected_tokens = block.total_tokens() as f64 + rate.tokens_per_minute * remaining_minutes;
    let projected_cost = block.cost_usd + (rate.cost_per_hour / 60.0) * remaining_minutes;

    Some(Projection {
        projected_tokens: projected_tokens.round() as u64,
        projected_cost,
        remaining_minutes,
    })
}

fn format_session_label(hours: f64) -> String {
    if hours.fract().abs() < 0.01 {
        format!("{hours:.0}h window")
    } else {
        format!("{hours:.1}h window")
    }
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

fn usage_warning(percent: f64) -> Option<WarningPayload> {
    if percent >= 100.0 {
        Some(WarningPayload {
            severity: WarningSeverity::Critical,
            message: "Usage exceeded the configured limit. Wrap up or extend the quota.".into(),
        })
    } else if percent >= 80.0 {
        Some(WarningPayload {
            severity: WarningSeverity::High,
            message: "High usage — Claude may throttle soon. Plan a reset window.".into(),
        })
    } else if percent >= 60.0 {
        Some(WarningPayload {
            severity: WarningSeverity::Moderate,
            message: "Moderate usage — consider batching large tasks.".into(),
        })
    } else {
        None
    }
}

fn iso_string(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Secs, true)
}

impl From<BurnRate> for BurnRatePayload {
    fn from(value: BurnRate) -> Self {
        Self {
            tokens_per_minute: value.tokens_per_minute,
            indicator_rate: value.indicator_rate,
            cost_per_hour: value.cost_per_hour,
        }
    }
}

impl From<Projection> for ProjectionPayload {
    fn from(value: Projection) -> Self {
        Self {
            projected_tokens: value.projected_tokens,
            projected_cost: value.projected_cost,
            remaining_minutes: value.remaining_minutes,
        }
    }
}
