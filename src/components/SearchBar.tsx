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

type Props = {
  calendars: Calendar[];
  timezone: string;
  inputRef: RefObject<HTMLInputElement | null>;
  onOpenEvent: (event: Event) => void;
  onOpenTask: (task: Task) => void;
};

const TASK_STATUS_LABELS: Record<string, string> = {
  pending: "Pendiente",
  completed: "Completada",
  cancelled: "Cancelada",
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
    <div className="relative" ref={containerRef} role="search">
      <input
        aria-controls="panel-busqueda"
        aria-expanded={open}
        aria-label="Buscar"
        className="w-56 rounded border border-neutral-600 bg-neutral-950 px-3 py-1.5 text-sm placeholder:text-neutral-500"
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
        placeholder="Buscar eventos y tareas…"
        ref={inputRef}
        type="search"
        value={term}
      />

      {open ? (
        <div
          aria-label="Panel de búsqueda"
          className="absolute right-0 z-40 mt-2 w-[min(30rem,calc(100vw-2rem))] space-y-3 rounded-lg border border-neutral-700 bg-neutral-900 p-4 shadow-xl"
          id="panel-busqueda"
          role="region"
        >
          <div className="grid gap-2 sm:grid-cols-3">
            <label className="block text-xs">
              <span className="mb-1 block text-neutral-400">Calendario</span>
              <select
                aria-label="Filtrar por calendario"
                className="w-full rounded border border-neutral-600 bg-neutral-950 px-2 py-1"
                onChange={(event) => setCalendarId(event.target.value)}
                value={calendarId}
              >
                <option value="">Todos</option>
                {calendars.map((calendar) => (
                  <option key={calendar.id} value={calendar.id}>
                    {calendar.name}
                  </option>
                ))}
              </select>
            </label>
            <label className="block text-xs">
              <span className="mb-1 block text-neutral-400">Desde</span>
              <input
                aria-label="Desde"
                className="w-full rounded border border-neutral-600 bg-neutral-950 px-2 py-1"
                onChange={(event) => setStart(event.target.value)}
                type="date"
                value={start}
              />
            </label>
            <label className="block text-xs">
              <span className="mb-1 block text-neutral-400">Hasta</span>
              <input
                aria-label="Hasta"
                className="w-full rounded border border-neutral-600 bg-neutral-950 px-2 py-1"
                onChange={(event) => setEnd(event.target.value)}
                type="date"
                value={end}
              />
            </label>
          </div>

          {start !== end && !completeRange ? (
            <p className="text-xs text-amber-400">Completa «Desde» y «Hasta» para filtrar.</p>
          ) : null}

          <div aria-live="polite" className="max-h-[60vh] space-y-3 overflow-y-auto text-sm">
            {searchQuery.isFetching ? (
              <p className="text-xs text-neutral-500" role="status">
                Buscando…
              </p>
            ) : null}

            {searchQuery.isError ? (
              <p className="text-xs text-red-400" role="alert">
                No se pudo buscar: {errorMessage(searchQuery.error)}
              </p>
            ) : null}

            {empty && !searchQuery.isFetching ? (
              <p className="text-xs text-neutral-500">Sin resultados.</p>
            ) : null}

            {results && results.events.length > 0 ? (
              <section aria-label="Eventos encontrados">
                <h3 className="mb-1 text-xs font-semibold tracking-wide text-neutral-400 uppercase">
                  Eventos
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
                              {event.recurring ? " · Serie" : ""}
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
              <section aria-label="Tareas encontradas">
                <h3 className="mb-1 text-xs font-semibold tracking-wide text-neutral-400 uppercase">
                  Tareas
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
                              {task.dueLocal ? `Vence ${task.dueLocal}` : "Sin vencimiento"}
                              {" · "}
                              {TASK_STATUS_LABELS[task.status] ?? task.status}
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
            Cerrar búsqueda
          </button>
        </div>
      ) : null}
    </div>
  );
}
