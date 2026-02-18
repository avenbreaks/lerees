"use client";

import { useMemo, useState } from "react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { apiBase } from "@/lib/api";

type ServiceRow = {
  name: string;
  url: string;
  health: { path: string; intervalMs: number; timeoutMs: number };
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

type ServicesStatusMeta = {
  lastRefreshAt?: string | null;
  lastRefreshSource?: string | null;
  refreshCount: number;
  staleAfterMs: number;
  stale: boolean;
  serviceSignals: Record<string, ServiceSignal>;
};

type SnapshotData = {
  services: ServiceStatus[];
  meta: ServicesStatusMeta;
};

type Props = {
  services: ServiceRow[];
  initialStatuses: ServiceStatus[];
  initialMeta: ServicesStatusMeta | null;
  initialError: string;
};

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

function toLatencyLabel(value: number | null | undefined): string {
  if (value == null) {
    return "-";
  }

  return `${Math.round(value)} ms`;
}

export default function ServicesClient({ services, initialStatuses, initialMeta, initialError }: Props) {
  const [statuses, setStatuses] = useState<ServiceStatus[]>(initialStatuses);
  const [meta, setMeta] = useState<ServicesStatusMeta | null>(initialMeta);
  const [refreshing, setRefreshing] = useState(false);
  const [error, setError] = useState(initialError);

  const statusMap = useMemo(() => new Map(statuses.map((status) => [status.name, status])), [statuses]);
  const healthyCount = statuses.filter((status) => status.ok).length;
  const failingCount = Math.max(statuses.length - healthyCount, 0);

  async function refresh() {
    setRefreshing(true);
    setError("");

    try {
      const response = await fetch(`${apiBase()}/api/services/status/refresh`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({})
      });
      const json = (await response.json()) as { ok: boolean; data?: SnapshotData; error?: { message?: string } };

      if (!response.ok || !json.ok || !json.data) {
        setError(json.error?.message || `refresh failed with status ${response.status}`);
        return;
      }

      setStatuses(json.data.services || []);
      setMeta(json.data.meta || null);
    } catch (requestError) {
      setError(requestError instanceof Error ? requestError.message : "refresh request failed");
    } finally {
      setRefreshing(false);
    }
  }

  return (
    <>
      <section className="card-grid">
        <Card>
          <CardContent>
            <p className="metric-label">Healthy</p>
            <p className="metric-value">{healthyCount}</p>
            <p className="metric-foot">from live snapshot</p>
          </CardContent>
        </Card>
        <Card>
          <CardContent>
            <p className="metric-label">Failing</p>
            <p className="metric-value">{failingCount}</p>
            <p className="metric-foot">needs attention</p>
          </CardContent>
        </Card>
        <Card>
          <CardContent>
            <p className="metric-label">Last Refresh</p>
            <p className="metric-value">{formatTimestamp(meta?.lastRefreshAt)}</p>
            <p className="metric-foot">source: {meta?.lastRefreshSource || "-"}</p>
          </CardContent>
        </Card>
      </section>

      <section className="section">
        <div className="section-head">
          <div>
            <h3 className="section-title">Monitor Snapshot</h3>
            <p className="section-sub">
              refresh count: {meta?.refreshCount ?? 0} · stale: {meta?.stale ? "yes" : "no"} · staleAfter:{" "}
              {meta?.staleAfterMs ?? 0} ms
            </p>
          </div>
          <div className="section-actions">
            <Button variant="outline" onClick={refresh} disabled={refreshing}>
              {refreshing ? "Refreshing..." : "Refresh status"}
            </Button>
          </div>
        </div>

        {error && <p className="error-text">{error}</p>}

        <div className="table-wrap">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Status</TableHead>
                <TableHead>Name</TableHead>
                <TableHead>URL</TableHead>
                <TableHead>Health</TableHead>
                <TableHead>Code</TableHead>
                <TableHead>Latency</TableHead>
                <TableHead>Error Streak</TableHead>
                <TableHead>Checked</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {services.map((service) => {
                const status = statusMap.get(service.name);
                const signal = meta?.serviceSignals?.[service.name];
                return (
                  <TableRow key={service.name}>
                    <TableCell>
                      <Badge variant={status?.ok ? "success" : "destructive"}>{status?.ok ? "up" : "down"}</Badge>
                    </TableCell>
                    <TableCell className="mono">{service.name}</TableCell>
                    <TableCell className="mono">{service.url}</TableCell>
                    <TableCell className="mono">{service.health.path}</TableCell>
                    <TableCell>{status?.status_code ?? "-"}</TableCell>
                    <TableCell>{toLatencyLabel(status?.latency_ms)}</TableCell>
                    <TableCell>{signal?.errorStreak ?? 0}</TableCell>
                    <TableCell>{formatTimestamp(status?.checked_at)}</TableCell>
                  </TableRow>
                );
              })}
            </TableBody>
          </Table>
        </div>
      </section>
    </>
  );
}
