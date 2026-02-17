"use client";

import { useMemo, useState } from "react";

type EnvEntry = { key: string; value: string };

type Props = {
  entries: EnvEntry[];
};

export default function EnvClient({ entries }: Props) {
  const [query, setQuery] = useState("");

  const filteredEntries = useMemo(() => {
    const normalized = query.trim().toLowerCase();
    if (!normalized) {
      return entries;
    }

    return entries.filter((entry) => entry.key.toLowerCase().includes(normalized));
  }, [entries, query]);

  return (
    <section className="section">
      <div className="section-head">
        <div>
          <h3 className="section-title">Masked Variables</h3>
          <p className="section-sub">Values stay redacted; frontend hanya menampilkan apa yang dikirim backend.</p>
        </div>

        <label className="field" htmlFor="env-filter">
          <span>Filter key</span>
          <input
            className="input"
            id="env-filter"
            type="search"
            placeholder="DATABASE, TOKEN, API..."
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
        </label>
      </div>

      <div className="table-wrap">
        <table className="data-table">
          <thead>
            <tr>
              <th>Key</th>
              <th>Value</th>
            </tr>
          </thead>
          <tbody>
            {filteredEntries.length === 0 && (
              <tr>
                <td className="muted" colSpan={2}>
                  No env entry matches that filter.
                </td>
              </tr>
            )}
            {filteredEntries.map((entry) => (
              <tr key={entry.key}>
                <td className="mono">{entry.key}</td>
                <td className="mono">{entry.value}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}
