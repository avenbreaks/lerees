import ActionsClient from "./ActionsClient";
import { fetchEnvelope } from "@/lib/api";

type ActionSummary = {
  id: string;
  label: string;
  confirm: boolean;
  timeoutMs: number;
};

type ActionsData = { actions: ActionSummary[] };

export default async function ActionsPage() {
  const actionsRes = await fetchEnvelope<ActionsData>("/api/actions");

  return (
    <section>
      <h2>Quick Actions</h2>
      {!actionsRes.ok && <p className="error">{actionsRes.error?.message}</p>}
      <ActionsClient actions={actionsRes.data?.actions || []} />
    </section>
  );
}
