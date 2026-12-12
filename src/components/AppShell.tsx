import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { CalendarRef as FullCalendarRef } from "@fullcalendar/react";
import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";

import {
  commands,
  type Bootstrap,
  type Calendar,
  type EventInput_Deserialize as EventInput,
  type Event_Serialize as Event,
  type Task_Serialize as Task,
  type TaskInput_Deserialize as TaskInput,
} from "../bindings";
import { bootstrapQueryKey, errorMessage, WEEK_START_OPTIONS } from "../lib/app";
import { useI18n } from "../lib/i18n";
import { defaultEventTimes } from "../lib/dates";
import CalendarForm from "./CalendarForm";
import type { ViewEvent } from "./CalendarView";
import EventEditor from "./EventEditor";
import SearchBar from "./SearchBar";
import SettingsPanel from "./SettingsPanel";
import TaskEditor from "./TaskEditor";
import TaskPanel from "./TaskPanel";

// FullCalendar y sus plugins se cargan en un chunk aparte (ADR 0005).
const CalendarView = lazy(() => import("./CalendarView"));

type Mode = { kind: "create" } | { kind: "edit"; calendar: Calendar } | null;
type EditorState =
  | { mode: "create"; start: string; end: string; allDay: boolean }
  | { mode: "edit"; event: Event }
  | null;
type TaskEditorState = { mode: "create" } | { mode: "edit"; task: Task } | null;

function eventToInput(
  event: Event,
  overrides: Partial<Pick<EventInput, "start" | "end" | "allDay">> = {},
): EventInput {
  return {
    calendarId: event.calendarId,
    title: event.title,
    description: event.description,
    location: event.location,
    url: event.url,
    start: overrides.start ?? event.startLocal,
    end: overrides.end ?? event.endLocal,
    allDay: overrides.allDay ?? event.allDay,
    timezone: event.timezone,
    status: event.status,
    rrule: event.rrule,
  };
}

function viewEventId(event: Event): string {
  return event.recurring ? `${event.id}::${event.occurrenceId}` : event.id;
}

function nextDate(date: string): string {
  const value = new Date(`${date}T00:00:00Z`);
  value.setUTCDate(value.getUTCDate() + 1);
  return value.toISOString().slice(0, 10);
}

