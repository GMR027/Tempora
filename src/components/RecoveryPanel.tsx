import { useMutation, useQuery } from "@tanstack/react-query";
import { useState } from "react";

import { commands } from "../bindings";
import { errorMessage } from "../lib/app";
import { useI18n } from "../lib/i18n";

type Props = {
  onRestored: () => void;
};

export default function RecoveryPanel({ onRestored }: Props) {
  const { t } = useI18n();
  const [confirming, setConfirming] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const backups = useQuery({
    queryKey: ["backups-recovery"],
    queryFn: () => commands.listBackups(),
  });
  const restore = useMutation({
    mutationFn: (name: string) => commands.restoreBackup(name),
    onSuccess: () => onRestored(),
    onError: (cause) => setError(errorMessage(cause)),
  });

  return (
    <section
      aria-label={t("Restaurar copia")}
      className="mt-2 w-full space-y-2 rounded border border-neutral-700 bg-neutral-900 p-4 text-left"
    >
      <h2 className="text-sm font-semibold">{t("Restaurar copia")}</h2>
      {backups.isError ? (
        <p className="text-xs text-red-400" role="alert">
          {t("No se pudieron cargar las copias.")} {errorMessage(backups.error)}
        </p>
      ) : null}
      {backups.data && backups.data.length === 0 ? (
        <p className="text-xs text-neutral-400">{t("No hay copias disponibles.")}</p>
      ) : null}
      <ul className="space-y-1 text-xs">
        {(backups.data ?? []).map((backup) => (
          <li
            className="flex flex-wrap items-center justify-between gap-2 rounded bg-neutral-950 px-2 py-1"
            key={backup.name}
          >
            <span>{backup.createdAt.replace("T", " ").slice(0, 19)}</span>
            {confirming === backup.name ? (
              <span className="flex items-center gap-2">
                {t("¿Restaurar esta copia? Se reemplazarán los datos actuales.")}
                <button
                  className="rounded bg-red-700 px-2 py-0.5 text-white"
                  disabled={restore.isPending}
                  onClick={() => restore.mutate(backup.name)}
                  type="button"
                >
                  {t("Sí")}
                </button>
                <button
                  className="rounded border border-neutral-600 px-2 py-0.5"
                  onClick={() => setConfirming(null)}
                  type="button"
                >
                  {t("No")}
                </button>
              </span>
            ) : (
              <button
                className="text-indigo-300 underline"
                onClick={() => setConfirming(backup.name)}
                type="button"
              >
                {t("Restaurar")}
              </button>
            )}
          </li>
        ))}
      </ul>
      {error ? (
        <p className="text-xs text-red-400" role="alert">
          {error}
        </p>
      ) : null}
    </section>
  );
}
