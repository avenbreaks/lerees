import Link from "next/link";

import { Badge, badgeVariants } from "@/components/ui/badge";
import { buttonVariants } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { fetchEnvelope } from "@/lib/api";
import { cn } from "@/lib/utils";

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
          <Badge variant="muted">timezone: {config.data?.project.timezone || "-"}</Badge>
          <Badge variant={ping.ok && ping.data?.pong ? "success" : "destructive"}>
            backend {ping.ok && ping.data?.pong ? "online" : "offline"}
          </Badge>
          {servicesMeta?.stale ? <Badge variant="warning">service cache stale</Badge> : null}
        </div>
      </header>

      <section className="card-grid">
        <Card>
          <CardContent>
            <p className="metric-label">Services</p>
            <p className="metric-value">
              {healthyServices}/{totalServices || 0}
            </p>
            <p className="metric-foot">healthy monitors</p>
          </CardContent>
        </Card>

        <Card>
          <CardContent>
            <p className="metric-label">Failing</p>
            <p className="metric-value">{failingServices}</p>
            <p className="metric-foot">services with failed checks</p>
          </CardContent>
        </Card>

        <Card>
          <CardContent>
            <p className="metric-label">Avg Latency</p>
            <p className="metric-value">{latencyLabel(avgLatency)}</p>
            <p className="metric-foot">across service checks</p>
          </CardContent>
        </Card>

        <Card>
          <CardContent>
            <p className="metric-label">Log Sources</p>
            <p className="metric-value">{logs.data?.sources?.length || 0}</p>
            <p className="metric-foot">{configuredLogs.length} configured in /api/config</p>
          </CardContent>
        </Card>

        <Card>
          <CardContent>
            <p className="metric-label">Actions</p>
            <p className="metric-value">{actionList.length}</p>
            <p className="metric-foot">{requiresConfirm} requiring confirmation</p>
          </CardContent>
        </Card>

        <Card>
          <CardContent>
            <p className="metric-label">Env Keys</p>
            <p className="metric-value">{envEntries.length}</p>
            <p className="metric-foot">{maskedEnvCount} masked values</p>
          </CardContent>
        </Card>

        <Card>
          <CardContent>
            <p className="metric-label">DB Targets</p>
            <p className="metric-value">{db.data?.enabled ? `${dbHealthyCount}/${dbTargetCount}` : "disabled"}</p>
            <p className="metric-foot">healthy database targets</p>
          </CardContent>
        </Card>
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
            <Link href="/services" className={buttonVariants({ variant: "outline", size: "sm" })}>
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
                <Badge variant={item.res.ok ? "success" : "destructive"}>
                  {item.res.ok ? "ok" : item.res.error?.code || "error"}
                </Badge>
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
                    <Badge variant={target.ok ? "success" : "destructive"}>{target.ok ? "ok" : "failed"}</Badge>
                    <Badge variant="muted">{latencyLabel(target.latency_ms)}</Badge>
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
          <Badge variant={failingServices > 0 ? "destructive" : "success"}>
            {failingServices > 0 ? `${failingServices} failing` : "all healthy"}
          </Badge>
        </div>

        {statuses.ok ? (
          <div className="table-wrap">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Status</TableHead>
                  <TableHead>Name</TableHead>
                  <TableHead>Health URL</TableHead>
                  <TableHead>Code</TableHead>
                  <TableHead>Latency</TableHead>
                  <TableHead>Checked</TableHead>
                  <TableHead>Error</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {services.map((service) => (
                  <TableRow key={service.name}>
                    <TableCell>
                      <span className={service.ok ? "dot ok" : "dot bad"} />
                    </TableCell>
                    <TableCell className="mono">{service.name}</TableCell>
                    <TableCell className="mono">{service.health_url}</TableCell>
                    <TableCell>{service.status_code ?? "-"}</TableCell>
                    <TableCell>{latencyLabel(service.latency_ms)}</TableCell>
                    <TableCell>{formatTimestamp(service.checked_at)}</TableCell>
                    <TableCell className="line-break">{service.error || "-"}</TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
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
                <Badge className="mono" variant="outline" key={binary}>
                  {binary}
                </Badge>
              ))}
              {(config.data?.security.commandAllowlist || []).length === 0 && (
                <span className="empty">no binaries configured</span>
              )}
            </div>
          </div>

          <div>
            <p className="muted">frontend routes</p>
            <div className="actions-row" style={{ marginTop: "0.4rem" }}>
              <Link href="/services" className={cn(badgeVariants({ variant: "muted" }), "mono route-pill")}>
                /services
              </Link>
              <Link href="/logs" className={cn(badgeVariants({ variant: "muted" }), "mono route-pill")}>
                /logs
              </Link>
              <Link href="/env" className={cn(badgeVariants({ variant: "muted" }), "mono route-pill")}>
                /env
              </Link>
              <Link href="/actions" className={cn(badgeVariants({ variant: "muted" }), "mono route-pill")}>
                /actions
              </Link>
            </div>
          </div>
        </div>
      </section>
    </div>
  );
}
