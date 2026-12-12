import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState, type RefObject } from "react";

import {
  commands,
  type Calendar,
  type Event_Serialize as Event,
  type SearchResults_Serialize as SearchResults,
  type Task_Serialize as Task,
} from "../bindings";
import { errorMessage } from "../lib/app";
import { formatLocalDateTimeInZone } from "../lib/dates";
import { useI18n } from "../lib/i18n";

type Props = {
  calendars: Calendar[];
  timezone: string;
  inputRef: RefObject<HTMLInputElement | null>;
  onOpenEvent: (event: Event) => void;
  onOpenTask: (task: Task) => void;
};

function eventStartLabel(event: Event, timezone: string): string {
  if (event.allDay) {
    return event.startLocal.slice(0, 10);
  }
  return formatLocalDateTimeInZone(new Date(event.start), timezone).replace("T", " ");
}

export default function SearchBar({
  calendars,
  timezone,
  inputRef,
  onOpenEvent,
  onOpenTask,
}: Props) {
  const { t } = useI18n();
  const [term, setTerm] = useState("");
  const [debounced, setDebounced] = useState("");
  const [calendarId, setCalendarId] = useState("");
  const [start, setStart] = useState("");
  const [end, setEnd] = useState("");
  const [open, setOpen] = useState(false);
  const containerRef = useRef<HTMLDivElement | null>(null);
  const calendarsById = new Map(calendars.map((calendar) => [calendar.id, calendar]));
  const completeRange = start !== "" && end !== "";

  useEffect(() => {
    const timer = window.setTimeout(() => setDebounced(term.trim()), 200);
    return () => window.clearTimeout(timer);
  }, [term]);

  useEffect(() => {
    function onPointerDown(event: MouseEvent) {
      if (!containerRef.current?.contains(event.target as Node)) {
        setOpen(false);
      }
    }
    document.addEventListener("mousedown", onPointerDown);
    return () => document.removeEventListener("mousedown", onPointerDown);
  }, []);

  const enabled = open && (debounced.length > 0 || calendarId !== "" || completeRange);
  const searchQuery = useQuery<SearchResults>({
    queryKey: ["search", debounced, calendarId, start, end, timezone],
    queryFn: () =>
      commands.search(
        debounced,
        calendarId || null,
        completeRange ? start : null,
        completeRange ? end : null,
        timezone,
      ),
    enabled,
  });

  const results = searchQuery.data;
  const hasResults = Boolean(results && (results.events.length > 0 || results.tasks.length > 0));
  const empty = enabled && searchQuery.isSuccess && !hasResults;

  function close() {
    setOpen(false);
  }

  function openEvent(event: Event) {
    close();
    onOpenEvent(event);
  }

  function openTask(task: Task) {
    close();
    onOpenTask(task);
  }

  return (
    <div className="relative w-full sm:w-auto" ref={containerRef} role="search">
      <input
        aria-controls="panel-busqueda"
        aria-expanded={open}
        aria-label={t("Buscar")}
        className="w-full rounded border sm:w-56 border-neutral-600 bg-neutral-950 px-3 py-1.5 text-sm placeholder:text-neutral-500"
        maxLength={200}
        onChange={(event) => {
          setTerm(event.target.value);
          setOpen(true);
        }}
        onFocus={() => setOpen(true)}
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            close();
            event.currentTarget.blur();
          }
        }}
        placeholder={t("Buscar eventos y tareas…")}
        ref={inputRef}
        type="search"
        value={term}
      />

      {open ? (
        <div
          aria-label={t("Panel de búsqueda")}
          className="absolute left-0 right-auto z-40 mt-2 w-full max-w-[calc(100vw-2rem)] space-y-3 rounded-lg border border-neutral-700 bg-neutral-900 p-4 shadow-xl sm:left-auto sm:right-0 sm:w-[30rem]"
          id="panel-busqueda"
          role="region"
        >
          <div className="grid gap-2 sm:grid-cols-3">
            <label className="block text-xs">
              <span className="mb-1 block text-neutral-400">{t("Calendario")}</span>
              <select
                aria-label={t("Filtrar por calendario")}
                className="w-full rounded border border-neutral-600 bg-neutral-950 px-2 py-1"
                onChange={(event) => setCalendarId(event.target.value)}
                value={calendarId}
              >
                <option value="">{t("Todos")}</option>
                {calendars.map((calendar) => (
                  <option key={calendar.id} value={calendar.id}>
                    {calendar.name}
                  </option>
                ))}
              </select>
            </label>
            <label className="block text-xs">
              <span className="mb-1 block text-neutral-400">{t("Desde")}</span>
              <input
                aria-label={t("Desde")}
                className="w-full rounded border border-neutral-600 bg-neutral-950 px-2 py-1"
                onChange={(event) => setStart(event.target.value)}
                type="date"
                value={start}
              />
            </label>
            <label className="block text-xs">
              <span className="mb-1 block text-neutral-400">{t("Hasta")}</span>
              <input
                aria-label={t("Hasta")}
                className="w-full rounded border border-neutral-600 bg-neutral-950 px-2 py-1"
                onChange={(event) => setEnd(event.target.value)}
                type="date"
                value={end}
              />
            </label>
          </div>

          {start !== end && !completeRange ? (
            <p className="text-xs text-amber-400">
              {t("Completa «Desde» y «Hasta» para filtrar.")}
            </p>
          ) : null}

          <div aria-live="polite" className="max-h-[60vh] space-y-3 overflow-y-auto text-sm">
            {searchQuery.isFetching ? (
              <p className="text-xs text-neutral-500" role="status">
                {t("Buscando…")}
              </p>
            ) : null}

            {searchQuery.isError ? (
              <p className="text-xs text-red-400" role="alert">
                {t("No se pudo buscar:")} {errorMessage(searchQuery.error)}
              </p>
            ) : null}

            {empty && !searchQuery.isFetching ? (
              <p className="text-xs text-neutral-500">{t("Sin resultados.")}</p>
            ) : null}

            {results && results.events.length > 0 ? (
              <section aria-label={t("Eventos encontrados")}>
                <h3 className="mb-1 text-xs font-semibold tracking-wide text-neutral-400 uppercase">
                  {t("Eventos")}
                </h3>
                <ul className="space-y-1">
                  {results.events.map((event) => {
                    const calendar = calendarsById.get(event.calendarId);
                    return (
                      <li key={`${event.id}::${event.occurrenceId}`}>
                        <button
                          className="flex w-full items-start gap-2 rounded px-2 py-1 text-left hover:bg-neutral-800"
                          onClick={() => openEvent(event)}
                          type="button"
                        >
                          <span
                            aria-hidden="true"
                            className="mt-1.5 h-2.5 w-2.5 shrink-0 rounded-full"
                            style={{ backgroundColor: calendar?.color ?? "#4f46e5" }}
                          />
                          <span className="min-w-0 flex-1">
                            <span className="block truncate">{event.title}</span>
                            <span className="block text-[10px] text-neutral-500">
                              {eventStartLabel(event, timezone)}
                              {calendar ? ` · ${calendar.name}` : ""}
                              {event.recurring ? ` · ${t("Serie")}` : ""}
                            </span>
                          </span>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              </section>
            ) : null}

            {results && results.tasks.length > 0 ? (
              <section aria-label={t("Tareas encontradas")}>
                <h3 className="mb-1 text-xs font-semibold tracking-wide text-neutral-400 uppercase">
                  {t("Tareas")}
                </h3>
                <ul className="space-y-1">
                  {results.tasks.map((task) => {
                    const calendar = calendarsById.get(task.calendarId);
                    return (
                      <li key={task.id}>
                        <button
                          className="flex w-full items-start gap-2 rounded px-2 py-1 text-left hover:bg-neutral-800"
                          onClick={() => openTask(task)}
                          type="button"
                        >
                          <span
                            aria-hidden="true"
                            className="mt-1.5 h-2.5 w-2.5 shrink-0 rounded-full"
                            style={{ backgroundColor: calendar?.color ?? "#4f46e5" }}
                          />
                          <span className="min-w-0 flex-1">
                            <span className="block truncate">{task.title}</span>
                            <span className="block text-[10px] text-neutral-500">
                              {task.dueLocal
                                ? t("Vence {date}", { date: task.dueLocal })
                                : t("Sin vencimiento")}
                              {" · "}
                              {t(
                                task.status === "completed"
                                  ? "Completada"
                                  : task.status === "cancelled"
                                    ? "Cancelada"
                                    : "Pendiente",
                              )}
                              {calendar ? ` · ${calendar.name}` : ""}
                            </span>
                          </span>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              </section>
            ) : null}
          </div>

          <button className="text-xs text-neutral-400 underline" onClick={close} type="button">
            {t("Cerrar búsqueda")}
          </button>
        </div>
      ) : null}
    </div>
  );
}
