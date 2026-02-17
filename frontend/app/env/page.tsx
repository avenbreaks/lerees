import { fetchEnvelope } from "@/lib/api";

type EnvEntry = { key: string; value: string };
type EnvData = { env: EnvEntry[] };

export default async function EnvPage() {
  const envRes = await fetchEnvelope<EnvData>("/api/env");

  return (
    <section>
      <h2>Environment (Masked)</h2>
      {!envRes.ok && <p className="error">{envRes.error?.message}</p>}
      <table>
        <thead>
          <tr>
            <th>Key</th>
            <th>Value</th>
          </tr>
        </thead>
        <tbody>
          {(envRes.data?.env || []).map((entry) => (
            <tr key={entry.key}>
              <td>{entry.key}</td>
              <td>
                <code>{entry.value}</code>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
