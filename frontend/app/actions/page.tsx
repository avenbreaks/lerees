import { Card, CardContent } from "@/components/ui/card";
import { fetchEnvelope } from "@/lib/api";

import ActionsClient from "./ActionsClient";

type ActionSummary = {
  id: string;
  label: string;
  confirm: boolean;
  timeoutMs: number;
};

type ActionsData = { actions: ActionSummary[] };

export default async function ActionsPage() {
  const actionsRes = await fetchEnvelope<ActionsData>("/api/actions");
  const actions = actionsRes.data?.actions || [];
  const requiresConfirm = actions.filter((action) => action.confirm).length;

  return (
    <div className="page-stack">
      <header className="page-head">
        <h2 className="page-title">Quick Actions</h2>
        <p className="page-desc">
          Run configured commands via <code className="mono">/api/actions/{"{id}"}/run</code> with allowlist enforcement.
        </p>
      </header>

      <section className="card-grid">
        <Card>
          <CardContent>
            <p className="metric-label">Total Actions</p>
            <p className="metric-value">{actions.length}</p>
            <p className="metric-foot">loaded from backend config</p>
          </CardContent>
        </Card>
        <Card>
          <CardContent>
            <p className="metric-label">Confirm Required</p>
            <p className="metric-value">{requiresConfirm}</p>
            <p className="metric-foot">dangerous actions</p>
          </CardContent>
        </Card>
      </section>

      {!actionsRes.ok && <p className="error-text">{actionsRes.error?.message}</p>}
      <ActionsClient actions={actions} />
    </div>
  );
}
