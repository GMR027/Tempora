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

/**
 * Simula el contrato IPC de Tauri en el navegador. Así la prueba E2E ejercita
 * la UI real (FullCalendar, editor, Query) sin depender de la app nativa.
 */
function installTauriMock() {
  const state = {
    onboarded: false,
    timezone: "America/Mexico_City",
    weekStart: 1,
    calendars: [] as Calendar[],
    events: [] as EventRow[],
    sequence: 1,
  };

  const bootstrap = () => ({
    needsOnboarding: !state.onboarded,
    calendars: state.calendars,
    settings: { timezone: state.timezone, weekStart: state.weekStart },
  });

  const nextId = (prefix: string) => `${prefix}-${state.sequence++}`;

  const pad = (value: number) => String(value).padStart(2, "0");
  const localDateTime = (date: Date) =>
    `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;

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
            schemaVersion: 3,
          };
        case "complete_onboarding":
          state.onboarded = true;
          state.timezone = String(args.timezone ?? state.timezone);
          state.weekStart = Number(args.weekStart ?? state.weekStart);
          if (state.calendars.length === 0) {
            state.calendars.push({
              id: nextId("cal"),
              name: "Personal",
              color: "#4f46e5",
              visible: true,
              isDefault: true,
              sortOrder: 0,
            });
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
          return { timezone: state.timezone, weekStart: state.weekStart };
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

  await page.screenshot({
    path: "docs/reportes/fase-3/evidencia/recurrencia-e2e.png",
  });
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
