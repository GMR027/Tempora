import { useEffect, useState } from "react";

import { commands, type AppInfo } from "./bindings";
import CalendarSpike from "./spikes/CalendarSpike";

/**
 * Pantalla de F0: comprueba que el frontend habla con el núcleo Rust y que la
 * base de datos se creó. Los estilos son mínimos a propósito; el diseño
 * visual se define en F9 con Google Stitch.
 */
export default function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [showCalendarSpike, setShowCalendarSpike] = useState(false);

  useEffect(() => {
    commands
      .appInfo()
      .then(setInfo)
      .catch((cause: unknown) => setError(String(cause)));
  }, []);

  if (showCalendarSpike) {
    return <CalendarSpike onClose={() => setShowCalendarSpike(false)} />;
  }

  return (
    <main className="min-h-screen bg-neutral-950 text-neutral-100">
      <div className="mx-auto flex min-h-screen max-w-2xl flex-col justify-center gap-6 px-6 py-12">
        <header>
          <p className="text-sm tracking-widest text-neutral-400 uppercase">F0 · Fundaciones</p>
          <h1 className="mt-1 text-4xl font-semibold">Tempora</h1>
          <p className="mt-2 text-neutral-300">Calendario local-first para Linux y Android.</p>
        </header>

        <section className="rounded-lg border border-neutral-700 bg-neutral-900 p-5">
          <h2 className="text-lg font-medium">Núcleo Rust</h2>

          {error ? (
            <p className="mt-3 text-red-400" role="alert">
              {error}
            </p>
          ) : info ? (
            <dl className="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
              <dt className="text-neutral-400">Versión</dt>
              <dd>{info.version}</dd>
              <dt className="text-neutral-400">Base de datos</dt>
              <dd>{info.dbReady ? `Lista (esquema ${info.schemaVersion})` : "No disponible"}</dd>
            </dl>
          ) : (
            <p className="mt-3 text-neutral-400">Consultando el núcleo…</p>
          )}
        </section>

        <div className="flex items-center justify-between gap-4">
          <p className="text-xs text-neutral-500">
            La interfaz de esta fase es una prueba de integración, no el diseño final.
          </p>
          <button
            className="rounded border border-neutral-600 px-3 py-1 text-xs text-neutral-300"
            onClick={() => setShowCalendarSpike(true)}
            type="button"
          >
            Spike de calendario
          </button>
        </div>
      </div>
    </main>
  );
}
