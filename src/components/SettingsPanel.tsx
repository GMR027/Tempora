import { open, save } from "@tauri-apps/plugin-dialog";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useRef, useState } from "react";

import {
  commands,
  type BackupInfo,
  type Bootstrap,
  type ImportReport,
  type Settings_Serialize as Settings,
} from "../bindings";
import { bootstrapQueryKey, errorMessage, WEEK_START_OPTIONS } from "../lib/app";
import { useI18n } from "../lib/i18n";

type Props = {
  bootstrap: Bootstrap;
  onClose: () => void;
};

const LANGUAGES = [
  { value: "es", label: "Español" },
  { value: "en", label: "English" },
] as const;

const THEMES = [
  { value: "dark", label: "Oscuro" },
  { value: "light", label: "Claro" },
  { value: "system", label: "Sistema" },
] as const;

const TIME_FORMATS = [
  { value: "24h", label: "24 h" },
  { value: "12h", label: "12 h" },
] as const;

function formatSize(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export default function SettingsPanel({ bootstrap, onClose }: Props) {
  const { t } = useI18n();
  const queryClient = useQueryClient();
  const [timezone, setTimezone] = useState(bootstrap.settings.timezone);
  const [weekStart, setWeekStart] = useState(bootstrap.settings.weekStart);
  const [timeFormat, setTimeFormat] = useState(bootstrap.settings.timeFormat);
  const [theme, setTheme] = useState(bootstrap.settings.theme);
  const [language, setLanguage] = useState(bootstrap.settings.language);
  const [defaultCalendarId, setDefaultCalendarId] = useState(
    bootstrap.settings.defaultCalendarId ?? bootstrap.calendars[0]?.id ?? "",
  );
  const [runInBackground, setRunInBackground] = useState(bootstrap.settings.runInBackground);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [restoring, setRestoring] = useState<string | null>(null);
  const [icsCalendarId, setIcsCalendarId] = useState(defaultCalendarId);
  const [report, setReport] = useState<ImportReport | null>(null);
  const [exportedIcs, setExportedIcs] = useState<string | null>(null);
  const icsFileRef = useRef<HTMLInputElement | null>(null);
  const isAndroid = /Android/i.test(navigator.userAgent);

  const backupsQuery = useQuery({
    queryKey: ["backups"],
    queryFn: () => commands.listBackups(),
  });
  const autostartSupportedQuery = useQuery({
    queryKey: ["autostart-supported"],
    queryFn: () => commands.autostartSupported(),
  });
  const autostartQuery = useQuery({
    queryKey: ["autostart"],
    queryFn: () => commands.autostartEnabled(),
    enabled: autostartSupportedQuery.data === true,
  });
  const autostart = useMutation({
    mutationFn: (enabled: boolean) => commands.setAutostart(enabled),
    onSuccess: async () => {
      setError(null);
      await autostartQuery.refetch();
    },
    onError: (cause) => setError(errorMessage(cause)),
  });

  const updateSettings = useMutation({
    mutationFn: (settings: Settings) =>
      commands.updateSettings(
        settings.timezone,
        settings.weekStart,
        settings.timeFormat,
        settings.theme,
        settings.language,
        settings.defaultCalendarId ?? null,
        settings.runInBackground,
      ),
    onSuccess: async () => {
      setError(null);
      setMessage(t("Los ajustes se guardaron."));
      await queryClient.invalidateQueries({ queryKey: bootstrapQueryKey });
    },
    onError: (cause) => setError(errorMessage(cause)),
  });

  const createBackup = useMutation({
    mutationFn: () => commands.createBackup(),
    onSuccess: async () => {
      setError(null);
      setMessage(null);
      await backupsQuery.refetch();
    },
    onError: (cause) => setError(errorMessage(cause)),
  });

  const restoreBackup = useMutation({
    mutationFn: (name: string) => commands.restoreBackup(name),
    onSuccess: async () => {
      setRestoring(null);
      setError(null);
      setMessage(t("Se restauró la copia de seguridad."));
      await queryClient.invalidateQueries({
        predicate: (query) => query.queryKey[0] !== "backups",
      });
      await backupsQuery.refetch();
    },
    onError: (cause) => {
      setRestoring(null);
      setError(errorMessage(cause));
    },
  });

  const importIcsContent = useMutation({
    mutationFn: async (file: File) =>
      commands.importIcsContent(await file.text(), icsCalendarId, bootstrap.settings.timezone),
    onSuccess: async (result) => {
      setReport(result);
      setError(null);
      await queryClient.invalidateQueries({
        predicate: (query) => query.queryKey[0] !== "backups",
      });
    },
    onError: (cause) => setError(errorMessage(cause)),
  });

  const importIcsFile = useMutation({
    mutationFn: async () => {
      const path = await open({
        multiple: false,
        filters: [{ name: "iCalendar", extensions: ["ics"] }],
      });
      if (!path) {
        return null;
      }
      return commands.importIcsFile(String(path), icsCalendarId, bootstrap.settings.timezone);
    },
    onSuccess: async (result) => {
      if (!result) {
        return;
      }
      setReport(result);
      setError(null);
      await queryClient.invalidateQueries({
        predicate: (query) => query.queryKey[0] !== "backups",
      });
    },
    onError: (cause) => setError(errorMessage(cause)),
  });

  const exportIcs = useMutation({
    mutationFn: async (): Promise<
      { mode: "saved" | "shared" | "copied" | "manual"; content: string } | false
    > => {
      const calendar = bootstrap.calendars.find((item) => item.id === icsCalendarId);
      const content = await commands.exportIcsContent(icsCalendarId, bootstrap.settings.timezone);
      if (isAndroid) {
        const file = new File([content], `tempora-${calendar?.name ?? "calendario"}.ics`, {
          type: "text/calendar",
        });
        const shareNavigator = navigator as Navigator & {
          canShare?: (data?: ShareData) => boolean;
          share?: (data?: ShareData) => Promise<void>;
        };
        if (shareNavigator.canShare?.({ files: [file] }) && shareNavigator.share) {
          await shareNavigator.share({ files: [file], title: "Tempora" });
          return { mode: "shared", content };
        }
        if (navigator.clipboard?.writeText) {
          try {
            await navigator.clipboard.writeText(content);
            return { mode: "copied", content };
          } catch {
            return { mode: "manual", content };
          }
        }
        return { mode: "manual", content };
      }
      const path = await save({
        defaultPath: `tempora-${calendar?.name ?? "calendario"}.ics`,
        filters: [{ name: "iCalendar", extensions: ["ics"] }],
      });
      if (!path) {
        return false;
      }
      await commands.exportIcsFile(path, icsCalendarId, bootstrap.settings.timezone);
      return { mode: "saved", content };
    },
    onSuccess: (result) => {
      if (!result) {
        return;
      }
      setError(null);
      setExportedIcs(result.mode === "saved" ? null : result.content);
      if (result.mode === "saved") {
        setMessage(t("Exportación completada"));
      } else if (result.mode === "shared") {
        setMessage(t("ICS compartido."));
      } else if (result.mode === "copied") {
        setMessage(t("ICS copiado al portapapeles."));
      } else {
        setMessage(t("Copia el texto ICS manualmente."));
      }
    },
    onError: (cause) => setError(errorMessage(cause)),
  });

  function handleSubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    updateSettings.mutate({
      timezone,
      weekStart,
      timeFormat,
      theme,
      language,
      defaultCalendarId: defaultCalendarId || null,
      runInBackground,
    });
  }

  return (
    <div
      aria-label={t("Ajustes")}
      aria-modal="true"
      className="fixed inset-0 z-50 flex items-start justify-center overflow-y-auto bg-black/60 p-3 md:p-6"
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          onClose();
        }
      }}
      role="dialog"
    >
      <div className="w-full max-w-3xl space-y-6 rounded-lg border border-neutral-700 bg-neutral-900 p-4 text-neutral-100 md:p-6">
        <header className="flex items-start justify-between gap-4">
          <h2 className="text-lg font-semibold">{t("Ajustes")}</h2>
          <button
            aria-label={t("Cerrar")}
            className="rounded border border-neutral-600 px-2 py-1 text-xs"
            onClick={onClose}
            type="button"
          >
            {t("Cerrar")}
          </button>
        </header>

        <form className="grid gap-4 sm:grid-cols-2" onSubmit={handleSubmit}>
          <label className="block text-sm">
            <span className="mb-1 block text-neutral-300">{t("Zona horaria")}</span>
            <input
              aria-label={t("Zona horaria")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              onChange={(event) => setTimezone(event.target.value)}
              required
              value={timezone}
            />
          </label>
          <label className="block text-sm">
            <span className="mb-1 block text-neutral-300">{t("Primer día de la semana")}</span>
            <select
              aria-label={t("Primer día de la semana")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              onChange={(event) => setWeekStart(Number(event.target.value))}
              value={weekStart}
            >
              {WEEK_START_OPTIONS.map((option) => (
                <option key={option.value} value={option.value}>
                  {t(option.label)}
                </option>
              ))}
            </select>
          </label>
          <label className="block text-sm">
            <span className="mb-1 block text-neutral-300">{t("Formato de hora")}</span>
            <select
              aria-label={t("Formato de hora")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              onChange={(event) => setTimeFormat(event.target.value)}
              value={timeFormat}
            >
              {TIME_FORMATS.map((option) => (
                <option key={option.value} value={option.value}>
                  {option.label}
                </option>
              ))}
            </select>
          </label>
          <label className="block text-sm">
            <span className="mb-1 block text-neutral-300">{t("Tema")}</span>
            <select
              aria-label={t("Tema")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              onChange={(event) => setTheme(event.target.value)}
              value={theme}
            >
              {THEMES.map((option) => (
                <option key={option.value} value={option.value}>
                  {t(option.label)}
                </option>
              ))}
            </select>
          </label>
          <label className="block text-sm">
            <span className="mb-1 block text-neutral-300">{t("Idioma")}</span>
            <select
              aria-label={t("Idioma")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              onChange={(event) => setLanguage(event.target.value)}
              value={language}
            >
              {LANGUAGES.map((option) => (
                <option key={option.value} value={option.value}>
                  {option.label}
                </option>
              ))}
            </select>
          </label>
          <label className="block text-sm">
            <span className="mb-1 block text-neutral-300">{t("Calendario predeterminado")}</span>
            <select
              aria-label={t("Calendario predeterminado")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              onChange={(event) => setDefaultCalendarId(event.target.value)}
              value={defaultCalendarId}
            >
              {bootstrap.calendars.map((calendar) => (
                <option key={calendar.id} value={calendar.id}>
                  {calendar.name}
                </option>
              ))}
            </select>
          </label>
          <label className="flex items-center gap-2 text-sm sm:col-span-2">
            <input
              checked={runInBackground}
              onChange={(event) => setRunInBackground(event.target.checked)}
              type="checkbox"
            />
            {t("Cerrar la ventana y seguir en segundo plano")}
          </label>
          {autostartSupportedQuery.data ? (
            <label className="flex items-center gap-2 text-sm sm:col-span-2">
              <input
                checked={autostartQuery.data ?? false}
                disabled={autostart.isPending || autostartQuery.isPending}
                onChange={(event) => autostart.mutate(event.target.checked)}
                type="checkbox"
              />
              {t("Iniciar Tempora con el sistema")}
            </label>
          ) : null}
          <div className="flex items-end gap-2 sm:col-span-2">
            <button
              className="rounded bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-60"
              disabled={updateSettings.isPending}
              type="submit"
            >
              {updateSettings.isPending ? t("Guardando…") : t("Guardar ajustes")}
            </button>
            <button
              className="rounded border border-neutral-600 px-3 py-2 text-sm"
              onClick={onClose}
              type="button"
            >
              {t("Cancelar")}
            </button>
          </div>
        </form>

        <section
          aria-label={t("Copias de seguridad")}
          className="space-y-2 border-t border-neutral-800 pt-4"
        >
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-semibold">{t("Copias de seguridad")}</h3>
            <button
              className="rounded border border-neutral-600 px-3 py-1.5 text-xs"
              disabled={createBackup.isPending}
              onClick={() => createBackup.mutate()}
              type="button"
            >
              {createBackup.isPending ? t("Guardando…") : t("Crear copia")}
            </button>
          </div>
          {backupsQuery.isError ? (
            <p className="text-xs text-red-400" role="alert">
              {t("No se pudieron cargar las copias.")} {errorMessage(backupsQuery.error)}
            </p>
          ) : null}
          {backupsQuery.data && backupsQuery.data.length === 0 ? (
            <p className="text-xs text-neutral-500">{t("No hay copias todavía.")}</p>
          ) : null}
          <ul className="space-y-1 text-xs">
            {(backupsQuery.data ?? []).map((backup: BackupInfo) => (
              <li
                className="flex items-center justify-between gap-2 rounded bg-neutral-950 px-2 py-1"
                key={backup.name}
              >
                <span>
                  {backup.createdAt.replace("T", " ").slice(0, 19)} · {formatSize(backup.sizeBytes)}
                </span>
                {restoring === backup.name ? (
                  <span className="flex items-center gap-2">
                    {t("¿Restaurar esta copia? Se reemplazarán los datos actuales.")}
                    <button
                      className="rounded bg-red-700 px-2 py-0.5 text-white"
                      disabled={restoreBackup.isPending}
                      onClick={() => restoreBackup.mutate(backup.name)}
                      type="button"
                    >
                      {t("Sí")}
                    </button>
                    <button
                      className="rounded border border-neutral-600 px-2 py-0.5"
                      onClick={() => setRestoring(null)}
                      type="button"
                    >
                      {t("No")}
                    </button>
                  </span>
                ) : (
                  <button
                    className="text-indigo-300 underline"
                    onClick={() => setRestoring(backup.name)}
                    type="button"
                  >
                    {t("Restaurar")}
                  </button>
                )}
              </li>
            ))}
          </ul>
        </section>

        <section
          aria-label={t("Importar y exportar")}
          className="space-y-2 border-t border-neutral-800 pt-4"
        >
          <h3 className="text-sm font-semibold">{t("Importar y exportar")}</h3>
          <p className="text-xs text-neutral-400">
            {t("El archivo se importará en el calendario seleccionado.")}
          </p>
          <div className="flex flex-wrap items-end gap-2">
            <label className="block text-xs">
              <span className="mb-1 block text-neutral-400">{t("Calendario")}</span>
              <select
                aria-label={t("Calendario")}
                className="rounded border border-neutral-600 bg-neutral-950 px-2 py-1"
                onChange={(event) => setIcsCalendarId(event.target.value)}
                value={icsCalendarId}
              >
                {bootstrap.calendars.map((calendar) => (
                  <option key={calendar.id} value={calendar.id}>
                    {calendar.name}
                  </option>
                ))}
              </select>
            </label>
            <button
              className="rounded border border-neutral-600 px-3 py-1.5 text-xs"
              disabled={importIcsContent.isPending || importIcsFile.isPending}
              onClick={() => {
                if (isAndroid) {
                  icsFileRef.current?.click();
                } else {
                  importIcsFile.mutate();
                }
              }}
              type="button"
            >
              {t("Importar ICS")}
            </button>
            <input
              accept=".ics,text/calendar"
              aria-label={t("Archivo ICS")}
              className="hidden"
              onChange={(event) => {
                const file = event.target.files?.[0];
                event.target.value = "";
                if (file) {
                  importIcsContent.mutate(file);
                }
              }}
              ref={icsFileRef}
              type="file"
            />
            <button
              className="rounded border border-neutral-600 px-3 py-1.5 text-xs"
              disabled={exportIcs.isPending}
              onClick={() => exportIcs.mutate()}
              type="button"
            >
              {t("Exportar ICS")}
            </button>
          </div>
          {report ? (
            <div className="rounded border border-neutral-700 bg-neutral-950 p-2 text-xs">
              <p className="font-medium">{t("Importación completada")}</p>
              <p>
                {report.eventsCreated} {t("eventos nuevos")} · {report.eventsUpdated}{" "}
                {t("eventos actualizados")} · {report.tasksCreated} {t("tareas nuevas")} ·{" "}
                {report.tasksUpdated} {t("tareas actualizadas")} · {report.skipped} {t("omitidos")}
              </p>
              {report.errors.length > 0 ? (
                <ul className="mt-1 list-inside list-disc text-amber-300">
                  {report.errors.map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ul>
              ) : null}
            </div>
          ) : null}
          {exportedIcs ? (
            <div className="space-y-1">
              <textarea
                aria-label={t("Contenido ICS")}
                className="h-32 w-full rounded border border-neutral-600 bg-neutral-950 p-2 font-mono text-[10px]"
                readOnly
                value={exportedIcs}
              />
              <button
                className="rounded border border-neutral-600 px-2 py-1 text-xs"
                onClick={async () => {
                  try {
                    await navigator.clipboard.writeText(exportedIcs);
                    setMessage(t("ICS copiado al portapapeles."));
                  } catch {
                    setError(t("No se pudo copiar el ICS."));
                  }
                }}
                type="button"
              >
                {t("Copiar ICS")}
              </button>
            </div>
          ) : null}
        </section>

        {error ? (
          <p className="text-sm text-red-400" role="alert">
            {error}
          </p>
        ) : null}
        {message ? (
          <p className="text-sm text-emerald-400" role="status">
            {message}
          </p>
        ) : null}
      </div>
    </div>
  );
}
