import { expect, test } from "@playwright/test";

type Calendar = {
  id: string;
  name: string;
  color: string;
  visible: boolean;
  isDefault: boolean;
  sortOrder: number;
};

type EventRow = {
  id: string;
  occurrenceId: string;
  recurring: boolean;
  rrule: string | null;
  calendarId: string;
  title: string;
  description: string;
  location: string;
  url: string;
  start: string;
  end: string;
  startLocal: string;
  endLocal: string;
  allDay: boolean;
  timezone: string;
  status: string;
  seriesCalendarId: string;
  seriesTimezone: string;
  seriesAllDay: boolean;
  seriesStartLocal: string;
  seriesEndLocal: string;
  seriesTitle: string;
  seriesDescription: string;
  seriesLocation: string;
  seriesUrl: string;
  seriesStatus: string;
};

type TaskRow = {
  id: string;
  calendarId: string;
  title: string;
  description: string;
  status: string;
  priority: number;
  dueLocal: string | null;
  completedAt: string | null;
};

/**
 * Simula el contrato IPC de Tauri en el navegador. Así la prueba E2E ejercita
 * la UI real (FullCalendar, editor, Query) sin depender de la app nativa.
 */
function installTauriMock() {
  const state = {
    onboarded: false,
    timezone: "America/Mexico_City",
    weekStart: 1,
    timeFormat: "24h",
    theme: "dark",
    language: "es",
    defaultCalendarId: null as string | null,
    runInBackground: false,
    calendars: [] as Calendar[],
    backups: [] as Array<{ name: string; createdAt: string; sizeBytes: number }>,
    events: [] as EventRow[],
    tasks: [] as TaskRow[],
    reminders: {} as Record<string, number[]>,
    sequence: 1,
  };

  const bootstrap = () => ({
    needsOnboarding: !state.onboarded,
    calendars: state.calendars,
    settings: {
      timezone: state.timezone,
      weekStart: state.weekStart,
      timeFormat: state.timeFormat,
      theme: state.theme,
      language: state.language,
      defaultCalendarId: state.defaultCalendarId,
      runInBackground: state.runInBackground,
    },
  });

  const nextId = (prefix: string) => `${prefix}-${state.sequence++}`;

  const pad = (value: number) => String(value).padStart(2, "0");
  const localDateTime = (date: Date) =>
    `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
  const normalizeText = (value: string) =>
    value
      .normalize("NFD")
      .replace(/\p{Diacritic}/gu, "")
      .toLowerCase();
  const datePart = (value: string) => value.slice(0, 10);

  (window as unknown as { __TAURI_INTERNALS__: { invoke: unknown } }).__TAURI_INTERNALS__ = {
    invoke: async (command: string, args: Record<string, unknown> = {}) => {
      switch (command) {
        case "bootstrap":
          return bootstrap();
        case "app_info":
          return {
            name: "Tempora",
            version: "0.1.0",
            dbReady: true,
            schemaVersion: 8,
          };
        case "complete_onboarding":
          state.onboarded = true;
          state.timezone = String(args.timezone ?? state.timezone);
          state.weekStart = Number(args.weekStart ?? state.weekStart);
          if (state.calendars.length === 0) {
            const calendar = {
              id: nextId("cal"),
              name: "Personal",
              color: "#4f46e5",
              visible: true,
              isDefault: true,
              sortOrder: 0,
            };
            state.calendars.push(calendar);
            state.defaultCalendarId = calendar.id;
          }
          return bootstrap();
        case "create_calendar": {
          const calendar: Calendar = {
            id: nextId("cal"),
            name: String(args.name),
            color: String(args.color),
            visible: true,
            isDefault: state.calendars.length === 0,
            sortOrder: state.calendars.length,
          };
          state.calendars.push(calendar);
          return calendar;
        }
        case "update_calendar": {
          const calendar = state.calendars.find((item) => item.id === args.id);
          if (!calendar) throw { code: "not_found", message: "calendario no existe" };
          calendar.name = String(args.name);
          calendar.color = String(args.color);
          return calendar;
        }
        case "set_calendar_visible": {
          const calendar = state.calendars.find((item) => item.id === args.id);
          if (!calendar) throw { code: "not_found", message: "calendario no existe" };
          calendar.visible = Boolean(args.visible);
          return calendar;
        }
        case "delete_calendar":
          state.calendars = state.calendars.filter((item) => item.id !== args.id);
          return null;
        case "update_settings":
          state.timezone = String(args.timezone ?? state.timezone);
          state.weekStart = Number(args.weekStart ?? state.weekStart);
          state.timeFormat = String(args.timeFormat ?? state.timeFormat);
          state.theme = String(args.theme ?? state.theme);
          state.language = String(args.language ?? state.language);
          state.defaultCalendarId = args.defaultCalendarId
            ? String(args.defaultCalendarId)
            : state.defaultCalendarId;
          state.runInBackground = Boolean(args.runInBackground ?? state.runInBackground);
          return bootstrap().settings;
        case "autostart_supported":
          return true;
        case "autostart_enabled":
          return false;
        case "set_autostart":
          return Boolean(args.enabled);
        case "list_backups":
          return state.backups;
        case "create_backup": {
          const backup = {
            name: `tempora-${state.backups.length + 1}.db`,
            createdAt: "2026-12-12T10:00:00Z",
            sizeBytes: 4096,
          };
          state.backups.push(backup);
          return backup;
        }
        case "list_event_reminders":
          return (state.reminders[String(args.eventId)] ?? []).map((value, index) => ({
            id: `rem-${index}`,
            eventId: String(args.eventId),
            minutesBefore: value,
          }));
        case "set_event_reminders": {
          const eventId = String(args.eventId);
          const minutes = args.minutes as number[];
          state.reminders[eventId] = minutes;
          return minutes.map((value, index) => ({
            id: `rem-${index}`,
            eventId,
            minutesBefore: value,
          }));
        }
        case "snooze_alarm":
        case "dismiss_alarm":
          return null;
        case "list_events":
          return state.events.filter((event) => {
            if (event.allDay) {
              return true;
            }
            return event.start < String(args.rangeEnd) && event.end > String(args.rangeStart);
          });
        case "create_event": {
          const input = args.input as {
            calendarId: string;
            title: string;
            description: string;
            location: string;
            url: string;
            start: string;
            end: string;
            allDay: boolean;
            timezone: string;
            status: string;
            rrule?: string | null;
          };
          const daily = input.rrule?.includes("FREQ=DAILY") ?? false;
          const weekly = input.rrule?.includes("FREQ=WEEKLY") ?? false;
          const count = daily ? 5 : weekly ? 4 : 1;
          const stepDays = weekly ? 7 : 1;
          const base = new Date(input.start);
          const masterId = nextId("ev");
          let first: EventRow | null = null;

          for (let index = 0; index < count; index += 1) {
            const startDate = new Date(base.getTime() + index * stepDays * 86400000);
            const endDate = new Date(startDate.getTime() + 60 * 60 * 1000);
            const event: EventRow = {
              id: masterId,
              occurrenceId: count > 1 ? localDateTime(startDate) : "",
              recurring: Boolean(input.rrule),
              rrule: input.rrule ?? null,
              calendarId: input.calendarId,
              title: input.title,
              description: input.description,
              location: input.location,
              url: input.url,
              start: localDateTime(startDate),
              end: localDateTime(endDate),
              startLocal: localDateTime(startDate),
              endLocal: localDateTime(endDate),
              allDay: input.allDay,
              timezone: input.timezone,
              status: input.status,
              seriesCalendarId: input.calendarId,
              seriesTimezone: input.timezone,
              seriesAllDay: input.allDay,
              seriesStartLocal: input.start,
              seriesEndLocal: input.end,
              seriesTitle: input.title,
              seriesDescription: input.description,
              seriesLocation: input.location,
              seriesUrl: input.url,
              seriesStatus: input.status,
            };
            state.events.push(event);
            first ??= event;
          }
          return first as EventRow;
        }
        case "update_event_occurrence": {
          const input = args.input as Partial<EventRow>;
          const event = state.events.find(
            (item) => item.id === args.id && item.occurrenceId === args.occurrenceId,
          );
          if (!event) throw { code: "not_found", message: "ocurrencia no existe" };
          Object.assign(event, input, {
            startLocal: input.start ?? event.startLocal,
            endLocal: input.end ?? event.endLocal,
          });
          return event;
        }
        case "delete_event_occurrence": {
          state.events = state.events.filter(
            (item) => !(item.id === args.id && item.occurrenceId === args.occurrenceId),
          );
          return null;
        }
        case "update_event": {
          const input = args.input as Partial<EventRow>;
          const matches = state.events.filter((item) => item.id === args.id);
          if (matches.length === 0) throw { code: "not_found", message: "evento no existe" };
          for (const event of matches) {
            Object.assign(event, input, {
              startLocal: input.start ?? event.startLocal,
              endLocal: input.end ?? event.endLocal,
              seriesTitle: input.title ?? event.seriesTitle,
              seriesDescription: input.description ?? event.seriesDescription,
              seriesLocation: input.location ?? event.seriesLocation,
              seriesUrl: input.url ?? event.seriesUrl,
              seriesStatus: input.status ?? event.seriesStatus,
            });
          }
          return matches[0];
        }
        case "delete_event":
          state.events = state.events.filter((item) => item.id !== args.id);
          return null;
        case "list_tasks":
          return [...state.tasks].sort((left, right) => {
            const rank = (status: string) =>
              status === "pending" ? 0 : status === "cancelled" ? 1 : 2;
            return (
              rank(left.status) - rank(right.status) ||
              (left.dueLocal ?? "9999").localeCompare(right.dueLocal ?? "9999") ||
              right.priority - left.priority
            );
          });
        case "create_task": {
          const input = args.input as {
            calendarId: string;
            title: string;
            description: string;
            status: string;
            priority: number;
            dueLocal?: string | null;
          };
          const task: TaskRow = {
            id: nextId("task"),
            calendarId: input.calendarId,
            title: input.title,
            description: input.description,
            status: input.status,
            priority: input.priority,
            dueLocal: input.dueLocal ?? null,
            completedAt: input.status === "completed" ? "2026-12-12T10:00:00Z" : null,
          };
          state.tasks.push(task);
          return task;
        }
        case "update_task": {
          const task = state.tasks.find((item) => item.id === args.id);
          if (!task) throw { code: "not_found", message: "tarea no existe" };
          const input = args.input as Partial<TaskRow>;
          Object.assign(task, input, {
            dueLocal: input.dueLocal ?? null,
            completedAt:
              input.status === "completed" ? (task.completedAt ?? "2026-12-12T10:00:00Z") : null,
          });
          return task;
        }
        case "set_task_status": {
          const task = state.tasks.find((item) => item.id === args.id);
          if (!task) throw { code: "not_found", message: "tarea no existe" };
          task.status = String(args.status);
          task.completedAt =
            task.status === "completed" ? (task.completedAt ?? "2026-12-12T10:00:00Z") : null;
          return task;
        }
        case "delete_task":
          state.tasks = state.tasks.filter((item) => item.id !== args.id);
          return null;
        case "search": {
          const query = String(args.query ?? "");
          const calendarId = args.calendarId ? String(args.calendarId) : null;
          const start = args.start ? String(args.start) : null;
          const end = args.end ? String(args.end) : null;
          const tokens = normalizeText(query)
            .split(/[^a-z0-9]+/)
            .filter(Boolean);
          const matches = (text: string) => {
            const normalized = normalizeText(text);
            return tokens.every((token) => normalized.includes(token));
          };
          const events = state.events.filter((event) => {
            if (calendarId && event.calendarId !== calendarId) return false;
            if (!matches(`${event.title} ${event.description} ${event.location}`)) return false;
            if (start && end) {
              const eventStart = datePart(event.startLocal);
              const eventEnd = datePart(event.endLocal);
              if (!(eventStart <= end && eventEnd > start)) return false;
            }
            return true;
          });
          const tasks = state.tasks.filter((task) => {
            if (calendarId && task.calendarId !== calendarId) return false;
            if (!matches(`${task.title} ${task.description}`)) return false;
            if (start && end) {
              if (!task.dueLocal || task.dueLocal < start || task.dueLocal > end) return false;
            }
            return true;
          });
          return { events: events.slice(0, 50), tasks: tasks.slice(0, 50) };
        }
        default:
          throw { code: "internal", message: `comando no simulado: ${command}` };
      }
    },
  };
}

test("onboarding, evento y visibilidad con FullCalendar real", async ({ page }) => {
  await page.addInitScript(installTauriMock);
  await page.goto("/");

  await expect(page.getByRole("heading", { name: "Configura Tempora" })).toBeVisible();
  await page.getByRole("button", { name: "Empezar" }).click();

  await expect(page.getByRole("button", { name: "Nuevo evento" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "diciembre de 2026" })).toBeVisible();

  await page.getByRole("button", { name: "Nuevo evento" }).click();
  await page.getByLabel("Título").fill("Cita E2E");
  await page.getByRole("button", { name: "Guardar evento" }).click();

  await expect(page.getByText("Cita E2E")).toBeVisible();

  await page.getByRole("tab", { name: /semana/i }).click();
  await expect(page.getByText("Cita E2E")).toBeVisible();

  await page.getByRole("tab", { name: /mes/i }).click();
  await page.getByRole("checkbox", { name: "Mostrar Personal" }).click();
  await expect(page.getByText("Cita E2E")).toHaveCount(0);
});

test("edita una sola ocurrencia de una serie", async ({ page }) => {
  await page.addInitScript(installTauriMock);
  await page.goto("/");

  await page.getByRole("button", { name: "Empezar" }).click();
  await page.getByRole("button", { name: "Nuevo evento" }).click();
  await page.getByLabel("Título").fill("Serie única");
  await page.getByLabel("Recurrencia").selectOption("DAILY");
  await page.getByRole("button", { name: "Guardar evento" }).click();

  await page.getByText("Serie única").first().click();
  expect(await page.getByRole("dialog", { name: "Editar evento" })).toBeVisible();
  await page.getByLabel("Título").fill("Excepción única");
  await page.getByRole("button", { name: "Guardar evento" }).click();

  await expect(page.getByText("Excepción única")).toBeVisible();
  expect(await page.getByText("Serie única").count()).toBeGreaterThan(0);
});

test("guarda recordatorios y los recupera al editar", async ({ page }) => {
  await page.addInitScript(installTauriMock);
  await page.goto("/");

  await page.getByRole("button", { name: "Empezar" }).click();
  await page.getByRole("button", { name: "Nuevo evento" }).click();
  await page.getByLabel("Título").fill("Con recordatorio");
  await page.getByRole("checkbox", { name: "10 minutos antes" }).check();
  await page.getByRole("button", { name: "Guardar evento" }).click();

  await page.getByText("Con recordatorio").first().click();
  await expect(page.getByRole("dialog", { name: "Editar evento" })).toBeVisible();
  await expect(page.getByRole("checkbox", { name: "10 minutos antes" })).toBeChecked();
  await expect(page.getByRole("checkbox", { name: "1 hora antes" })).not.toBeChecked();
});

test("crea una serie diaria y la muestra en el calendario", async ({ page }) => {
  await page.addInitScript(installTauriMock);
  await page.goto("/");

  await page.getByRole("button", { name: "Empezar" }).click();
  await page.getByRole("button", { name: "Nuevo evento" }).click();
  await page.getByLabel("Título").fill("Serie E2E");
  await page.getByLabel("Recurrencia").selectOption("DAILY");
  await page.getByRole("button", { name: "Guardar evento" }).click();

  await expect(page.getByText("Serie E2E").first()).toBeVisible();
  expect(await page.getByText("Serie E2E").count()).toBeGreaterThan(1);
});

test("edita todas las ocurrencias de una serie", async ({ page }) => {
  await page.addInitScript(installTauriMock);
  await page.goto("/");

  await page.getByRole("button", { name: "Empezar" }).click();
  await page.getByRole("button", { name: "Nuevo evento" }).click();
  await page.getByLabel("Título").fill("Serie global");
  await page.getByLabel("Recurrencia").selectOption("DAILY");
  await page.getByRole("button", { name: "Guardar evento" }).click();

  await page.getByText("Serie global").first().click();
  await page.getByRole("radio", { name: "Todas las ocurrencias" }).click();
  await page.getByLabel("Título").fill("Serie maestra");
  await page.getByRole("button", { name: "Guardar evento" }).click();

  await expect(page.getByText("Serie maestra").first()).toBeVisible();
  expect(await page.getByText("Serie maestra").count()).toBeGreaterThan(1);
  await expect(page.getByText("Serie global")).toHaveCount(0);
});

test("crea una tarea, la superpone y la completa", async ({ page }) => {
  await page.addInitScript(installTauriMock);
  await page.goto("/");

  const today = new Date().toISOString().slice(0, 10);
  await page.getByRole("button", { name: "Empezar" }).click();
  await page.getByRole("button", { name: "Nueva tarea" }).click();
  await page.getByLabel("Título").fill("Pagar renta");
  await page.getByLabel("Vencimiento").fill(today);
  await page.getByLabel("Prioridad").selectOption("2");
  await page.getByRole("button", { name: "Guardar tarea" }).click();

  await expect(page.getByRole("button", { name: "Pagar renta", exact: true })).toBeVisible();
  await expect(page.getByText("☐ Pagar renta")).toBeVisible();
  await page.screenshot({
    path: "test-results/fase-4-tareas.png",
  });

  await page.getByRole("tab", { name: /semana/i }).click();
  await expect(page.getByText("☐ Pagar renta")).toBeVisible();
  await page.getByRole("tab", { name: /mes/i }).click();

  await page.getByRole("checkbox", { name: "Completar Pagar renta" }).click();
  await expect(page.getByText("☐ Pagar renta")).toHaveCount(0);

  await page.getByLabel("Buscar").fill("renta");
  await expect(page.getByRole("button", { name: /Pagar renta/ })).toBeVisible();
  await page.screenshot({
    path: "test-results/fase-4-busqueda.png",
  });
  await page.getByRole("button", { name: /Pagar renta/ }).click();
  await expect(page.getByRole("dialog", { name: "Editar tarea" })).toBeVisible();
});

test("cambia idioma y crea una copia desde ajustes", async ({ page }) => {
  await page.addInitScript(installTauriMock);
  await page.goto("/");

  await page.getByRole("button", { name: "Empezar" }).click();
  await page.getByRole("button", { name: "Ajustes" }).click();
  await page.getByLabel("Idioma").selectOption("en");
  await page.getByRole("button", { name: "Guardar ajustes" }).click();

  await expect(page.getByRole("button", { name: "New event" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Settings" })).toBeVisible();
  await page.getByRole("button", { name: "Create backup" }).click();
  await expect(page.getByText(/4.0 KB/)).toBeVisible();
});

test("la búsqueda ignora acentos y no devuelve resultados obsoletos", async ({ page }) => {
  await page.addInitScript(installTauriMock);
  await page.goto("/");

  await page.getByRole("button", { name: "Empezar" }).click();
  await page.getByRole("button", { name: "Nuevo evento" }).click();
  await page.getByLabel("Título").fill("Café de equipo");
  await page.getByRole("button", { name: "Guardar evento" }).click();

  await page.getByLabel("Buscar").fill("cafe");
  await expect(page.getByRole("button", { name: /Café de equipo/ })).toBeVisible();
  await page.keyboard.press("Escape");

  await page.getByText("Café de equipo").first().click();
  await page.getByLabel("Título").fill("Té de equipo");
  await page.getByRole("button", { name: "Guardar evento" }).click();

  await page.getByLabel("Buscar").fill("cafe");
  await expect(page.getByText("Sin resultados.")).toBeVisible();
  await page.getByLabel("Buscar").fill("te");
  await expect(page.getByRole("button", { name: /Té de equipo/ })).toBeVisible();
});
