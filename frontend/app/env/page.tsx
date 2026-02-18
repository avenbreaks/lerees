import { Card, CardContent } from "@/components/ui/card";
import { fetchEnvelope } from "@/lib/api";

import EnvClient from "./EnvClient";

type EnvEntry = { key: string; value: string };
type EnvData = { env: EnvEntry[] };

export default async function EnvPage() {
  const envRes = await fetchEnvelope<EnvData>("/api/env");
  const entries = envRes.data?.env || [];
  const masked = entries.filter((entry) => entry.value.includes("*")).length;

  return (
    <div className="page-stack">
      <header className="page-head">
        <h2 className="page-title">Env Inspector</h2>
        <p className="page-desc">Masked environment view from `/api/env` with live filter.</p>
      </header>

      <section className="card-grid">
        <Card>
          <CardContent>
            <p className="metric-label">Total Keys</p>
            <p className="metric-value">{entries.length}</p>
            <p className="metric-foot">loaded from backend</p>
          </CardContent>
        </Card>
        <Card>
          <CardContent>
            <p className="metric-label">Masked Values</p>
            <p className="metric-value">{masked}</p>
            <p className="metric-foot">matched by mask patterns</p>
          </CardContent>
        </Card>
      </section>

      {!envRes.ok && <p className="error-text">{envRes.error?.message}</p>}
      <EnvClient entries={entries} />
    </div>
  );
}
