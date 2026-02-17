"use client";

import { useEffect, useMemo, useState } from "react";

type LogSource = { name: string; kind: string };

type ServerEvent = {
  event: string;
  payload: {
    source?: string;
    line?: string;
    timestamp?: string;
    code?: string;
    message?: string;
    dropped?: number;
    policy?: string;
    scope?: string;
  };
};

type LogLine = {
  id: number;
  timestamp: string;
  source: string;
  line: string;
};

function toDisplayTimestamp(raw: string | undefined): string {
  if (!raw) {
    return new Date().toLocaleTimeString();
  }

  const date = new Date(raw);
  if (Number.isNaN(date.getTime())) {
    return raw;
  }

  return date.toLocaleTimeString();
}

export default function LogsPage() {
  const [sources, setSources] = useState<LogSource[]>([]);
  const [selectedSource, setSelectedSource] = useState<string>("");
  const [lines, setLines] = useState<LogLine[]>([]);
  const [error, setError] = useState<string>("");
  const [connection, setConnection] = useState<"connecting" | "live" | "offline">("connecting");

  const base = process.env.NEXT_PUBLIC_API_BASE || "http://127.0.0.1:4000";
  const wsUrl = useMemo(
    () => base.replace("http://", "ws://").replace("https://", "wss://") + "/ws/logs",
    [base]
  );

  useEffect(() => {
    let mounted = true;
    fetch(`${base}/api/logs/sources`, { cache: "no-store" })
      .then((res) => res.json())
      .then((json) => {
        if (!mounted) {
          return;
        }
        if (!json.ok) {
          setError(json.error?.message || "Failed loading log sources");
          return;
        }
        const list = (json.data?.sources || []) as LogSource[];
        setSources(list);
        if (list.length > 0) {
          setSelectedSource(list[0].name);
        }
      })
      .catch((err) => {
        setError(err instanceof Error ? err.message : "Unknown logs source error");
        setConnection("offline");
      });

    return () => {
      mounted = false;
    };
  }, [base]);

  useEffect(() => {
    if (!selectedSource) {
      setConnection("offline");
      return;
    }

    setLines([]);
    setConnection("connecting");
    const ws = new WebSocket(wsUrl);
    ws.onopen = () => {
      setConnection("live");
      ws.send(JSON.stringify({ type: "subscribe", source: selectedSource }));
    };

    ws.onmessage = (event) => {
      try {
        const msg = JSON.parse(String(event.data)) as ServerEvent;
        if (msg.event === "logs:line") {
          const source = msg.payload.source || selectedSource;
          const line = msg.payload.line || "";
          setLines((prev) => [
            {
              id: Date.now() + prev.length,
              timestamp: toDisplayTimestamp(msg.payload.timestamp),
              source,
              line
            },
            ...prev
          ].slice(0, 200));
        } else if (msg.event === "logs:dropped") {
          const dropped = msg.payload.dropped ?? 0;
          const policy = msg.payload.policy || "drop_oldest";
          const scope = msg.payload.scope || "subscriber";

          setLines((prev) => [
            {
              id: Date.now() + prev.length,
              timestamp: toDisplayTimestamp(undefined),
              source: selectedSource,
              line: `[dropped=${dropped}] policy=${policy} scope=${scope}`
            },
            ...prev
          ].slice(0, 200));
        } else if (msg.event === "error") {
          setError(msg.payload.message || "Log stream error");
        }
      } catch {
        setLines((prev) => [
          {
            id: Date.now() + prev.length,
            timestamp: toDisplayTimestamp(undefined),
            source: selectedSource,
            line: String(event.data)
          },
          ...prev
        ].slice(0, 200));
      }
    };

    ws.onerror = () => {
      setConnection("offline");
      setError("WebSocket connection error");
    };

    ws.onclose = () => {
      setConnection("offline");
    };

    return () => ws.close();
  }, [selectedSource, wsUrl]);

  const connectionLabel =
    connection === "live" ? "Streaming" : connection === "connecting" ? "Connecting" : "Offline";

  return (
    <div className="page-stack">
      <header className="page-head">
        <h2 className="page-title">Logs</h2>
        <p className="page-desc">Realtime stream via `/ws/logs` + source list dari `/api/logs/sources`.</p>
        <div className="actions-row">
          <label className="field" htmlFor="source">
            <span>Source</span>
            <select
              id="source"
              className="select"
              value={selectedSource}
              onChange={(event) => setSelectedSource(event.target.value)}
              disabled={sources.length === 0}
            >
              {sources.map((source) => (
                <option key={source.name} value={source.name}>
                  {source.name} ({source.kind})
                </option>
              ))}
            </select>
          </label>
          <span className={`status-chip ${connection === "live" ? "chip-ok" : connection === "connecting" ? "chip-warn" : "chip-bad"}`}>
            {connectionLabel}
          </span>
          <button className="button-ghost" type="button" onClick={() => setLines([])}>
            Clear stream
          </button>
        </div>
        {error && <p className="error-text">{error}</p>}
      </header>

      <section className="section">
        <div className="table-wrap">
          <table className="data-table">
            <thead>
              <tr>
                <th>Timestamp</th>
                <th>Source</th>
                <th>Line</th>
              </tr>
            </thead>
            <tbody>
              {lines.length === 0 && (
                <tr>
                  <td className="muted" colSpan={3}>
                    No logs yet. Keep this page open and trigger activity from your service.
                  </td>
                </tr>
              )}
              {lines.map((entry) => (
                <tr key={entry.id}>
                  <td className="mono">{entry.timestamp}</td>
                  <td>
                    <span className="tag">{entry.source}</span>
                  </td>
                  <td>
                    <code className="line-break">{entry.line}</code>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>
    </div>
  );
}
