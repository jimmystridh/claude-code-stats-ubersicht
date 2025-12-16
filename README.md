# Claude Code Stats

A macOS desktop widget that displays real-time [Claude Code](https://docs.anthropic.com/en/docs/claude-code) API usage stats using [Übersicht](http://tracesof.net/uebersicht/).

![Widget Preview](https://img.shields.io/badge/platform-macOS-blue) ![Rust](https://img.shields.io/badge/rust-2021-orange)

## Features

- **Real-time usage monitoring** - Shows 5-hour and 7-day rolling usage windows
- **Model-specific tracking** - Separate utilization bars for Sonnet and Opus
- **Visual usage levels** - Color-coded bars (green → yellow → orange → red)
- **Reset timers** - See when each billing window resets
- **Extra usage tracking** - Shows paid credits utilization when enabled
- **Smart caching** - 4-minute cache to minimize API calls
- **Glassmorphic UI** - Modern translucent design that fits macOS aesthetics

## Screenshot
![screenshot](screenshot.png)

## Prerequisites

- macOS
- [Übersicht](http://tracesof.net/uebersicht/) installed
- [Claude Code](https://docs.anthropic.com/en/docs/claude-code) CLI installed and authenticated
- Rust toolchain (for building from source)

## Installation

### 1. Build the CLI tool

```bash
git clone https://github.com/yourusername/claude-code-stats.git
cd claude-code-stats
cargo build --release
```

### 2. Install the widget

Copy the widget folder to your Übersicht widgets directory:

```bash
cp -r ClaudeBlocksLive.widget ~/Library/Application\ Support/Übersicht/widgets/
```

### 3. Update the path

Edit `ClaudeBlocksLive.widget/claude-blocks` to point to your built binary:

```bash
#!/bin/zsh
/path/to/claude-code-stats/target/release/claude-code-stats
```

### 4. Refresh Übersicht

Open Übersicht preferences and refresh widgets, or restart Übersicht.

## How It Works

1. The Rust CLI reads your Claude Code OAuth token from the macOS Keychain
2. It calls Anthropic's usage API to fetch current utilization data
3. Results are cached for 4 minutes to avoid rate limiting
4. The Übersicht widget renders the data as a live dashboard
5. Widget auto-refreshes every 30 seconds

## Usage Levels

| Level  | Utilization | Color  |
|--------|-------------|--------|
| Normal | 0-59%       | Green  |
| Warn   | 60-79%      | Yellow |
| Danger | 80-99%      | Orange |
| Over   | 100%+       | Red    |

## Configuration

### Widget Position

Edit `ClaudeBlocksLive.widget/index.jsx`:

```javascript
export const className = `
  left: 360px;
  top: 24px;
`;
```

### Refresh Rate

```javascript
export const refreshFrequency = 30 * 1000; // milliseconds
```

### Timezone

The widget displays reset times in Europe/Stockholm by default. To change it, edit the `timeZone` parameter in `index.jsx`:

```javascript
timeZone: 'America/New_York',
```

## Architecture

```
claude-code-stats/
├── src/main.rs                    # Rust CLI - fetches usage from API
├── Cargo.toml                     # Rust dependencies
├── ClaudeBlocksLive.widget/
│   ├── index.jsx                  # Übersicht widget UI (React/JSX)
│   └── claude-blocks              # Shell script to run the binary
└── target/release/
    └── claude-code-stats          # Compiled binary
```

## API Response

The CLI outputs JSON for the widget to consume:

```json
{
  "status": "active",
  "data": {
    "five_hour": {
      "utilization": 45.2,
      "resets_at": "2025-01-15T14:30:00Z",
      "resets_in_minutes": 135.5,
      "usage_level": "normal"
    },
    "seven_day": { ... },
    "seven_day_sonnet": { ... },
    "seven_day_opus": { ... },
    "extra_usage": {
      "is_enabled": true,
      "utilization": 12.5
    },
    "updated_at": "2025-01-15T12:15:30Z"
  }
}
```

## Troubleshooting

### Widget shows "Could not find Claude Code OAuth token"

Make sure you're logged into Claude Code:

```bash
claude auth status
```

If not authenticated, run:

```bash
claude auth login
```

### Widget not updating

1. Check if the binary path is correct in `claude-blocks`
2. Verify the binary runs manually: `./target/release/claude-code-stats`
3. Check Übersicht console for errors

### Cache location

Usage data is cached at:
- macOS: `~/Library/Caches/claude-code-stats-cache.json`

Delete this file to force a fresh API call.

## License

MIT

## Related

- [Übersicht](http://tracesof.net/uebersicht/) - Desktop widgets for macOS
- [Claude Code](https://docs.anthropic.com/en/docs/claude-code) - Anthropic's CLI for Claude
