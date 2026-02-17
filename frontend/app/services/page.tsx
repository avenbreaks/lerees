import { fetchEnvelope } from "@/lib/api";

type ServiceRow = {
  name: string;
  url: string;
  health: { path: string; intervalMs: number; timeoutMs: number };
};

type ServicesList = { services: ServiceRow[] };
type ServiceStatus = {
  name: string;
  ok: boolean;
  status_code?: number | null;
  latency_ms?: number | null;
  error?: string | null;
};
type ServicesStatusList = { services: ServiceStatus[] };

export default async function ServicesPage() {
  const serviceRes = await fetchEnvelope<ServicesList>("/api/services");
  const statusRes = await fetchEnvelope<ServicesStatusList>("/api/services/status");

  const statusMap = new Map((statusRes.data?.services || []).map((row) => [row.name, row]));

  return (
    <section>
      <h2>Services</h2>
      {!serviceRes.ok && <p className="error">{serviceRes.error?.message}</p>}
      <table>
        <thead>
          <tr>
            <th>Name</th>
            <th>URL</th>
            <th>Health Path</th>
            <th>Status</th>
            <th>Latency</th>
          </tr>
        </thead>
        <tbody>
          {(serviceRes.data?.services || []).map((service) => {
            const status = statusMap.get(service.name);
            return (
              <tr key={service.name}>
                <td>{service.name}</td>
                <td>{service.url}</td>
                <td>{service.health.path}</td>
                <td>{status?.ok ? "UP" : "DOWN"}</td>
                <td>{status?.latency_ms ?? "-"} ms</td>
              </tr>
            );
          })}
        </tbody>
      </table>
      {!statusRes.ok && <p className="error">{statusRes.error?.message}</p>}
    </section>
  );
}