export default function AppShell({ bootstrap }: { bootstrap: Bootstrap }) {
  const { t } = useI18n();
  const queryClient = useQueryClient();
  const calendarRef = useRef<FullCalendarRef | null>(null);
  const newCalendarButtonRef = useRef<HTMLButtonElement>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);

  const [mode, setMode] = useState<Mode>(null);
  const [confirmingDelete, setConfirmingDelete] = useState<string | null>(null);
  const [editor, setEditor] = useState<EditorState>(null);
  const [taskEditor, setTaskEditor] = useState<TaskEditorState>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [range, setRange] = useState<{ startUtc: string; endUtc: string } | null>(null);

  const invalidateCalendars = () => queryClient.invalidateQueries({ queryKey: bootstrapQueryKey });
  const invalidateEvents = () => {
    queryClient.invalidateQueries({ queryKey: ["events"] });
    queryClient.invalidateQueries({ queryKey: ["search"] });
  };
  const invalidateTasks = () => {
    queryClient.invalidateQueries({ queryKey: ["tasks"] });
    queryClient.invalidateQueries({ queryKey: ["search"] });
  };

  const eventsQuery = useQuery({
    queryKey: ["events", range?.startUtc, range?.endUtc, bootstrap.settings.timezone],
    queryFn: async () => {
      if (!range) {
        return [];
      }
      return commands.listEvents(range.startUtc, range.endUtc, bootstrap.settings.timezone);
    },
    enabled: Boolean(range),
  });

  const tasksQuery = useQuery({
    queryKey: ["tasks"],
    queryFn: () => commands.listTasks(),
  });

  const remindersQuery = useQuery({
    queryKey: ["event-reminders", editor?.mode === "edit" ? editor.event.id : null],
    queryFn: () =>
      editor?.mode === "edit" ? commands.listEventReminders(editor.event.id) : Promise.resolve([]),
    enabled: editor?.mode === "edit",
  });

  const create = useMutation({
    mutationFn: ({ name, color }: { name: string; color: string }) =>
      commands.createCalendar(name, color),
    onSuccess: async () => {
      closeForm();
      await invalidateCalendars();
    },
  });

  const update = useMutation({
    mutationFn: (calendar: Calendar) =>
      commands.updateCalendar(calendar.id, calendar.name, calendar.color),
    onSuccess: async () => {
      closeForm();
      await invalidateCalendars();
    },
  });

  const visibility = useMutation({
    mutationFn: ({ id, visible }: { id: string; visible: boolean }) =>
      commands.setCalendarVisible(id, visible),
    onSuccess: invalidateCalendars,
  });

  const remove = useMutation({
    mutationFn: (id: string) => commands.deleteCalendar(id),
    onSuccess: async () => {
      setConfirmingDelete(null);
      await invalidateCalendars();
      focusNewCalendarButton();
    },
  });

  const createEvent = useMutation({
    mutationFn: (input: EventInput) => commands.createEvent(input),
    onSuccess: invalidateEvents,
  });

  const updateEvent = useMutation({
    mutationFn: ({ id, input }: { id: string; input: EventInput }) =>
      commands.updateEvent(id, input),
    onSuccess: invalidateEvents,
  });

  const updateOccurrence = useMutation({
    mutationFn: ({
      id,
      occurrenceId,
      input,
    }: {
      id: string;
      occurrenceId: string;
      input: EventInput;
    }) => commands.updateEventOccurrence(id, occurrenceId, input),
    onSuccess: invalidateEvents,
  });

  const moveEvent = useMutation({
    mutationFn: ({
      id,
      occurrenceId,
      input,
    }: {
      id: string;
      occurrenceId: string;
      input: EventInput;
    }) =>
      occurrenceId
        ? commands.updateEventOccurrence(id, occurrenceId, input)
        : commands.updateEvent(id, input),
    onSuccess: invalidateEvents,
  });

  const removeEvent = useMutation({
    mutationFn: (id: string) => commands.deleteEvent(id),
    onSuccess: invalidateEvents,
  });

  const removeOccurrence = useMutation({
    mutationFn: ({ id, occurrenceId }: { id: string; occurrenceId: string }) =>
      commands.deleteEventOccurrence(id, occurrenceId),
    onSuccess: invalidateEvents,
  });

  const createTask = useMutation({
    mutationFn: (input: TaskInput) => commands.createTask(input),
    onSuccess: invalidateTasks,
  });

  const updateTask = useMutation({
    mutationFn: ({ id, input }: { id: string; input: TaskInput }) => commands.updateTask(id, input),
    onSuccess: invalidateTasks,
  });

  const toggleTask = useMutation({
    mutationFn: ({ id, status }: { id: string; status: string }) =>
      commands.setTaskStatus(id, status),
    onSuccess: invalidateTasks,
  });

  const removeTask = useMutation({
    mutationFn: (id: string) => commands.deleteTask(id),
    onSuccess: invalidateTasks,
  });

  const operationError = remove.error ?? visibility.error;

  function focusNewCalendarButton() {
    requestAnimationFrame(() => newCalendarButtonRef.current?.focus());
  }

  function closeForm() {
    create.reset();
    update.reset();
    setMode(null);
    focusNewCalendarButton();
  }

  function openCreateCalendar() {
    create.reset();
    update.reset();
    setMode({ kind: "create" });
  }

  function openEditCalendar(calendar: Calendar) {
    create.reset();
    update.reset();
    setMode({ kind: "edit", calendar });
  }

  const openCreateEventNow = useCallback(() => {
    const viewDate = calendarRef.current?.getApi().getDate() ?? new Date();
    const times = defaultEventTimes(bootstrap.settings.timezone, viewDate);
    setEditor({ mode: "create", start: times.start, end: times.end, allDay: false });
  }, [bootstrap.settings.timezone]);

  function openEditorForSelection(start: string, end: string, allDay: boolean) {
    setEditor({ mode: "create", start, end, allDay });
  }

  function openEditorForEvent(id: string) {
    if (id.startsWith("task::")) {
      const task = (tasksQuery.data ?? []).find((candidate) => candidate.id === id.slice(6));
      if (task) {
        openTaskEditor(task);
      }
      return;
    }

    const event = (eventsQuery.data ?? []).find((candidate) => viewEventId(candidate) === id);
    if (event) {
      setEditor({ mode: "edit", event });
    }
  }

  function openCreateTask() {
    createTask.reset();
    updateTask.reset();
    setTaskEditor({ mode: "create" });
  }

  function openTaskEditor(task: Task) {
    createTask.reset();
    updateTask.reset();
    setTaskEditor({ mode: "edit", task });
  }

  function handleTaskToggle(task: Task) {
    toggleTask.mutate({
      id: task.id,
      status: task.status === "completed" ? "pending" : "completed",
    });
  }

  async function saveTask(input: TaskInput) {
    if (taskEditor?.mode === "edit") {
      await updateTask.mutateAsync({ id: taskEditor.task.id, input });
    } else {
      await createTask.mutateAsync(input);
    }
  }

  async function deleteCurrentTask() {
    if (taskEditor?.mode === "edit") {
      await removeTask.mutateAsync(taskEditor.task.id);
    }
  }

  function handleEventChange(id: string, start: string, end: string, allDay: boolean) {
    const event = (eventsQuery.data ?? []).find((candidate) => viewEventId(candidate) === id);
    if (!event) {
      return;
    }
    moveEvent.mutate({
      id: event.id,
      occurrenceId: event.recurring ? event.occurrenceId : "",
      input: eventToInput(event, { start, end, allDay }),
    });
  }

  const handleRangeChange = useCallback((startUtc: string, endUtc: string) => {
    setRange((previous) =>
      previous?.startUtc === startUtc && previous?.endUtc === endUtc
        ? previous
        : { startUtc, endUtc },
    );
  }, []);

  async function saveEvent(input: EventInput, scope: "this" | "all", reminders: number[]) {
    let saved: Event;
    if (editor?.mode === "edit") {
      if (editor.event.recurring && editor.event.occurrenceId && scope === "this") {
        saved = await updateOccurrence.mutateAsync({
          id: editor.event.id,
          occurrenceId: editor.event.occurrenceId,
          input,
        });
      } else {
        saved = await updateEvent.mutateAsync({ id: editor.event.id, input });
      }
    } else {
      saved = await createEvent.mutateAsync(input);
    }
    const seriesOnly =
      editor?.mode === "edit" &&
      editor.event.recurring &&
      Boolean(editor.event.occurrenceId) &&
      scope === "this";
    if (!seriesOnly) {
      await commands.setEventReminders(saved.id, reminders);
      await queryClient.invalidateQueries({ queryKey: ["event-reminders", saved.id] });
    }
  }

  async function deleteCurrentEvent(scope: "this" | "all") {
    if (editor?.mode === "edit") {
      if (editor.event.recurring && editor.event.occurrenceId && scope === "this") {
        await removeOccurrence.mutateAsync({
          id: editor.event.id,
          occurrenceId: editor.event.occurrenceId,
        });
      } else {
        await removeEvent.mutateAsync(editor.event.id);
      }
    }
  }

  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) {
      return;
    }
    let dispose: (() => void) | undefined;
    let cancelled = false;
    void import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<{
          eventId: string;
          occurrenceId: string;
          startLocal: string;
        }>("open-event", async ({ payload }) => {
          try {
            const event = await commands.getEventOccurrence(
              payload.eventId,
              payload.occurrenceId,
              payload.startLocal,
              bootstrap.settings.timezone,
            );
            setEditor({ mode: "edit", event });
            await queryClient.invalidateQueries({ queryKey: ["events"] });
          } catch {
            // La alarma ya no existe o el evento fue borrado.
          }
        }),
      )
      .then((unlisten) => {
        if (cancelled) {
          unlisten();
        } else {
          dispose = unlisten;
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      dispose?.();
    };
  }, [bootstrap.settings.timezone, queryClient]);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        if (editor || taskEditor || settingsOpen) {
          return;
        }
        event.preventDefault();
        searchInputRef.current?.focus();
        return;
      }

      const target = event.target as HTMLElement | null;
      if (
        target?.closest("input, textarea, select, [contenteditable='true']") ||
        editor ||
        taskEditor ||
        settingsOpen ||
        event.ctrlKey ||
        event.metaKey ||
        event.altKey
      ) {
        return;
      }

      if (event.key.toLowerCase() === "n") {
        event.preventDefault();
        openCreateEventNow();
      } else if (event.key.toLowerCase() === "t") {
        event.preventDefault();
        calendarRef.current?.getApi().today();
      }
    }

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [editor, taskEditor, settingsOpen, openCreateEventNow]);

  const calendarsById = new Map(bootstrap.calendars.map((calendar) => [calendar.id, calendar]));
  const eventViewEvents: ViewEvent[] = (eventsQuery.data ?? [])
    .filter((event) => calendarsById.get(event.calendarId)?.visible)
    .map((event) => {
      const color = calendarsById.get(event.calendarId)?.color ?? "#4f46e5";
      return {
        id: viewEventId(event),
        title: event.title,
        start: event.start,
        end: event.end,
        allDay: event.allDay,
        backgroundColor: color,
        borderColor: color,
        extendedProps: { timeZone: event.timezone, kind: "event" as const },
      };
    });
  const taskViewEvents: ViewEvent[] = (tasksQuery.data ?? [])
    .filter(
      (task) =>
        task.status === "pending" &&
        task.dueLocal !== null &&
        calendarsById.get(task.calendarId)?.visible,
    )
    .map((task) => {
      const color = calendarsById.get(task.calendarId)?.color ?? "#4f46e5";
      return {
        id: `task::${task.id}`,
        title: `☐ ${task.title}`,
        start: task.dueLocal as string,
        end: nextDate(task.dueLocal as string),
        allDay: true,
        backgroundColor: color,
        borderColor: color,
        classNames: ["tempora-task"],
        editable: false,
        extendedProps: { timeZone: bootstrap.settings.timezone, kind: "task" as const },
      };
    });
  const viewEvents = [...eventViewEvents, ...taskViewEvents];

  const visibleCalendars = bootstrap.calendars.filter((calendar) => calendar.visible);
  const defaultCalendarId =
    bootstrap.calendars.find(
      (calendar) => calendar.id === bootstrap.settings.defaultCalendarId && calendar.visible,
    )?.id ??
    visibleCalendars[0]?.id ??
    bootstrap.calendars[0]?.id ??
    "";
  const editorDefaults =
    editor?.mode === "create"
      ? { start: editor.start, end: editor.end, allDay: editor.allDay }
      : { start: "", end: "", allDay: false };

  return (
    <div className="flex min-h-screen flex-col bg-neutral-950 text-neutral-100 md:h-screen">
      <header className="flex flex-wrap items-baseline justify-between gap-3 border-b border-neutral-800 px-4 pt-10 pb-3 md:px-6 md:py-4">
        <div>
          <h1 className="text-xl font-semibold">Tempora</h1>
          <p className="text-xs tracking-widest text-neutral-500 uppercase">
            {t("F6 · Recordatorios")}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2 md:gap-3">
          <p className="hidden text-xs text-neutral-500 sm:block">
            {bootstrap.settings.timezone} · {t("semana empieza en")}{" "}
            {t(
              WEEK_START_OPTIONS.find((option) => option.value === bootstrap.settings.weekStart)
                ?.label ?? "Lunes",
            )}
          </p>
          <SearchBar
            calendars={bootstrap.calendars}
            inputRef={searchInputRef}
            onOpenEvent={(event) => setEditor({ mode: "edit", event })}
            onOpenTask={openTaskEditor}
            timezone={bootstrap.settings.timezone}
          />
          <button
            className="rounded border border-neutral-600 px-3 py-1.5 text-sm"
            onClick={() => setSettingsOpen(true)}
            type="button"
          >
            {t("Ajustes")}
          </button>
          <button
            className="rounded bg-indigo-600 px-3 py-1.5 text-sm font-medium text-white"
            onClick={openCreateEventNow}
            type="button"
          >
            {t("Nuevo evento")}
          </button>
        </div>
      </header>

      <div className="flex min-h-0 flex-1 flex-col md:flex-row">
        <aside
          aria-label={t("Calendarios")}
          className="max-h-[45vh] w-full shrink-0 space-y-4 overflow-y-auto border-b border-neutral-800 p-4 md:max-h-none md:w-80 md:border-r md:border-b-0"
        >
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-medium">{t("Calendarios")}</h2>
            <button
              className="rounded border border-neutral-600 px-2 py-1 text-xs"
              onClick={openCreateCalendar}
              ref={newCalendarButtonRef}
              type="button"
            >
              {t("Nuevo calendario")}
            </button>
          </div>

          {operationError ? (
            <p className="text-xs text-red-400" role="alert">
              {errorMessage(operationError)}
            </p>
          ) : null}

          <ul className="space-y-1">
            {bootstrap.calendars.map((calendar) => (
              <li className="rounded px-2 py-1.5 hover:bg-neutral-900" key={calendar.id}>
                <div className="flex items-center gap-2">
                  <input
                    aria-label={t("Mostrar {name}", { name: calendar.name })}
                    checked={calendar.visible}
                    onChange={(event) =>
                      visibility.mutate({
                        id: calendar.id,
                        visible: event.target.checked,
                      })
                    }
                    type="checkbox"
                  />
                  <span
                    aria-hidden="true"
                    className="h-3 w-3 shrink-0 rounded-full"
                    style={{ backgroundColor: calendar.color }}
                  />
                  <span className="flex-1 truncate text-sm">{calendar.name}</span>
                  <button
                    aria-label={t("Editar {name}", { name: calendar.name })}
                    className="text-xs text-neutral-400 hover:text-neutral-100"
                    onClick={() => openEditCalendar(calendar)}
                    type="button"
                  >
                    {t("Editar")}
                  </button>
                  <button
                    aria-label={t("Eliminar {name}", { name: calendar.name })}
                    className="text-xs text-neutral-400 hover:text-red-400"
                    onClick={() => {
                      remove.reset();
                      setConfirmingDelete(calendar.id);
                    }}
                    type="button"
                  >
                    {t("Eliminar")}
                  </button>
                </div>

                {calendar.isDefault ? (
                  <p className="mt-1 pl-5 text-[10px] text-neutral-500">{t("Predeterminado")}</p>
                ) : null}

                {confirmingDelete === calendar.id ? (
                  <div
                    aria-label={t("Confirmar eliminación de {name}", { name: calendar.name })}
                    className="mt-2 flex items-center gap-2 pl-5 text-xs"
                    role="group"
                  >
                    <span>{t("¿Eliminar «{name}»?", { name: calendar.name })}</span>
                    <button
                      autoFocus
                      className="rounded bg-red-700 px-2 py-0.5 text-white"
                      disabled={remove.isPending}
                      onClick={() => remove.mutate(calendar.id)}
                      type="button"
                    >
                      {t("Sí")}
                    </button>
                    <button
                      className="rounded border border-neutral-600 px-2 py-0.5"
                      onClick={() => {
                        remove.reset();
                        setConfirmingDelete(null);
                        focusNewCalendarButton();
                      }}
                      type="button"
                    >
                      {t("No")}
                    </button>
                  </div>
                ) : null}

                {mode?.kind === "edit" && mode.calendar.id === calendar.id ? (
                  <div className="mt-2 pl-5">
                    <CalendarForm
                      busy={update.isPending}
                      error={update.error ? errorMessage(update.error) : null}
                      initialColor={calendar.color}
                      initialName={calendar.name}
                      key={calendar.id}
                      onCancel={closeForm}
                      onSubmit={(name, color) => update.mutate({ ...calendar, name, color })}
                      submitLabel="Guardar cambios"
                    />
                  </div>
                ) : null}
              </li>
            ))}
          </ul>

          {mode?.kind === "create" ? (
            <CalendarForm
              busy={create.isPending}
              error={create.error ? errorMessage(create.error) : null}
              onCancel={closeForm}
              onSubmit={(name, color) => create.mutate({ name, color })}
              submitLabel="Crear calendario"
            />
          ) : null}

          <p className="text-xs text-neutral-600">
            {t("{count} de 50 calendarios. La visibilidad se guarda al instante.", {
              count: bootstrap.calendars.length,
            })}
          </p>

          <p className="text-xs text-neutral-600">
            {t("Atajos:")} <kbd>N</kbd> {t("nuevo evento")}, <kbd>T</kbd> {t("hoy")},{" "}
            <kbd>Ctrl</kbd>+<kbd>K</kbd> {t("buscar.")}
          </p>

          <TaskPanel
            calendars={bootstrap.calendars}
            error={tasksQuery.isError ? errorMessage(tasksQuery.error) : null}
            loading={tasksQuery.isPending}
            onCreate={openCreateTask}
            onEdit={openTaskEditor}
            onRetry={() => tasksQuery.refetch()}
            onToggle={handleTaskToggle}
            tasks={(tasksQuery.data ?? []).filter(
              (task) => calendarsById.get(task.calendarId)?.visible,
            )}
            timezone={bootstrap.settings.timezone}
          />

          {toggleTask.error ? (
            <p className="text-xs text-red-400" role="alert">
              {t("No se pudo actualizar la tarea:")} {errorMessage(toggleTask.error)}
            </p>
          ) : null}
        </aside>

        <main className="flex min-h-[32rem] min-w-0 flex-1 flex-col gap-2 overflow-hidden p-4">
          {moveEvent.error ? (
            <p className="text-xs text-red-400" role="alert">
              {t("No se pudo mover el evento:")} {errorMessage(moveEvent.error)}
            </p>
          ) : null}
          {eventsQuery.isError ? (
            <p className="text-xs text-red-400" role="alert">
              {t("No se pudieron cargar los eventos:")} {errorMessage(eventsQuery.error)}{" "}
              <button className="underline" onClick={() => eventsQuery.refetch()} type="button">
                {t("Reintentar")}
              </button>
            </p>
          ) : null}
          {visibleCalendars.length === 0 ? (
            <p className="text-xs text-amber-400">
              {t("Todos los calendarios están ocultos; activa alguno para ver sus eventos.")}
            </p>
          ) : null}

          <div className="min-h-0 flex-1">
            <Suspense
              fallback={<p className="text-sm text-neutral-500">{t("Cargando calendario…")}</p>}
            >
              <CalendarView
                calendarRef={calendarRef}
                events={viewEvents}
                firstDay={bootstrap.settings.weekStart}
                language={bootstrap.settings.language === "en" ? "en" : "es"}
                timeFormat={bootstrap.settings.timeFormat}
                timeZone={bootstrap.settings.timezone}
                onEventChange={handleEventChange}
                onEventClick={openEditorForEvent}
                onRangeChange={handleRangeChange}
                onSelect={openEditorForSelection}
              />
            </Suspense>
          </div>
        </main>
      </div>

      {editor && editor.mode === "edit" && remindersQuery.isPending ? (
        <div
          aria-label={t("Editar evento")}
          aria-modal="true"
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4"
          role="dialog"
        >
          <div className="w-full max-w-sm rounded-lg border border-neutral-700 bg-neutral-900 p-4 text-sm">
            <p>{t("Cargando recordatorios…")}</p>
            <button
              className="mt-3 rounded border border-neutral-600 px-3 py-1.5 text-xs"
              onClick={() => setEditor(null)}
              type="button"
            >
              {t("Cerrar")}
            </button>
          </div>
        </div>
      ) : editor && editor.mode === "edit" && remindersQuery.isError ? (
        <div
          aria-label={t("Editar evento")}
          aria-modal="true"
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4"
          role="dialog"
        >
          <div className="w-full max-w-sm rounded-lg border border-neutral-700 bg-neutral-900 p-4 text-sm">
            <p>{t("No se pudieron cargar los recordatorios.")}</p>
            <div className="mt-3 flex gap-2">
              <button
                className="rounded border border-neutral-600 px-3 py-1.5 text-xs"
                onClick={() => setEditor(null)}
                type="button"
              >
                {t("Cerrar")}
              </button>
              <button
                className="rounded bg-indigo-600 px-3 py-1.5 text-xs"
                onClick={() => remindersQuery.refetch()}
                type="button"
              >
                {t("Reintentar")}
              </button>
            </div>
          </div>
        </div>
      ) : editor ? (
        <EventEditor
          calendars={bootstrap.calendars}
          defaultAllDay={editorDefaults.allDay}
          defaultEnd={editorDefaults.end}
          defaultStart={editorDefaults.start}
          defaultTimezone={bootstrap.settings.timezone}
          defaultCalendarId={defaultCalendarId}
          event={editor.mode === "edit" ? editor.event : undefined}
          mode={editor.mode}
          onClose={() => setEditor(null)}
          onDelete={editor.mode === "edit" ? deleteCurrentEvent : undefined}
          onSave={saveEvent}
          reminders={(remindersQuery.data ?? []).map((reminder) => reminder.minutesBefore)}
        />
      ) : null}

      {settingsOpen ? (
        <SettingsPanel bootstrap={bootstrap} onClose={() => setSettingsOpen(false)} />
      ) : null}

      {taskEditor ? (
        <TaskEditor
          calendars={bootstrap.calendars}
          defaultCalendarId={defaultCalendarId}
          mode={taskEditor.mode}
          onClose={() => setTaskEditor(null)}
          onDelete={taskEditor.mode === "edit" ? deleteCurrentTask : undefined}
          onSave={saveTask}
          task={taskEditor.mode === "edit" ? taskEditor.task : undefined}
        />
      ) : null}
    </div>
  );
}
