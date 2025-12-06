export const command = "/Users/js/code/ubersicht/claude-code-stats/ClaudeBlocksLive.widget/claude-blocks";
export const refreshFrequency = 15 * 1000;

export const className = `
  left: 360px;
  top: 24px;
  color: #ffffff;
`;

const styles = `
.claudebar {
  font-family: -apple-system, BlinkMacSystemFont, 'SF Pro Display', 'SF Pro Text', 'Inter', sans-serif;
  color: #f4f4f5;
  background: rgba(16, 16, 20, 0.78);
  padding: 16px 20px;
  border-radius: 14px;
  min-width: 320px;
  max-width: 420px;
  box-shadow: 0 18px 40px rgba(0, 0, 0, 0.45);
  backdrop-filter: blur(16px);
}
.cb-header {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  font-size: 12px;
  color: #a1a1aa;
  align-items: center;
}
.cb-account {
  text-align: right;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.cb-session-label {
  font-weight: 600;
  color: #e4e4e7;
  font-size: 13px;
}
.cb-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 11px;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.08em;
  padding: 2px 8px;
  border-radius: 999px;
  background: rgba(244, 244, 245, 0.12);
  color: #f4f4f5;
  width: fit-content;
}
.cb-pill::before {
  content: '';
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: #facc15;
  box-shadow: 0 0 6px rgba(250, 204, 21, 0.8);
}
.cb-window {
  margin-top: 14px;
}
.cb-label {
  font-size: 13px;
  font-weight: 600;
  color: #e4e4e7;
}
.cb-usage {
  font-size: 12px;
  color: #d4d4d8;
  margin-top: 2px;
}
.cb-usage-sub {
  font-size: 12px;
  color: #a1a1aa;
  margin-top: 2px;
}
.cb-limit {
  font-size: 12px;
  color: #a1a1aa;
  margin-top: 4px;
}
.cb-bar {
  width: 100%;
  background: rgba(255, 255, 255, 0.08);
  border-radius: 8px;
  height: 8px;
  margin-top: 8px;
  overflow: hidden;
}
.cb-fill {
  height: 100%;
  transition: width 0.35s ease;
}
.cb-fill--normal {
  background: linear-gradient(90deg, #f97316, #c084fc);
}
.cb-fill--warn {
  background: linear-gradient(90deg, #facc15, #f97316);
}
.cb-fill--danger {
  background: linear-gradient(90deg, #fb7185, #f97316);
}
.cb-fill--over {
  background: linear-gradient(90deg, #ef4444, #dc2626);
}
.cb-reset {
  font-size: 12px;
  color: #a1a1aa;
  margin-top: 6px;
}
.cb-warning {
  margin-top: 10px;
  padding: 10px 12px;
  border-radius: 10px;
  background: rgba(248, 113, 113, 0.12);
  border: 1px solid rgba(248, 113, 113, 0.35);
  font-size: 12px;
  color: #fecdd3;
}
.cb-warning--moderate {
  background: rgba(234, 179, 8, 0.12);
  border-color: rgba(234, 179, 8, 0.4);
  color: #fef3c7;
}
.cb-stats {
  margin-top: 14px;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}
.cb-stat {
  background: rgba(255, 255, 255, 0.04);
  border-radius: 12px;
  padding: 10px 12px;
}
.cb-stat-label {
  font-size: 11px;
  text-transform: uppercase;
  letter-spacing: 0.08em;
  color: #a1a1aa;
}
.cb-stat-value {
  font-size: 18px;
  font-weight: 600;
  color: #f4f4f5;
  margin-top: 2px;
}
.cb-stat-sub {
  font-size: 11px;
  color: #a1a1aa;
  margin-top: 2px;
}
.cb-meta {
  margin-top: 14px;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}
.cb-meta-item {
  font-size: 12px;
  color: #d4d4d8;
}
.cb-meta-label {
  display: block;
  font-size: 11px;
  text-transform: uppercase;
  letter-spacing: 0.08em;
  color: #a1a1aa;
  margin-bottom: 2px;
}
.cb-message {
  font-size: 13px;
  color: #d4d4d8;
  margin-top: 12px;
}
.cb-error-heading {
  font-size: 14px;
  font-weight: 600;
  color: #fda4af;
  margin-bottom: 6px;
}
.cb-error {
  color: #fecaca;
  font-size: 13px;
}
.cb-empty {
  font-size: 13px;
  color: #d4d4d8;
}
`;

