"use client";

import { useMemo, useState } from "react";

import { Input } from "@/components/ui/input";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";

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
          <Input
            id="env-filter"
            type="search"
            placeholder="DATABASE, TOKEN, API..."
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
        </label>
      </div>

      <div className="table-wrap">
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>Key</TableHead>
              <TableHead>Value</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {filteredEntries.length === 0 && (
              <TableRow>
                <TableCell className="muted" colSpan={2}>
                  No env entry matches that filter.
                </TableCell>
              </TableRow>
            )}
            {filteredEntries.map((entry) => (
              <TableRow key={entry.key}>
                <TableCell className="mono">{entry.key}</TableCell>
                <TableCell className="mono">{entry.value}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </div>
    </section>
  );
}
