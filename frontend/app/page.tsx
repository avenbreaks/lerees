import Link from "next/link";

import { fetchEnvelope } from "@/lib/api";

type PingData = { pong?: boolean };

type ServiceStatus = {
  name: string;
  ok: boolean;
  latency_ms?: number;
  error?: string | null;
};

type ServicesData = { services: ServiceStatus[] };

export default async function HomePage() {
  const ping = await fetchEnvelope<PingData>("/api/ping");
  const statuses = await fetchEnvelope<ServicesData>("/api/services/status");

  return (
    <>
      <section>
        <h2>Dashboard</h2>
        <p>Backend status: {ping.ok && ping.data?.pong ? "OK" : "DOWN"}</p>
        {!ping.ok && <p className="error">{ping.error?.message}</p>}
      </section>

      <section>
        <h3>Service Snapshot</h3>
        {statuses.ok ? (
          <table>
            <thead>
              <tr>
                <th>Name</th>
                <th>Status</th>
                <th>Latency</th>
                <th>Error</th>
              </tr>
            </thead>
            <tbody>
              {(statuses.data?.services || []).map((service) => (
                <tr key={service.name}>
                  <td>{service.name}</td>
                  <td>{service.ok ? "UP" : "DOWN"}</td>
                  <td>{service.latency_ms ?? "-"} ms</td>
                  <td>{service.error || "-"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        ) : (
          <p className="error">{statuses.error?.message}</p>
        )}
      </section>

      <section>
        <h3>Shortcuts</h3>
        <p>
          <Link href="/services">Services</Link> · <Link href="/logs">Logs</Link> ·{" "}
          <Link href="/env">Env</Link> · <Link href="/actions">Actions</Link>
        </p>
      </section>
    </>
  );
}
