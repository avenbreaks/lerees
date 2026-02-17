import Link from "next/link";

import { fetchEnvelope } from "@/lib/api";

type PingData = { pong: boolean };

type ConfigLog = {
  name: string;
  type: string;
  maxLines: number;
  rateLimitPerSec: number;
};

type ActionSummary = {
  id: string;
  label: string;
  confirm: boolean;
  timeoutMs: number;
};

type ConfigData = {
  project: { name: string; timezone: string };
  servicesCount: number;
  logs: ConfigLog[];
  actions: ActionSummary[];
  dbEnabled: boolean;
  security: {
    commandAllowlist: string[];
    outputLimits: { maxBytes: number; maxLines: number };
  };
};

type ServiceStatus = {
  name: string;
  url: string;
  health_url: string;
  ok: boolean;
  status_code?: number | null;
  latency_ms?: number | null;
  error?: string | null;
  checked_at: string;
};

type ServiceSignal = {
  errorStreak: number;
  lastError?: string | null;
  lastOkAt?: string | null;
};

type ServiceMeta = {
  lastRefreshAt?: string | null;
  lastRefreshSource?: string | null;
  refreshCount: number;
  staleAfterMs: number;
  stale: boolean;
  serviceSignals: Record<string, ServiceSignal>;
};

type ServicesData = { services: ServiceStatus[]; meta: ServiceMeta };

type LogSource = { name: string; kind: string };
type LogsData = { sources: LogSource[] };
type ActionsData = { actions: ActionSummary[] };

type EnvEntry = { key: string; value: string };
type EnvData = { env: EnvEntry[] };

type DbTarget = {
  name: string;
  type: string;
  ok: boolean;
  latency_ms?: number | null;
  error?: string | null;
};

type DbData = { enabled: boolean; targets: DbTarget[] };

function formatTimestamp(value: string | null | undefined): string {
  if (!value) {
    return "-";
  }

  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return value;
  }

  return date.toLocaleString();
}

function latencyLabel(value: number | null | undefined): string {
  if (value == null) {
    return "-";
  }

  return `${Math.round(value)} ms`;
}

