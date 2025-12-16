export const command = "/Users/js/code/ubersicht/claude-code-stats/ClaudeBlocksLive.widget/claude-blocks";
export const refreshFrequency = 30 * 1000;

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
  padding: 12px 16px;
  border-radius: 12px;
  min-width: 280px;
  max-width: 320px;
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.4);
  backdrop-filter: blur(16px);
}
.cb-header {
  display: flex;
  justify-content: space-between;
  font-size: 11px;
  color: #a1a1aa;
  align-items: center;
  margin-bottom: 10px;
}
.cb-title {
  font-weight: 600;
  color: #e4e4e7;
  font-size: 12px;
}
.cb-pill {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 9px;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  padding: 2px 6px;
  border-radius: 999px;
  background: rgba(244, 244, 245, 0.12);
  color: #a1a1aa;
}
.cb-pill::before {
  content: '';
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: #22c55e;
  box-shadow: 0 0 4px rgba(34, 197, 94, 0.8);
}
.cb-windows {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.cb-window {
  display: flex;
  align-items: center;
  gap: 10px;
}
.cb-window-label {
  font-size: 11px;
  color: #a1a1aa;
  min-width: 70px;
  flex-shrink: 0;
}
.cb-bar-wrap {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 8px;
}
.cb-bar {
  flex: 1;
  background: rgba(255, 255, 255, 0.08);
  border-radius: 3px;
  height: 4px;
  overflow: hidden;
}
.cb-fill {
  height: 100%;
  transition: width 0.35s ease;
}
.cb-fill--normal { background: linear-gradient(90deg, #22c55e, #10b981); }
.cb-fill--warn { background: linear-gradient(90deg, #facc15, #f97316); }
.cb-fill--danger { background: linear-gradient(90deg, #fb7185, #f97316); }
.cb-fill--over { background: linear-gradient(90deg, #ef4444, #dc2626); }
.cb-percent {
  font-size: 11px;
  font-weight: 600;
  color: #e4e4e7;
  min-width: 32px;
  text-align: right;
}
.cb-reset {
  font-size: 9px;
  color: #71717a;
  margin-left: 80px;
  margin-top: 2px;
}
.cb-updated {
  margin-top: 8px;
  font-size: 9px;
  color: #52525b;
  text-align: right;
}
.cb-extra {
  margin-top: 8px;
  padding: 6px 10px;
  border-radius: 6px;
  background: rgba(139, 92, 246, 0.12);
  border: 1px solid rgba(139, 92, 246, 0.3);
  font-size: 10px;
  color: #c4b5fd;
}
.cb-error-heading {
  font-size: 12px;
  font-weight: 600;
  color: #fda4af;
  margin-bottom: 4px;
}
.cb-error {
  color: #fecaca;
  font-size: 11px;
}
.cb-label {
  font-size: 12px;
  font-weight: 600;
  color: #e4e4e7;
}
.cb-empty {
  font-size: 11px;
  color: #a1a1aa;
  margin-top: 4px;
}
`;

const formatDuration = (minutes = 0) => {
  const safe = Number.isFinite(minutes) ? minutes : 0;
  const totalMinutes = Math.max(0, Math.round(safe));
  const days = Math.floor(totalMinutes / 1440);
  const hours = Math.floor((totalMinutes % 1440) / 60);
  const mins = totalMinutes % 60;
  if (days > 0) {
    if (hours === 0 && mins === 0) return `${days}d`;
    if (mins === 0) return `${days}d ${hours}h`;
    if (hours === 0) return `${days}d ${mins}m`;
    return `${days}d ${hours}h ${mins}m`;
  }
  if (hours === 0) return `${mins}m`;
  if (mins === 0) return `${hours}h`;
  return `${hours}h ${mins}m`;
};

const formatResetTime = (iso) => {
  if (!iso) return 'Unknown reset';
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return 'Unknown reset';
  return date.toLocaleString('sv-SE', {
    weekday: 'short',
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
    timeZone: 'Europe/Stockholm',
  });
};

const formatUpdatedTime = (iso) => {
  const date = new Date(iso || Date.now());
  return date.toLocaleString('sv-SE', {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hour12: false,
    timeZone: 'Europe/Stockholm',
  });
};

const usageClassMap = {
  normal: 'cb-fill--normal',
  warn: 'cb-fill--warn',
  danger: 'cb-fill--danger',
  over: 'cb-fill--over',
};

const Frame = ({ children }) => (
  <div className="claudebar">
    <style>{styles}</style>
    {children}
  </div>
);

const UsageWindow = ({ label, window, showReset }) => {
  if (!window) return null;
  const utilization = Number.isFinite(window.utilization) ? window.utilization : 0;
  const usageClass = usageClassMap[window.usage_level] ?? usageClassMap.normal;

  const resetMinutes = typeof window.resets_in_minutes === 'number' && Number.isFinite(window.resets_in_minutes)
    ? window.resets_in_minutes
    : null;

  const hasReset = showReset && typeof window.resets_at === 'string' && resetMinutes !== null;
  const resetTime = hasReset ? formatResetTime(window.resets_at) : null;
  const resetDuration = hasReset ? formatDuration(resetMinutes) : null;

  return (
    <div className="cb-window-wrap">
      <div className="cb-window">
        <span className="cb-window-label">{label}</span>
        <div className="cb-bar-wrap">
          <div className="cb-bar">
            <div
              className={`cb-fill ${usageClass}`}
              style={{ width: `${Math.min(100, Math.max(0, utilization)).toFixed(1)}%` }}
            />
          </div>
          <span className="cb-percent">{utilization.toFixed(0)}%</span>
        </div>
      </div>
      {hasReset && <div className="cb-reset">{resetTime} ({resetDuration})</div>}
    </div>
  );
};

const ActiveCard = ({ data }) => {
  const hasExtraUsage = data.extra_usage?.is_enabled;
  const updatedLabel = formatUpdatedTime(data.updated_at);

  return (
    <Frame>
      <div className="cb-header">
        <span className="cb-title">Claude Code</span>
        <span className="cb-pill">Live</span>
      </div>
      <div className="cb-windows">
        <UsageWindow label="5-hour" window={data.five_hour} showReset />
        <UsageWindow label="7-day" window={data.seven_day} showReset />
        <UsageWindow label="Sonnet" window={data.seven_day_sonnet} />
        {data.seven_day_opus && <UsageWindow label="Opus" window={data.seven_day_opus} />}
      </div>
      {hasExtraUsage && (
        <div className="cb-extra">
          Extra usage {data.extra_usage.utilization != null && `· ${data.extra_usage.utilization.toFixed(0)}%`}
        </div>
      )}
      <div className="cb-updated">Updated {updatedLabel}</div>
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
  if (!trimmed) return null;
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
