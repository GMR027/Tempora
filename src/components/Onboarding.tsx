import { useState } from "react";

import type { Settings } from "../bindings";
import { errorMessage, WEEK_START_OPTIONS } from "../lib/app";

type Props = {
  initial: Settings;
  onSubmit: (timezone: string, weekStart: number) => Promise<unknown>;
  onDone: () => void;
};

function systemTimezone(fallback: string): string {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone || fallback;
  } catch {
    return fallback;
  }
}

export default function Onboarding({ initial, onSubmit, onDone }: Props) {
  const [timezone, setTimezone] = useState(() =>
    initial.timezone === "UTC" ? systemTimezone(initial.timezone) : initial.timezone,
  );
  const [weekStart, setWeekStart] = useState(initial.weekStart);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function handleSubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError(null);
    setBusy(true);
    try {
      await onSubmit(timezone, weekStart);
      onDone();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className="flex min-h-screen items-center justify-center bg-neutral-950 px-6 py-12 text-neutral-100">
      <form
        className="w-full max-w-md space-y-6 rounded-lg border border-neutral-700 bg-neutral-900 p-6"
        onSubmit={handleSubmit}
      >
        <header>
          <p className="text-xs tracking-widest text-neutral-400 uppercase">Tempora</p>
          <h1 className="mt-1 text-2xl font-semibold">Configura Tempora</h1>
          <p className="mt-2 text-sm text-neutral-300">
            Todo se guarda en este dispositivo. No hay cuentas ni nube.
          </p>
        </header>

        <label className="block text-sm">
          <span className="mb-1 block text-neutral-300">Zona horaria</span>
          <input
            aria-label="Zona horaria"
            className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2 text-neutral-100"
            name="timezone"
            onChange={(event) => setTimezone(event.target.value)}
            required
            value={timezone}
          />
          <span className="mt-1 block text-xs text-neutral-500">
            Ejemplo: America/Mexico_City, Europe/Madrid.
          </span>
        </label>

        <label className="block text-sm">
          <span className="mb-1 block text-neutral-300">Primer día de la semana</span>
          <select
            aria-label="Primer día de la semana"
            className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2 text-neutral-100"
            name="weekStart"
            onChange={(event) => setWeekStart(Number(event.target.value))}
            value={weekStart}
          >
            {WEEK_START_OPTIONS.map((option) => (
              <option key={option.value} value={option.value}>
                {option.label}
              </option>
            ))}
          </select>
        </label>

        {error ? (
          <p className="text-sm text-red-400" role="alert">
            {error}
          </p>
        ) : null}

        <button
          className="w-full rounded bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-60"
          disabled={busy}
          type="submit"
        >
          {busy ? "Guardando…" : "Empezar"}
        </button>
      </form>
    </main>
  );
}