const numberFormatter = new Intl.NumberFormat('en-US');

const formatTokens = (value) => numberFormatter.format(Math.max(0, Math.round(value ?? 0)));

const formatDuration = (minutes = 0) => {
  const safe = Number.isFinite(minutes) ? minutes : 0;
  const totalMinutes = Math.max(0, Math.round(safe));
  const hours = Math.floor(totalMinutes / 60);
  const mins = totalMinutes % 60;
  if (hours === 0) {
    return `${mins}m`;
  }
  if (mins === 0) {
    return `${hours}h`;
  }
  return `${hours}h ${mins}m`;
};

const formatMoney = (value = 0) => `$${(Number.isFinite(value) ? value : 0).toFixed(2)}`;

const formatBurnRate = (value = 0) => {
  if (!Number.isFinite(value)) {
    return '—';
  }
  if (value >= 1000) {
    return `${(value / 1000).toFixed(1)}k tpm`;
  }
  if (value >= 1) {
    return `${value.toFixed(0)} tpm`;
  }
  return `${value.toFixed(1)} tpm`;
};

const formatUpdatedLabel = (iso) => {
  const date = new Date(iso || Date.now());
  const day = date.toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
  const time = date.toLocaleTimeString(undefined, {
    hour: 'numeric',
    minute: '2-digit',
    second: '2-digit',
    hour12: true,
  });
  return `${day} • ${time}`;
};

const formatResetLabel = (iso) => {
  const date = new Date(iso || Date.now());
  return date.toLocaleString(undefined, { weekday: 'short', hour: 'numeric', minute: '2-digit' });
};

const usageClassMap = {
  normal: 'cb-fill--normal',
  warn: 'cb-fill--warn',
  danger: 'cb-fill--danger',
  over: 'cb-fill--over',
};

const warningClass = (severity) => {
  if (severity === 'moderate') {
    return 'cb-warning cb-warning--moderate';
  }
  if (severity) {
    return 'cb-warning';
  }
  return null;
};

const rateIndicator = (rate) => {
  if (!Number.isFinite(rate)) {
    return 'No burn data';
  }
  if (rate >= 1000) {
    return '⚡ High throughput';
  }
  if (rate >= 500) {
    return '⚠︎ Moderate burn';
  }
  if (rate > 0) {
    return '✓ Normal burn';
  }
  return 'No burn data';
};

const Frame = ({ children }) => (
  <div className="claudebar">
    <style>{styles}</style>
    {children}
  </div>
);

