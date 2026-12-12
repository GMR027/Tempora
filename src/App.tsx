import { useQuery } from "@tanstack/react-query";

import { commands } from "./bindings";
import AppShell from "./components/AppShell";
import Onboarding from "./components/Onboarding";
import { bootstrapQueryKey, errorMessage } from "./lib/app";

/**
 * F1 · Calendarios y armazón.
 *
 * Carga el estado inicial desde Rust: si falta el onboarding lo muestra; si no,
 * el armazón con la barra lateral y el lienzo vacío. Los estilos son mínimos a
 * propósito hasta F9.
 */
export default function App() {
  const bootstrap = useQuery({
    queryKey: bootstrapQueryKey,
    queryFn: () => commands.bootstrap(),
  });

  if (bootstrap.isPending) {
    return (
      <main className="flex min-h-screen items-center justify-center bg-neutral-950 text-neutral-400">
        <p role="status">Preparando Tempora…</p>
      </main>
    );
  }

  if (bootstrap.isError) {
    return (
      <main className="flex min-h-screen items-center justify-center bg-neutral-950 px-6 text-neutral-100">
        <div className="max-w-md space-y-4 text-center">
          <h1 className="text-xl font-semibold">No se pudo abrir Tempora</h1>
          <p className="text-sm text-red-400" role="alert">
            {errorMessage(bootstrap.error)}
          </p>
          <button
            className="rounded border border-neutral-600 px-4 py-2 text-sm"
            onClick={() => bootstrap.refetch()}
            type="button"
          >
            Reintentar
          </button>
        </div>
      </main>
    );
  }

  if (bootstrap.data.needsOnboarding) {
    return (
      <Onboarding
        initial={bootstrap.data.settings}
        onDone={() => bootstrap.refetch()}
        onSubmit={(timezone, weekStart) => commands.completeOnboarding(timezone, weekStart)}
      />
    );
  }

  return <AppShell bootstrap={bootstrap.data} />;
}
