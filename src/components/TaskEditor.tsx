import { useState } from "react";

import type {
  Calendar,
  Task_Serialize as Task,
  TaskInput_Deserialize as TaskInput,
} from "../bindings";
import { errorMessage } from "../lib/app";
import { useI18n } from "../lib/i18n";

type Props = {
  mode: "create" | "edit";
  task?: Task;
  calendars: Calendar[];
  defaultCalendarId: string;
  onClose: () => void;
  onSave: (input: TaskInput) => Promise<unknown>;
  onDelete?: () => Promise<unknown>;
};

const PRIORITY_OPTIONS = [
  { value: 0, label: "Sin prioridad" },
  { value: 1, label: "Baja" },
  { value: 2, label: "Media" },
  { value: 3, label: "Alta" },
] as const;

const TASK_STATUS_OPTIONS = [
  { value: "pending", label: "Pendiente" },
  { value: "completed", label: "Completada" },
  { value: "cancelled", label: "Cancelada" },
] as const;

export default function TaskEditor({
  mode,
  task,
  calendars,
  defaultCalendarId,
  onClose,
  onSave,
  onDelete,
}: Props) {
  const { t } = useI18n();
  const [title, setTitle] = useState(task?.title ?? "");
  const [description, setDescription] = useState(task?.description ?? "");
  const [calendarId, setCalendarId] = useState(task?.calendarId ?? defaultCalendarId);
  const [dueLocal, setDueLocal] = useState(task?.dueLocal ?? "");
  const [priority, setPriority] = useState(task?.priority ?? 0);
  const [status, setStatus] = useState(task?.status ?? "pending");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);

  async function handleSubmit(formEvent: React.FormEvent<HTMLFormElement>) {
    formEvent.preventDefault();
    setError(null);
    setBusy(true);
    try {
      await onSave({
        calendarId,
        title,
        description,
        status,
        priority,
        dueLocal: dueLocal || null,
      });
      setBusy(false);
      onClose();
    } catch (cause) {
      setError(errorMessage(cause));
      setBusy(false);
    }
  }

  async function handleDelete() {
    if (!onDelete) {
      return;
    }
    setError(null);
    setBusy(true);
    try {
      await onDelete();
      setBusy(false);
      onClose();
    } catch (cause) {
      setError(errorMessage(cause));
      setBusy(false);
    }
  }

  return (
    <div
      aria-label={mode === "create" ? t("Nueva tarea") : t("Editar tarea")}
      aria-modal="true"
      className="fixed inset-0 z-50 flex items-start justify-center overflow-y-auto bg-black/60 p-3 md:p-6"
      role="dialog"
    >
      <form
        className="w-full max-w-xl space-y-4 rounded-lg border border-neutral-700 bg-neutral-900 p-4 text-neutral-100 md:p-6"
        onKeyDown={(event) => {
          if (event.key === "Escape" && !busy) {
            event.preventDefault();
            onClose();
          }
        }}
        onSubmit={handleSubmit}
      >
        <header className="flex items-start justify-between gap-4">
          <h2 className="text-lg font-semibold">
            {mode === "create" ? t("Nueva tarea") : t("Editar tarea")}
          </h2>
          <button
            aria-label={t("Cerrar")}
            className="rounded border border-neutral-600 px-2 py-1 text-xs"
            onClick={onClose}
            type="button"
          >
            {t("Cerrar")}
          </button>
        </header>

        <div className="grid gap-4 sm:grid-cols-2">
          <label className="block text-sm sm:col-span-2">
            <span className="mb-1 block text-neutral-300">{t("Título")}</span>
            <input
              aria-label={t("Título")}
              autoFocus
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              maxLength={200}
              onChange={(event) => setTitle(event.target.value)}
              required
              value={title}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block text-neutral-300">{t("Calendario")}</span>
            <select
              aria-label={t("Calendario")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              onChange={(event) => setCalendarId(event.target.value)}
              value={calendarId}
            >
              {calendars.map((calendar) => (
                <option key={calendar.id} value={calendar.id}>
                  {calendar.name}
                </option>
              ))}
            </select>
          </label>

          <label className="block text-sm">
            <span className="mb-1 block text-neutral-300">{t("Vencimiento")}</span>
            <input
              aria-label={t("Vencimiento")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              onChange={(event) => setDueLocal(event.target.value)}
              type="date"
              value={dueLocal}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block text-neutral-300">{t("Prioridad")}</span>
            <select
              aria-label={t("Prioridad")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              onChange={(event) => setPriority(Number(event.target.value))}
              value={priority}
            >
              {PRIORITY_OPTIONS.map((option) => (
                <option key={option.value} value={option.value}>
                  {t(option.label)}
                </option>
              ))}
            </select>
          </label>

          <label className="block text-sm">
            <span className="mb-1 block text-neutral-300">{t("Estado")}</span>
            <select
              aria-label={t("Estado")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              onChange={(event) => setStatus(event.target.value)}
              value={status}
            >
              {TASK_STATUS_OPTIONS.map((option) => (
                <option key={option.value} value={option.value}>
                  {t(option.label)}
                </option>
              ))}
            </select>
          </label>

          <label className="block text-sm sm:col-span-2">
            <span className="mb-1 block text-neutral-300">{t("Descripción")}</span>
            <textarea
              aria-label={t("Descripción")}
              className="min-h-20 w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              maxLength={4000}
              onChange={(event) => setDescription(event.target.value)}
              value={description}
            />
          </label>
        </div>

        {error ? (
          <p className="text-sm text-red-400" role="alert">
            {error}
          </p>
        ) : null}

        <footer className="flex flex-wrap items-center gap-2">
          <button
            className="rounded bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-60"
            disabled={busy}
            type="submit"
          >
            {busy ? t("Guardando…") : t("Guardar tarea")}
          </button>
          <button
            className="rounded border border-neutral-600 px-3 py-2 text-sm"
            onClick={onClose}
            type="button"
          >
            {t("Cancelar")}
          </button>

          {onDelete ? (
            confirmDelete ? (
              <span className="ml-auto flex items-center gap-2 text-xs">
                {t("¿Eliminar la tarea?")}
                <button
                  className="rounded bg-red-700 px-3 py-1.5 text-white"
                  disabled={busy}
                  onClick={handleDelete}
                  type="button"
                >
                  {t("Sí")}
                </button>
                <button
                  className="rounded border border-neutral-600 px-3 py-1.5"
                  onClick={() => setConfirmDelete(false)}
                  type="button"
                >
                  {t("No")}
                </button>
              </span>
            ) : (
              <button
                className="ml-auto rounded border border-red-800 px-3 py-2 text-sm text-red-400"
                onClick={() => setConfirmDelete(true)}
                type="button"
              >
                {t("Eliminar")}
              </button>
            )
          ) : null}
        </footer>
      </form>
    </div>
  );
}
