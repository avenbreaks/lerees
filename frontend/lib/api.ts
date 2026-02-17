export type Envelope<T> = {
  ok: boolean;
  timestamp: string;
  data: T | null;
  error: { code: string; message: string; details: unknown } | null;
  meta: Record<string, unknown>;
};

const DEFAULT_API_BASE = "http://127.0.0.1:4000";

export function apiBase(): string {
  return process.env.NEXT_PUBLIC_API_BASE || DEFAULT_API_BASE;
}

export async function fetchEnvelope<T>(path: string): Promise<Envelope<T>> {
  const res = await fetch(`${apiBase()}${path}`, { cache: "no-store" });
  const json = (await res.json()) as Envelope<T>;

  if (!res.ok || !json.ok) {
    return {
      ok: false,
      timestamp: json.timestamp || new Date().toISOString(),
      data: null,
      error: json.error || {
        code: "E_HTTP",
        message: `Request failed with status ${res.status}`,
        details: {}
      },
      meta: json.meta || {}
    };
  }

  return json;
}
