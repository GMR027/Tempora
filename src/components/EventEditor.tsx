import { useState } from "react";

import type {
  Calendar,
  Event_Serialize as Event,
  EventInput_Deserialize as EventInput,
} from "../bindings";
import { errorMessage } from "../lib/app";
import { useI18n } from "../lib/i18n";
import { addDays, formatDate } from "../lib/dates";

type Props = {
  mode: "create" | "edit";
  event?: Event;
  defaultStart: string;
  defaultEnd: string;
  defaultAllDay: boolean;
  calendars: Calendar[];
  defaultCalendarId?: string;
  defaultTimezone: string;
  reminders?: number[];
  onClose: () => void;
  onSave: (input: EventInput, scope: "this" | "all", reminders: number[]) => Promise<unknown>;
  onDelete?: (scope: "this" | "all") => Promise<unknown>;
};

const STATUS_OPTIONS = [
  { value: "confirmed", label: "Confirmado" },
  { value: "tentative", label: "Tentativo" },
  { value: "cancelled", label: "Cancelado" },
] as const;

const REMINDER_OPTIONS = [
  { value: 0, label: "Al empezar" },
  { value: 5, label: "5 minutos antes" },
  { value: 10, label: "10 minutos antes" },
  { value: 15, label: "15 minutos antes" },
  { value: 30, label: "30 minutos antes" },
  { value: 60, label: "1 hora antes" },
  { value: 1440, label: "1 día antes" },
  { value: 10080, label: "1 semana antes" },
] as const;

const RECURRENCE_OPTIONS = [
  { value: "", label: "No se repite" },
  { value: "DAILY", label: "Diario" },
  { value: "WEEKLY", label: "Semanal" },
  { value: "MONTHLY", label: "Mensual" },
  { value: "YEARLY", label: "Anual" },
] as const;

function presetFromRrule(rrule: string | null | undefined): string {
  if (!rrule) {
    return "";
  }
  const match = /FREQ=(DAILY|WEEKLY|MONTHLY|YEARLY)/.exec(rrule.toUpperCase());
  return match ? match[1] : "__custom";
}

function rruleForPreset(preset: string, original: string | null | undefined): string | null {
  if (!preset) {
    return null;
  }
  if (preset === "__custom") {
    return original ?? null;
  }
  if (original && presetFromRrule(original) === preset) {
    return original;
  }
  return `FREQ=${preset}`;
}

