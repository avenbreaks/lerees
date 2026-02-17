import { fetchEnvelope } from "@/lib/api";

import ServicesClient from "./ServicesClient";

type ServiceRow = {
  name: string;
  url: string;
  health: { path: string; intervalMs: number; timeoutMs: number };
};

type ServicesList = { services: ServiceRow[] };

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

type ServicesStatusList = {
  services: ServiceStatus[];
  meta: ServicesStatusMeta;
};

export default async function ServicesPage() {
  const serviceRes = await fetchEnvelope<ServicesList>("/api/services");
  const statusRes = await fetchEnvelope<ServicesStatusList>("/api/services/status");

  return (
    <div className="page-stack">
      <header className="page-head">
        <h2 className="page-title">Services</h2>
        <p className="page-desc">Monitor list + live health check data from `/api/services` and `/api/services/status`.</p>
      </header>

      {!serviceRes.ok && <p className="error-text">{serviceRes.error?.message}</p>}
      {!statusRes.ok && <p className="error-text">{statusRes.error?.message}</p>}

      <ServicesClient
        services={serviceRes.data?.services || []}
        initialStatuses={statusRes.data?.services || []}
        initialMeta={statusRes.data?.meta || null}
        initialError={statusRes.ok ? "" : statusRes.error?.message || "failed loading service status"}
      />
    </div>
  );
}
