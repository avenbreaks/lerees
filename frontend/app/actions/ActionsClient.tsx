"use client";

import { useState } from "react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { apiBase } from "@/lib/api";

type ActionSummary = {
  id: string;
  label: string;
  confirm: boolean;
  timeoutMs: number;
};

type Props = {
  actions: ActionSummary[];
};

export default function ActionsClient({ actions }: Props) {
  const [running, setRunning] = useState<string | null>(null);
  const [outputs, setOutputs] = useState<Record<string, string>>({});

  async function runAction(action: ActionSummary) {
    if (action.confirm) {
      const accepted = window.confirm(`Run dangerous action '${action.label}'?`);
      if (!accepted) {
        return;
      }
    }

    setRunning(action.id);
    try {
      const res = await fetch(`${apiBase()}/api/actions/${action.id}/run`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ confirmed: action.confirm })
      });
      const json = await res.json();
      if (!json.ok) {
        setOutputs((prev) => ({ ...prev, [action.id]: `${json.error?.code}: ${json.error?.message}` }));
        return;
      }

      const out = json.data || {};
      const text = [`exitCode=${out.exitCode}`, `durationMs=${out.durationMs}`, "", out.stdout || "", out.stderr || ""]
        .filter(Boolean)
        .join("\n");

      setOutputs((prev) => ({ ...prev, [action.id]: text }));
    } catch (error) {
      const message = error instanceof Error ? error.message : "Unknown action error";
      setOutputs((prev) => ({ ...prev, [action.id]: message }));
    } finally {
      setRunning(null);
    }
  }

  if (actions.length === 0) {
    return <section className="section empty">No actions configured.</section>;
  }

  return (
    <div className="page-stack">
      {actions.map((action) => (
        <section className="section" key={action.id}>
          <div className="section-head">
            <div>
              <h3 className="section-title">{action.label}</h3>
              <p className="section-sub mono">action/{action.id}</p>
            </div>
            <div className="actions-row">
              <Badge className="mono" variant="outline">
                timeout {action.timeoutMs}ms
              </Badge>
              {action.confirm && <Badge variant="warning">confirm required</Badge>}
            </div>
          </div>

          <Button variant="outline" onClick={() => runAction(action)} disabled={running === action.id}>
            {running === action.id ? "Running..." : "Run action"}
          </Button>

          {outputs[action.id] && <pre className="console">{outputs[action.id]}</pre>}
        </section>
      ))}
    </div>
  );
}