export default function EventEditor({
  mode,
  event,
  defaultStart,
  defaultEnd,
  defaultAllDay,
  calendars,
  defaultCalendarId,
  defaultTimezone,
  reminders = [],
  onClose,
  onSave,
  onDelete,
}: Props) {
  const { t } = useI18n();
  const firstCalendar =
    calendars.find((calendar) => calendar.visible)?.id ?? calendars[0]?.id ?? "";
  const [calendarId, setCalendarId] = useState(
    event?.calendarId ?? defaultCalendarId ?? firstCalendar,
  );
  const [title, setTitle] = useState(event?.title ?? "");
  const [description, setDescription] = useState(event?.description ?? "");
  const [location, setLocation] = useState(event?.location ?? "");
  const [url, setUrl] = useState(event?.url ?? "");
  const [allDay, setAllDay] = useState(event?.allDay ?? defaultAllDay);
  const [start, setStart] = useState(() => {
    if (event) {
      return event.allDay ? event.startLocal.slice(0, 10) : event.startLocal.slice(0, 16);
    }
    return defaultStart;
  });
  const [end, setEnd] = useState(() => {
    if (event) {
      return event.allDay ? event.endLocal.slice(0, 10) : event.endLocal.slice(0, 16);
    }
    return defaultEnd;
  });
  const [timezone, setTimezone] = useState(event?.timezone ?? defaultTimezone);
  const [status, setStatus] = useState(event?.status ?? "confirmed");
  const [recurrence, setRecurrence] = useState(() => presetFromRrule(event?.rrule));
  const [scope, setScope] = useState<"this" | "all">(
    event?.recurring && event.occurrenceId && mode === "edit" ? "this" : "all",
  );
  const remindersLocked = mode === "edit" && Boolean(event?.recurring) && scope === "this";
  const [selectedReminders, setSelectedReminders] = useState<number[]>(reminders);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);

  function applyScope(next: "this" | "all") {
    setScope(next);
    if (!event?.recurring || mode !== "edit") {
      return;
    }

    if (next === "all") {
      setCalendarId(event.seriesCalendarId);
      setTimezone(event.seriesTimezone);
      setAllDay(event.seriesAllDay);
      setTitle(event.seriesTitle);
      setDescription(event.seriesDescription);
      setLocation(event.seriesLocation);
      setUrl(event.seriesUrl);
      setStatus(event.seriesStatus);
      setStart(
        event.seriesAllDay
          ? event.seriesStartLocal.slice(0, 10)
          : event.seriesStartLocal.slice(0, 16),
      );
      setEnd(
        event.seriesAllDay ? event.seriesEndLocal.slice(0, 10) : event.seriesEndLocal.slice(0, 16),
      );
    } else {
      setCalendarId(event.calendarId);
      setTimezone(event.timezone);
      setAllDay(event.allDay);
      setTitle(event.title);
      setDescription(event.description);
      setLocation(event.location);
      setUrl(event.url);
      setStatus(event.status);
      setStart(event.allDay ? event.startLocal.slice(0, 10) : event.startLocal.slice(0, 16));
      setEnd(event.allDay ? event.endLocal.slice(0, 10) : event.endLocal.slice(0, 16));
    }
  }

  function toggleAllDay(checked: boolean) {
    setAllDay(checked);
    if (checked) {
      const date = start.slice(0, 10);
      setStart(date);
      setEnd(formatDate(addDays(new Date(`${date}T00:00:00`), 1)));
    } else {
      const date = start.slice(0, 10);
      setStart(`${date}T09:00`);
      setEnd(`${date}T10:00`);
    }
  }

  async function handleSubmit(formEvent: React.FormEvent<HTMLFormElement>) {
    formEvent.preventDefault();
    setError(null);
    setBusy(true);
    try {
      await onSave(
        {
          calendarId,
          title,
          description,
          location,
          url,
          start,
          end,
          allDay,
          timezone,
          status,
          rrule: rruleForPreset(recurrence, event?.rrule),
        },
        scope,
        selectedReminders,
      );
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
      await onDelete(scope);
      setBusy(false);
      onClose();
    } catch (cause) {
      setError(errorMessage(cause));
      setBusy(false);
    }
  }

  return (
    <div
      aria-label={mode === "create" ? t("Nuevo evento") : t("Editar evento")}
      aria-modal="true"
      className="fixed inset-0 z-50 flex items-start justify-center overflow-y-auto bg-black/60 p-3 md:p-6"
      role="dialog"
    >
      <form
        className="w-full max-w-2xl space-y-4 rounded-lg border border-neutral-700 bg-neutral-900 p-4 text-neutral-100 md:p-6"
        onKeyDown={(event_) => {
          if (event_.key === "Escape" && !busy) {
            event_.preventDefault();
            onClose();
          }
        }}
        onSubmit={handleSubmit}
      >
        <header className="flex items-start justify-between gap-4">
          <h2 className="text-lg font-semibold">
            {mode === "create" ? t("Nuevo evento") : t("Editar evento")}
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
              onChange={(event_) => setTitle(event_.target.value)}
              required
              value={title}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block text-neutral-300">{t("Calendario")}</span>
            <select
              aria-label={t("Calendario")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              onChange={(event_) => setCalendarId(event_.target.value)}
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
            <span className="mb-1 block text-neutral-300">{t("Estado")}</span>
            <select
              aria-label={t("Estado")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              onChange={(event_) => setStatus(event_.target.value)}
              value={status}
            >
              {STATUS_OPTIONS.map((option) => (
                <option key={option.value} value={option.value}>
                  {t(option.label)}
                </option>
              ))}
            </select>
          </label>

          <label className="block text-sm">
            <span className="mb-1 block text-neutral-300">{t("Recurrencia")}</span>
            <select
              aria-label={t("Recurrencia")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2 disabled:opacity-60"
              disabled={event?.recurring && mode === "edit" && scope === "this"}
              onChange={(event_) => setRecurrence(event_.target.value)}
              value={recurrence}
            >
              {RECURRENCE_OPTIONS.map((option) => (
                <option key={option.value} value={option.value}>
                  {t(option.label)}
                </option>
              ))}
              {recurrence === "__custom" ? (
                <option value="__custom">{t("Personalizada")}</option>
              ) : null}
            </select>
          </label>

          {event?.recurring && event.occurrenceId && mode === "edit" ? (
            <fieldset className="text-sm">
              <legend className="mb-1 text-neutral-300">{t("Aplicar cambios a")}</legend>
              <label className="mr-4 inline-flex items-center gap-2">
                <input
                  checked={scope === "this"}
                  name="scope"
                  onChange={() => applyScope("this")}
                  type="radio"
                />
                {t("Solo esta vez")}
              </label>
              <label className="inline-flex items-center gap-2">
                <input
                  checked={scope === "all"}
                  name="scope"
                  onChange={() => applyScope("all")}
                  type="radio"
                />
                {t("Todas las ocurrencias")}
              </label>
            </fieldset>
          ) : null}

          <fieldset className="text-sm sm:col-span-2" disabled={remindersLocked}>
            <legend className="mb-1 text-neutral-300">{t("Recordatorios")}</legend>
            <div className="flex flex-wrap gap-x-4 gap-y-1">
              {REMINDER_OPTIONS.map((option) => (
                <label className="inline-flex items-center gap-1" key={option.value}>
                  <input
                    checked={selectedReminders.includes(option.value)}
                    onChange={(event_) => {
                      setSelectedReminders((previous) =>
                        event_.target.checked
                          ? [...previous, option.value].sort((a, b) => a - b)
                          : previous.filter((value) => value !== option.value),
                      );
                    }}
                    type="checkbox"
                  />
                  {t(option.label)}
                </label>
              ))}
            </div>
            {remindersLocked ? (
              <p className="mt-1 text-xs text-neutral-400">
                {t("Los recordatorios se aplican a toda la serie.")}
              </p>
            ) : null}
          </fieldset>

          <label className="flex items-center gap-2 text-sm sm:col-span-2">
            <input
              checked={allDay}
              onChange={(event_) => toggleAllDay(event_.target.checked)}
              type="checkbox"
            />
            {t("Todo el día")}
          </label>

          <label className="block text-sm">
            <span className="mb-1 block text-neutral-300">{t("Inicio")}</span>
            <input
              aria-label={t("Inicio")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              onChange={(event_) => setStart(event_.target.value)}
              required
              step={allDay ? undefined : 900}
              type={allDay ? "date" : "datetime-local"}
              value={start}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block text-neutral-300">{t("Fin")}</span>
            <input
              aria-label={t("Fin")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              onChange={(event_) => setEnd(event_.target.value)}
              required
              step={allDay ? undefined : 900}
              type={allDay ? "date" : "datetime-local"}
              value={end}
            />
            {allDay ? (
              <span className="mt-1 block text-xs text-neutral-500">
                {t("El día de fin no se incluye.")}
              </span>
            ) : null}
          </label>

          <label className="block text-sm">
            <span className="mb-1 block text-neutral-300">{t("Zona horaria")}</span>
            <input
              aria-label={t("Zona horaria del evento")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              onChange={(event_) => setTimezone(event_.target.value)}
              required
              value={timezone}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block text-neutral-300">{t("Ubicación")}</span>
            <input
              aria-label={t("Ubicación")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              maxLength={500}
              onChange={(event_) => setLocation(event_.target.value)}
              value={location}
            />
          </label>

          <label className="block text-sm sm:col-span-2">
            <span className="mb-1 block text-neutral-300">{t("URL")}</span>
            <input
              aria-label={t("URL")}
              className="w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              maxLength={2048}
              onChange={(event_) => setUrl(event_.target.value)}
              placeholder="https://"
              value={url}
            />
          </label>

          <label className="block text-sm sm:col-span-2">
            <span className="mb-1 block text-neutral-300">{t("Descripción")}</span>
            <textarea
              aria-label={t("Descripción")}
              className="min-h-24 w-full rounded border border-neutral-600 bg-neutral-950 px-3 py-2"
              maxLength={4000}
              onChange={(event_) => setDescription(event_.target.value)}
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
            {busy ? t("Guardando…") : t("Guardar evento")}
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
                {scope === "this" ? t("¿Eliminar esta ocurrencia?") : t("¿Eliminar toda la serie?")}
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