const ActiveCard = ({ data }) => {
  const usageClass = usageClassMap[data.usage_level] ?? usageClassMap.normal;
  const warning = data.warning;
  const warningClassName = warningClass(warning?.severity);
  const burnRateValue = data.burn_rate ? formatBurnRate(data.burn_rate.tokens_per_minute) : '—';
  const burnRateSub = data.burn_rate
    ? rateIndicator(data.burn_rate.indicator_rate)
    : 'No burn data';
  const projectionValue = data.projection
    ? `${formatTokens(data.projection.projected_tokens)} tokens`
    : '—';
  const projectionSub = data.projection
    ? `${formatDuration(data.projection.remaining_minutes)} remaining`
    : 'Awaiting activity';
  const projectedCost = data.projection ? formatMoney(data.projection.projected_cost) : '—';
  const projectedCostSub = data.projection ? 'If burn holds' : 'Need more data';
  const modelsLabel = data.models?.length ? data.models.join(', ') : '—';
  const activeFor = formatDuration(Math.min(data.elapsed_minutes, data.block_duration_minutes));
  const timeRemaining = formatDuration(data.remaining_minutes);
  const lastActivity = `${formatDuration(data.last_activity_minutes)} ago`;
  const updatedLabel = formatUpdatedLabel(data.updated_at);
  const resetLabel = formatResetLabel(data.block_end);
  const blockLabel = `Active ${data.session_label}`;

  return (
    <Frame>
      <div className="cb-header">
        <div className="cb-updated">Updated {updatedLabel}</div>
        <div className="cb-account">
          <span className="cb-session-label">Claude Code · {data.session_label}</span>
          <span className="cb-pill">Live</span>
        </div>
      </div>
      <div className="cb-window">
        <div className="cb-label">{blockLabel}</div>
        <div className="cb-usage">
          {data.used_percent.toFixed(1)}% used · {formatTokens(data.tokens_used)} tokens consumed
        </div>
        <div className="cb-usage-sub">
          {data.remaining_percent.toFixed(1)}% left · {formatTokens(data.tokens_remaining)} tokens remaining
        </div>
        <div className="cb-limit">Token limit: {formatTokens(data.token_limit)} tokens</div>
        <div className="cb-bar">
          <div
            className={`cb-fill ${usageClass}`}
            style={{ width: `${Math.min(100, Math.max(0, data.used_percent)).toFixed(2)}%` }}
          />
        </div>
        <div className="cb-reset">
          Resets {resetLabel} • {timeRemaining} remaining
        </div>
      </div>
      {warning && warningClassName ? (
        <div className={warningClassName}>{warning.message}</div>
      ) : null}
      <div className="cb-stats">
        <div className="cb-stat">
          <div className="cb-stat-label">Burn rate</div>
          <div className="cb-stat-value">{burnRateValue}</div>
          <div className="cb-stat-sub">{burnRateSub}</div>
        </div>
        <div className="cb-stat">
          <div className="cb-stat-label">Projected tokens</div>
          <div className="cb-stat-value">{projectionValue}</div>
          <div className="cb-stat-sub">{projectionSub}</div>
        </div>
      </div>
      <div className="cb-meta">
        <div className="cb-meta-item">
          <span className="cb-meta-label">Active for</span>
          {activeFor}
        </div>
        <div className="cb-meta-item">
          <span className="cb-meta-label">Time remaining</span>
          {timeRemaining}
        </div>
        <div className="cb-meta-item">
          <span className="cb-meta-label">Last activity</span>
          {lastActivity}
        </div>
        <div className="cb-meta-item">
          <span className="cb-meta-label">Models</span>
          {modelsLabel}
        </div>
      </div>
    </Frame>
  );
};

const WaitingCard = ({ title, message }) => (
  <Frame>
    <div className="cb-label">{title}</div>
    <div className="cb-empty">{message}</div>
  </Frame>
);

const ErrorCard = ({ title, message }) => (
  <Frame>
    <div className="cb-error-heading">{title}</div>
    <div className="cb-error">{message}</div>
  </Frame>
);

const parsePayload = (raw) => {
  const trimmed = (raw || '').trim();
  if (!trimmed) {
    return null;
  }
  try {
    return JSON.parse(trimmed);
  } catch (err) {
    return {
      status: 'error',
      title: 'Invalid output',
      message: `Unable to parse widget data: ${err.message ?? err}`,
    };
  }
};

export const render = ({ error, output }) => {
  if (error) {
    return (
      <ErrorCard
        title="Unable to execute claude-blocks"
        message={String(error)}
      />
    );
  }

  if (!output) {
    return (
      <WaitingCard
        title="Loading Claude usage…"
        message="Awaiting claude-code-stats output"
      />
    );
  }

  const payload = parsePayload(output);
  if (!payload) {
    return (
      <WaitingCard
        title="Loading Claude usage…"
        message="Awaiting claude-code-stats output"
      />
    );
  }

  if (payload.status === 'active' && payload.data) {
    return <ActiveCard data={payload.data} />;
  }

  if (payload.status === 'waiting') {
    return <WaitingCard title={payload.title} message={payload.message} />;
  }

  return <ErrorCard title={payload.title} message={payload.message} />;
};