export default async function HomePage() {
  const [ping, config, statuses, logs, actions, env, db] = await Promise.all([
    fetchEnvelope<PingData>("/api/ping"),
    fetchEnvelope<ConfigData>("/api/config"),
    fetchEnvelope<ServicesData>("/api/services/status"),
    fetchEnvelope<LogsData>("/api/logs/sources"),
    fetchEnvelope<ActionsData>("/api/actions"),
    fetchEnvelope<EnvData>("/api/env"),
    fetchEnvelope<DbData>("/api/db/status")
  ]);

  const services = statuses.data?.services || [];
  const servicesMeta = statuses.data?.meta;
  const configuredLogs = config.data?.logs || [];
  const actionList = actions.data?.actions || config.data?.actions || [];
  const envEntries = env.data?.env || [];
  const dbTargets = db.data?.targets || [];

  const totalServices = services.length;
  const healthyServices = services.filter((service) => service.ok).length;
  const failingServices = Math.max(totalServices - healthyServices, 0);
  const avgLatency =
    services.length > 0
      ? Math.round(
          services.reduce((sum, service) => sum + (service.latency_ms ?? 0), 0) / Math.max(services.length, 1)
        )
      : null;

  const requiresConfirm = actionList.filter((action) => action.confirm).length;
  const maskedEnvCount = envEntries.filter((entry) => entry.value.includes("*")).length;
  const dbHealthyCount = dbTargets.filter((target) => target.ok).length;
  const dbTargetCount = dbTargets.length;

  const bars = Array.from({ length: 40 }, (_, index) => {
    if (services.length === 0) {
      return "neutral";
    }

    const service = services[index % services.length];
    return service.ok ? "ok" : "bad";
  });

  const endpointSummary = [
    { label: "/api/ping", res: ping },
    { label: "/api/config", res: config },
    { label: "/api/services/status", res: statuses },
    { label: "/api/logs/sources", res: logs },
    { label: "/api/actions", res: actions },
    { label: "/api/env", res: env },
    { label: "/api/db/status", res: db }
  ];

  return (
    <div className="page-stack">
      <header className="page-head">
        <h2 className="page-title">{config.data?.project.name || "Dashboard"}</h2>
        <p className="page-desc">
          Full backend integration summary for lerees. Semua panel di bawah ditenagai endpoint API aktual.
        </p>
        <div className="actions-row">
          <span className="status-chip chip-muted">timezone: {config.data?.project.timezone || "-"}</span>
          <span className={ping.ok && ping.data?.pong ? "status-chip chip-ok" : "status-chip chip-bad"}>
            backend {ping.ok && ping.data?.pong ? "online" : "offline"}
          </span>
          {servicesMeta?.stale ? <span className="status-chip chip-warn">service cache stale</span> : null}
        </div>
      </header>

      <section className="card-grid">
        <article className="card">
          <p className="metric-label">Services</p>
          <p className="metric-value">
            {healthyServices}/{totalServices || 0}
          </p>
          <p className="metric-foot">healthy monitors</p>
        </article>

        <article className="card">
          <p className="metric-label">Failing</p>
          <p className="metric-value">{failingServices}</p>
          <p className="metric-foot">services with failed checks</p>
        </article>

        <article className="card">
          <p className="metric-label">Avg Latency</p>
          <p className="metric-value">{latencyLabel(avgLatency)}</p>
          <p className="metric-foot">across service checks</p>
        </article>

        <article className="card">
          <p className="metric-label">Log Sources</p>
          <p className="metric-value">{logs.data?.sources?.length || 0}</p>
          <p className="metric-foot">{configuredLogs.length} configured in /api/config</p>
        </article>

        <article className="card">
          <p className="metric-label">Actions</p>
          <p className="metric-value">{actionList.length}</p>
          <p className="metric-foot">{requiresConfirm} requiring confirmation</p>
        </article>

        <article className="card">
          <p className="metric-label">Env Keys</p>
          <p className="metric-value">{envEntries.length}</p>
          <p className="metric-foot">{maskedEnvCount} masked values</p>
        </article>

        <article className="card">
          <p className="metric-label">DB Targets</p>
          <p className="metric-value">{db.data?.enabled ? `${dbHealthyCount}/${dbTargetCount}` : "disabled"}</p>
          <p className="metric-foot">healthy database targets</p>
        </article>
      </section>

      <section className="section">
        <div className="section-head">
          <div>
            <h3 className="section-title">Service Pulse</h3>
            <p className="section-sub">
              Last refresh: {formatTimestamp(servicesMeta?.lastRefreshAt || statuses.timestamp)} · source:{" "}
              {servicesMeta?.lastRefreshSource || "-"} · refresh count: {servicesMeta?.refreshCount ?? 0}
            </p>
          </div>
          <div className="section-actions">
            <Link href="/services" className="button-ghost">
              Open services
            </Link>
          </div>
        </div>

        <div className="service-strip">
          {bars.map((state, index) => (
            <span key={`${state}-${index}`} className={state} />
          ))}
        </div>
      </section>

      <div className="split-grid">
        <section className="section">
          <div className="section-head">
            <div>
              <h3 className="section-title">API Integration Status</h3>
              <p className="section-sub">Dashboard checks every backend endpoint used by this frontend.</p>
            </div>
          </div>
          <ul className="list">
            {endpointSummary.map((item) => (
              <li key={item.label} className="list-item">
                <div>
                  <p className="mono">{item.label}</p>
                  <p className="muted">{formatTimestamp(item.res.timestamp)}</p>
                </div>
                <span className={item.res.ok ? "status-chip chip-ok" : "status-chip chip-bad"}>
                  {item.res.ok ? "ok" : item.res.error?.code || "error"}
                </span>
              </li>
            ))}
          </ul>
        </section>

        <section className="section">
          <div className="section-head">
            <div>
              <h3 className="section-title">DB Status</h3>
              <p className="section-sub">Source: `/api/db/status`</p>
            </div>
          </div>
          {!db.ok && <p className="error-text">{db.error?.message}</p>}
          {db.data?.enabled ? (
            <ul className="list">
              {dbTargets.map((target) => (
                <li key={target.name} className="list-item">
                  <div>
                    <p>{target.name}</p>
                    <p className="muted mono">{target.type}</p>
                  </div>
                  <div className="actions-row">
                    <span className={target.ok ? "status-chip chip-ok" : "status-chip chip-bad"}>
                      {target.ok ? "ok" : "failed"}
                    </span>
                    <span className="status-chip chip-muted">{latencyLabel(target.latency_ms)}</span>
                  </div>
                </li>
              ))}
            </ul>
          ) : (
            <p className="empty">DB ping belum diaktifkan pada config.</p>
          )}
        </section>
      </div>

      <section className="section">
        <div className="section-head">
          <div>
            <h3 className="section-title">Services Snapshot</h3>
            <p className="section-sub">Source: `/api/services/status`</p>
          </div>
          <span className={failingServices > 0 ? "status-chip chip-bad" : "status-chip chip-ok"}>
            {failingServices > 0 ? `${failingServices} failing` : "all healthy"}
          </span>
        </div>

        {statuses.ok ? (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Status</th>
                  <th>Name</th>
                  <th>Health URL</th>
                  <th>Code</th>
                  <th>Latency</th>
                  <th>Checked</th>
                  <th>Error</th>
                </tr>
              </thead>
              <tbody>
                {services.map((service) => (
                  <tr key={service.name}>
                    <td>
                      <span className={service.ok ? "dot ok" : "dot bad"} />
                    </td>
                    <td className="mono">{service.name}</td>
                    <td className="mono">{service.health_url}</td>
                    <td>{service.status_code ?? "-"}</td>
                    <td>{latencyLabel(service.latency_ms)}</td>
                    <td>{formatTimestamp(service.checked_at)}</td>
                    <td className="line-break">{service.error || "-"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <p className="error-text">{statuses.error?.message || "failed loading service snapshot"}</p>
        )}
      </section>

      <section className="section">
        <div className="section-head">
          <div>
            <h3 className="section-title">Runtime Config</h3>
            <p className="section-sub">Source: `/api/config`</p>
          </div>
        </div>
        {!config.ok && <p className="error-text">{config.error?.message}</p>}
        <div className="split-grid">
          <div>
            <p className="muted">allowlisted binaries</p>
            <div className="actions-row" style={{ marginTop: "0.4rem" }}>
              {(config.data?.security.commandAllowlist || []).map((binary) => (
                <span className="tag mono" key={binary}>
                  {binary}
                </span>
              ))}
              {(config.data?.security.commandAllowlist || []).length === 0 && (
                <span className="empty">no binaries configured</span>
              )}
            </div>
          </div>

          <div>
            <p className="muted">frontend routes</p>
            <div className="actions-row" style={{ marginTop: "0.4rem" }}>
              <Link href="/services" className="tag">
                /services
              </Link>
              <Link href="/logs" className="tag">
                /logs
              </Link>
              <Link href="/env" className="tag">
                /env
              </Link>
              <Link href="/actions" className="tag">
                /actions
              </Link>
            </div>
          </div>
        </div>
      </section>
    </div>
  );
}
