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
  padding: 16px 20px;
  border-radius: 14px;
  min-width: 300px;
  max-width: 380px;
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
.cb-title {
  font-weight: 600;
  color: #e4e4e7;
  font-size: 14px;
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
  background: #22c55e;
  box-shadow: 0 0 6px rgba(34, 197, 94, 0.8);
}
.cb-windows {
  margin-top: 14px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.cb-window {
  background: rgba(255, 255, 255, 0.03);
  border-radius: 10px;
  padding: 12px;
}
.cb-window-header {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
}
.cb-label {
  font-size: 13px;
  font-weight: 600;
  color: #e4e4e7;
}
.cb-percent {
  font-size: 18px;
  font-weight: 700;
  color: #f4f4f5;
}
.cb-bar {
  width: 100%;
  background: rgba(255, 255, 255, 0.08);
  border-radius: 6px;
  height: 6px;
  margin-top: 8px;
  overflow: hidden;
}
.cb-fill {
  height: 100%;
  transition: width 0.35s ease;
}
.cb-fill--normal {
  background: linear-gradient(90deg, #22c55e, #10b981);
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
  font-size: 11px;
  color: #a1a1aa;
  margin-top: 6px;
}
.cb-extra {
  margin-top: 14px;
  padding: 10px 12px;
  border-radius: 10px;
  background: rgba(139, 92, 246, 0.12);
  border: 1px solid rgba(139, 92, 246, 0.35);
  font-size: 12px;
  color: #ddd6fe;
}
.cb-updated {
  margin-top: 12px;
  font-size: 11px;
  color: #71717a;
  text-align: right;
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

const formatDuration = (minutes = 0) => {
  const safe = Number.isFinite(minutes) ? minutes : 0;
  const totalMinutes = Math.max(0, Math.round(safe));
  const hours = Math.floor(totalMinutes / 60);
  const mins = totalMinutes % 60;
  if (hours === 0) return `${mins}m`;
  if (mins === 0) return `${hours}h`;
  return `${hours}h ${mins}m`;
};

const formatUpdatedLabel = (iso) => {
  const date = new Date(iso || Date.now());
  return date.toLocaleTimeString(undefined, {
    hour: 'numeric',
    minute: '2-digit',
    hour12: true,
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

const UsageWindow = ({ label, window }) => {
  if (!window) return null;

  const usageClass = usageClassMap[window.usage_level] ?? usageClassMap.normal;
  const resetIn = formatDuration(window.resets_in_minutes);

  return (
    <div className="cb-window">
      <div className="cb-window-header">
        <span className="cb-label">{label}</span>
        <span className="cb-percent">{window.utilization.toFixed(0)}%</span>
      </div>
      <div className="cb-bar">
        <div
          className={`cb-fill ${usageClass}`}
          style={{ width: `${Math.min(100, Math.max(0, window.utilization)).toFixed(1)}%` }}
        />
      </div>
      <div className="cb-reset">Resets in {resetIn}</div>
    </div>
  );
};

const ActiveCard = ({ data }) => {
  const updatedLabel = formatUpdatedLabel(data.updated_at);
  const hasExtraUsage = data.extra_usage?.is_enabled;

  return (
    <Frame>
      <div className="cb-header">
        <span className="cb-title">Claude Code Usage</span>
        <span className="cb-pill">Live</span>
      </div>
      <div className="cb-windows">
        <UsageWindow label="5-Hour Window" window={data.five_hour} />
        <UsageWindow label="7-Day (All Models)" window={data.seven_day} />
        <UsageWindow label="7-Day (Sonnet)" window={data.seven_day_sonnet} />
        {data.seven_day_opus && (
          <UsageWindow label="7-Day (Opus)" window={data.seven_day_opus} />
        )}
      </div>
      {hasExtraUsage && (
        <div className="cb-extra">
          Extra usage enabled
          {data.extra_usage.utilization != null && (
            <> · {data.extra_usage.utilization.toFixed(0)}% of limit</>
          )}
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
