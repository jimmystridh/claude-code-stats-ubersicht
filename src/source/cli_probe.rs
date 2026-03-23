use std::io::{Read, Write};
use std::os::fd::{AsFd, AsRawFd, FromRawFd, IntoRawFd};
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use regex::Regex;

use crate::source::SourceError;
use crate::source::UsageSource;
use crate::types::{ApiResponse, ApiWindow};

const PROBE_TIMEOUT: Duration = Duration::from_secs(15);

pub struct CliProbeSource;

impl UsageSource for CliProbeSource {
    fn name(&self) -> &'static str {
        "cli_probe"
    }

    fn try_fetch(&self) -> Result<ApiResponse, SourceError> {
        let which = Command::new("which")
            .arg("claude")
            .output()
            .map_err(|e| SourceError::NotAvailable(format!("cannot check for claude: {e}")))?;

        if !which.status.success() {
            return Err(SourceError::NotAvailable(
                "claude CLI not found".to_string(),
            ));
        }

        run_cli_probe().map_err(SourceError::Failed)
    }
}

fn run_cli_probe() -> Result<ApiResponse> {
    let pty = nix::pty::openpty(None, None)
        .map_err(|e| anyhow!("openpty failed: {e}"))?;

    let slave_fd = pty.slave.as_raw_fd();

    match unsafe { nix::unistd::fork() } {
        Ok(nix::unistd::ForkResult::Child) => {
            drop(pty.master);
            let _ = nix::unistd::setsid();
            let _ = nix::unistd::dup2(slave_fd, 0);
            let _ = nix::unistd::dup2(slave_fd, 1);
            let _ = nix::unistd::dup2(slave_fd, 2);
            drop(pty.slave);

            let err = nix::unistd::execvp(
                c"claude",
                &[c"claude", c"--allowed-tools", c""],
            );
            eprintln!("execvp failed: {err:?}");
            std::process::exit(1);
        }
        Ok(nix::unistd::ForkResult::Parent { child }) => {
            drop(pty.slave);
            // Convert OwnedFd to raw fd, relinquishing ownership so that
            // interact_with_pty's File::from_raw_fd is the sole owner.
            let master_fd = pty.master.into_raw_fd();

            let result = interact_with_pty(master_fd);

            let _ = nix::sys::signal::kill(child, nix::sys::signal::Signal::SIGTERM);
            let _ = nix::sys::wait::waitpid(child, None);

            result
        }
        Err(e) => Err(anyhow!("fork failed: {e}")),
    }
}

fn interact_with_pty(master_fd: i32) -> Result<ApiResponse> {
    let mut master = unsafe { std::fs::File::from_raw_fd(master_fd) };
    let start = Instant::now();
    let mut buffer = Vec::new();
    let mut read_buf = [0u8; 4096];
    let mut sent_usage = false;
    let mut usage_output_start = 0;

    // Set non-blocking via the BorrowedFd
    let borrowed = master.as_fd();
    let flags = nix::fcntl::fcntl(borrowed.as_raw_fd(), nix::fcntl::FcntlArg::F_GETFL)?;
    let mut oflags = nix::fcntl::OFlag::from_bits_truncate(flags);
    oflags.insert(nix::fcntl::OFlag::O_NONBLOCK);
    nix::fcntl::fcntl(borrowed.as_raw_fd(), nix::fcntl::FcntlArg::F_SETFL(oflags))?;

    loop {
        if start.elapsed() > PROBE_TIMEOUT {
            return Err(anyhow!("CLI probe timed out after {PROBE_TIMEOUT:?}"));
        }

        match master.read(&mut read_buf) {
            Ok(0) => break,
            Ok(n) => {
                buffer.extend_from_slice(&read_buf[..n]);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(anyhow!("read error: {e}")),
        }

        let text = String::from_utf8_lossy(&buffer);

        if text.contains("Do you trust") {
            let _ = master.write_all(b"y\n");
            let _ = master.flush();
            buffer.clear();
            continue;
        }

        if text.contains("Quick safety check") || text.contains("press Enter") {
            let _ = master.write_all(b"\n");
            let _ = master.flush();
            buffer.clear();
            continue;
        }

        if !sent_usage && (text.contains("> ") || text.contains("\u{276F}") || text.contains("claude>")) {
            let _ = master.write_all(b"/usage\n");
            let _ = master.flush();
            sent_usage = true;
            usage_output_start = buffer.len();
            continue;
        }

        if sent_usage {
            let output_text = String::from_utf8_lossy(&buffer[usage_output_start..]);
            if output_text.contains("> ") || output_text.contains("\u{276F}") || output_text.contains("claude>") {
                let full_output = String::from_utf8_lossy(&buffer);
                let cleaned = strip_ansi_codes(&full_output);
                return parse_usage_output(&cleaned);
            }
        }
    }

    let full_output = String::from_utf8_lossy(&buffer);
    let cleaned = strip_ansi_codes(&full_output);
    parse_usage_output(&cleaned)
}

fn strip_ansi_codes(s: &str) -> String {
    let re = Regex::new(r"\x1B\[[0-?]*[ -/]*[@-~]").expect("invalid regex");
    re.replace_all(s, "").to_string()
}

fn parse_usage_output(output: &str) -> Result<ApiResponse> {
    let pct_re = Regex::new(r"(\d{1,3}(?:\.\d+)?)\s*%").expect("invalid regex");
    let resets_re = Regex::new(r"(?i)resets?\s+(.*?)(?:\n|$)").expect("invalid regex");

    let mut five_hour: Option<ApiWindow> = None;
    let mut seven_day: Option<ApiWindow> = None;
    let mut seven_day_opus: Option<ApiWindow> = None;

    let sections = [
        ("Current session", &mut five_hour),
        ("Current week (all models)", &mut seven_day),
        ("Current week (Opus", &mut seven_day_opus),
    ];

    for (label, target) in sections {
        if let Some(pos) = output.find(label) {
            let section = &output[pos..];
            let section_end = section[label.len()..]
                .find("Current")
                .map(|p| p + label.len())
                .unwrap_or(section.len());
            let section_text = &section[..section_end];

            if let Some(caps) = pct_re.captures(section_text) {
                let raw_pct: f64 = caps[1].parse().unwrap_or(0.0);

                let lower = section_text.to_lowercase();
                let utilization = if lower.contains("left") || lower.contains("remaining") {
                    100.0 - raw_pct
                } else {
                    raw_pct
                };

                let resets_at = resets_re
                    .captures(section_text)
                    .map(|c| c[1].trim().to_string());

                *target = Some(ApiWindow {
                    utilization: Some(utilization),
                    resets_at,
                });
            }
        }
    }

    if five_hour.is_none() && seven_day.is_none() && seven_day_opus.is_none() {
        return Err(anyhow!(
            "could not parse usage from CLI output:\n{output}"
        ));
    }

    Ok(ApiResponse {
        five_hour,
        seven_day,
        seven_day_sonnet: None,
        seven_day_opus,
        extra_usage: None,
    })
}
