import { useQuery, type UseQueryResult } from "@tanstack/react-query";
import { useEffect, useState } from "react";

import { commands, type Bootstrap } from "./bindings";
import AppShell from "./components/AppShell";
import Onboarding from "./components/Onboarding";
import RecoveryPanel from "./components/RecoveryPanel";
import { bootstrapQueryKey, errorMessage } from "./lib/app";
import { I18nProvider, useI18n } from "./lib/i18n";

/**
 * Carga el estado inicial desde Rust y aplica el idioma configurado.
 */
export default function App() {
  const bootstrap = useQuery({
    queryKey: bootstrapQueryKey,
    queryFn: () => commands.bootstrap(),
  });
  const language = bootstrap.data?.settings.language === "en" ? "en" : "es";
  const theme = bootstrap.data?.settings.theme ?? "dark";

  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);

  useEffect(() => {
    const media =
      typeof window.matchMedia === "function"
        ? window.matchMedia("(prefers-color-scheme: light)")
        : null;
    const apply = () => {
      const resolved = theme === "system" ? (media?.matches ? "light" : "dark") : theme;
      document.documentElement.dataset.theme = resolved;
      document.documentElement.style.colorScheme = resolved;
    };
    apply();
    if (theme === "system" && media) {
      media.addEventListener("change", apply);
      return () => media.removeEventListener("change", apply);
    }
  }, [theme]);

  return (
    <I18nProvider language={language}>
      <AppBody bootstrap={bootstrap} />
    </I18nProvider>
  );
}

function AppBody({ bootstrap }: { bootstrap: UseQueryResult<Bootstrap> }) {
  const { t } = useI18n();
  const [recovering, setRecovering] = useState(false);

  if (bootstrap.isPending) {
    return (
      <main className="flex min-h-screen items-center justify-center bg-neutral-950 text-neutral-400">
        <p role="status">{t("Preparando Tempora…")}</p>
      </main>
    );
  }

  if (bootstrap.isError) {
    return (
      <main className="flex min-h-screen items-center justify-center bg-neutral-950 px-6 text-neutral-100">
        <div className="max-w-md space-y-4 text-center">
          <h1 className="text-xl font-semibold">{t("No se pudo abrir Tempora")}</h1>
          <p className="text-sm text-red-400" role="alert">
            {errorMessage(bootstrap.error)}
          </p>
          <div className="flex flex-wrap justify-center gap-2">
            <button
              className="rounded border border-neutral-600 px-4 py-2 text-sm"
              onClick={() => bootstrap.refetch()}
              type="button"
            >
              {t("Reintentar")}
            </button>
            <button
              className="rounded bg-indigo-600 px-4 py-2 text-sm text-white"
              onClick={() => setRecovering((value) => !value)}
              type="button"
            >
              {t("Restaurar copia")}
            </button>
          </div>
          {recovering ? <RecoveryPanel onRestored={() => bootstrap.refetch()} /> : null}
        </div>
      </main>
    );
  }

  if (bootstrap.data.needsOnboarding) {
    return (
      <Onboarding
        initial={bootstrap.data.settings}
        onDone={() => bootstrap.refetch()}
        onSubmit={async (timezone, weekStart, language) => {
          const state = await commands.completeOnboarding(timezone, weekStart);
          await commands.updateSettings(
            timezone,
            weekStart,
            state.settings.timeFormat,
            state.settings.theme,
            language,
            state.settings.defaultCalendarId,
            state.settings.runInBackground,
          );
          return state;
        }}
      />
    );
  }

  return <AppShell bootstrap={bootstrap.data} />;
}
