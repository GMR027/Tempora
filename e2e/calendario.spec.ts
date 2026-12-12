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

  (window as unknown as { __TAURI_INTERNALS__: { invoke: unknown } }).__TAURI_INTERNALS__ =
    {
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
              return (
                event.start < String(args.rangeEnd) && event.end > String(args.rangeStart)
              );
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
            };
            const event: EventRow = {
              id: nextId("ev"),
              calendarId: input.calendarId,
              title: input.title,
              description: input.description,
              location: input.location,
              url: input.url,
              start: input.start,
              end: input.end,
              startLocal: input.start,
              endLocal: input.end,
              allDay: input.allDay,
              timezone: input.timezone,
              status: input.status,
            };
            state.events.push(event);
            return event;
          }
          case "update_event": {
            const input = args.input as Partial<EventRow>;
            const event = state.events.find((item) => item.id === args.id);
            if (!event) throw { code: "not_found", message: "evento no existe" };
            Object.assign(event, input, {
              startLocal: input.start ?? event.startLocal,
              endLocal: input.end ?? event.endLocal,
            });
            return event;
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
  await expect(
    page.getByRole("heading", { name: "diciembre de 2026" }),
  ).toBeVisible();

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
