import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import App from "./App";
import type {
  Bootstrap,
  Calendar,
  Event_Serialize as CalendarEvent,
  Task_Serialize as Task,
} from "./bindings";

const api = vi.hoisted(() => ({
  bootstrap: vi.fn(),
  completeOnboarding: vi.fn(),
  createCalendar: vi.fn(),
  updateCalendar: vi.fn(),
  setCalendarVisible: vi.fn(),
  deleteCalendar: vi.fn(),
  updateSettings: vi.fn(),
  listEvents: vi.fn(),
  createEvent: vi.fn(),
  updateEvent: vi.fn(),
  updateEventOccurrence: vi.fn(),
  deleteEventOccurrence: vi.fn(),
  deleteEvent: vi.fn(),
  listEventReminders: vi.fn(),
  setEventReminders: vi.fn(),
  snoozeAlarm: vi.fn(),
  dismissAlarm: vi.fn(),
  listTasks: vi.fn(),
  createTask: vi.fn(),
  updateTask: vi.fn(),
  setTaskStatus: vi.fn(),
  deleteTask: vi.fn(),
  search: vi.fn(),
  listBackups: vi.fn(),
  createBackup: vi.fn(),
  restoreBackup: vi.fn(),
  importIcsFile: vi.fn(),
  exportIcsFile: vi.fn(),
  autostartSupported: vi.fn(),
  autostartEnabled: vi.fn(),
  setAutostart: vi.fn(),
}));

vi.mock("./bindings", () => ({ commands: api }));

vi.mock("./components/CalendarView", () => ({
  default: ({
    events,
    onEventClick,
    onEventChange,
    onRangeChange,
  }: {
    events: Array<{ id: string; title: string }>;
    onEventClick: (id: string) => void;
    onEventChange: (id: string, start: string, end: string, allDay: boolean) => void;
    onRangeChange: (start: string, end: string) => void;
  }) => (
    <div>
      <button
        onClick={() => onRangeChange("2026-12-01T00:00:00.000Z", "2027-01-01T00:00:00.000Z")}
        type="button"
      >
        Cargar rango
      </button>
      <button
        onClick={() =>
          onEventChange(events[0]?.id ?? "", "2026-12-15T09:00", "2026-12-15T10:00", false)
        }
        type="button"
      >
        Mover evento
      </button>
      {events.map((event) => (
        <button key={event.id} onClick={() => onEventClick(event.id)} type="button">
          {event.title}
        </button>
      ))}
    </div>
  ),
}));

const personal: Calendar = {
  id: "c-personal",
  name: "Personal",
  color: "#4f46e5",
  visible: true,
  isDefault: true,
  sortOrder: 0,
};

const work: Calendar = {
  id: "c-work",
  name: "Trabajo",
  color: "#0ea5e9",
  visible: true,
  isDefault: false,
  sortOrder: 1,
};

const ready: Bootstrap = {
  needsOnboarding: false,
  calendars: [personal, work],
  settings: {
    timezone: "America/Mexico_City",
    weekStart: 1,
    timeFormat: "24h",
    theme: "dark",
    language: "es",
    defaultCalendarId: "c-personal",
    runInBackground: false,
  },
};

const onboarding: Bootstrap = {
  needsOnboarding: true,
  calendars: [],
  settings: {
    timezone: "UTC",
    weekStart: 1,
    timeFormat: "24h",
    theme: "dark",
    language: "es",
    defaultCalendarId: null,
    runInBackground: false,
  },
};

const series: CalendarEvent = {
  id: "e-series",
  occurrenceId: "2026-12-21T09:00:00",
  recurring: true,
  rrule: "FREQ=DAILY;COUNT=3",
  calendarId: "c-personal",
  title: "Serie",
  description: "",
  location: "",
  url: "",
  start: "2026-12-21T15:00:00Z",
  end: "2026-12-21T16:00:00Z",
  startLocal: "2026-12-21T09:00:00",
  endLocal: "2026-12-21T10:00:00",
  allDay: false,
  timezone: "America/Mexico_City",
  status: "confirmed",
  seriesCalendarId: "c-personal",
  seriesTimezone: "America/Mexico_City",
  seriesAllDay: false,
  seriesStartLocal: "2026-12-14T09:00:00",
  seriesEndLocal: "2026-12-14T10:00:00",
  seriesTitle: "Serie maestra",
  seriesDescription: "",
  seriesLocation: "",
  seriesUrl: "",
  seriesStatus: "confirmed",
};

const meeting: CalendarEvent = {
  id: "e-meeting",
  occurrenceId: "",
  recurring: false,
  rrule: null,
  calendarId: "c-personal",
  title: "Reunión",
  description: "Sala 1",
  location: "Oficina",
  url: "",
  start: "2026-12-14T16:00:00Z",
  end: "2026-12-14T17:00:00Z",
  startLocal: "2026-12-14T10:00:00",
  endLocal: "2026-12-14T11:00:00",
  allDay: false,
  timezone: "America/Mexico_City",
  status: "confirmed",
  seriesCalendarId: "c-personal",
  seriesTimezone: "America/Mexico_City",
  seriesAllDay: false,
  seriesStartLocal: "2026-12-14T10:00:00",
  seriesEndLocal: "2026-12-14T11:00:00",
  seriesTitle: "Reunión",
  seriesDescription: "Sala 1",
  seriesLocation: "Oficina",
  seriesUrl: "",
  seriesStatus: "confirmed",
};

const task: Task = {
  id: "t-renta",
  calendarId: "c-personal",
  title: "Pagar renta",
  description: "Casa",
  status: "pending",
  priority: 2,
  dueLocal: "2020-01-01",
  completedAt: null,
};

function renderApp() {
  const client = new QueryClient({
    defaultOptions: {
      queries: { retry: false, gcTime: 0 },
      mutations: { retry: false },
    },
  });

  return render(
    <QueryClientProvider client={client}>
      <App />
    </QueryClientProvider>,
  );
}

describe("App F1", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    api.bootstrap.mockResolvedValue(ready);
    api.completeOnboarding.mockResolvedValue(ready);
    api.createCalendar.mockImplementation((name: string, color: string) =>
      Promise.resolve({ ...personal, id: "nuevo", name, color, isDefault: false }),
    );
    api.updateCalendar.mockResolvedValue(personal);
    api.setCalendarVisible.mockResolvedValue(personal);
    api.deleteCalendar.mockResolvedValue(null);
    api.listEvents.mockResolvedValue([]);
    api.createEvent.mockImplementation((input: { title: string }) =>
      Promise.resolve({ ...meeting, title: input.title }),
    );
    api.updateEvent.mockImplementation((id: string, input: { title: string }) =>
      Promise.resolve({ ...meeting, id, title: input.title }),
    );
    api.deleteEvent.mockResolvedValue(null);
    api.listEventReminders.mockResolvedValue([]);
    api.setEventReminders.mockResolvedValue([]);
    api.snoozeAlarm.mockResolvedValue(null);
    api.dismissAlarm.mockResolvedValue(null);
    api.updateEventOccurrence.mockResolvedValue(series);
    api.deleteEventOccurrence.mockResolvedValue(null);
    api.listTasks.mockResolvedValue([]);
    api.createTask.mockImplementation((input: { title: string }) =>
      Promise.resolve({ ...task, title: input.title }),
    );
    api.updateTask.mockImplementation((id: string, input: { title: string }) =>
      Promise.resolve({ ...task, id, title: input.title }),
    );
    api.setTaskStatus.mockImplementation((id: string, status: string) =>
      Promise.resolve({
        ...task,
        id,
        status,
        completedAt: status === "completed" ? "2026-12-12T10:00:00Z" : null,
      }),
    );
    api.deleteTask.mockResolvedValue(null);
    api.search.mockResolvedValue({ events: [], tasks: [] });
    api.listBackups.mockResolvedValue([]);
    api.createBackup.mockResolvedValue({
      name: "tempora-1.db",
      createdAt: "2026-12-12T10:00:00Z",
      sizeBytes: 1024,
    });
    api.updateSettings.mockResolvedValue(ready.settings);
    api.autostartSupported.mockResolvedValue(true);
    api.autostartEnabled.mockResolvedValue(false);
    api.setAutostart.mockResolvedValue(true);
  });

  it("muestra el estado de carga", () => {
    api.bootstrap.mockReturnValue(new Promise(() => {}));

    renderApp();

    expect(screen.getByRole("status")).toHaveTextContent("Preparando Tempora…");
  });

  it("muestra un error si el núcleo no responde", async () => {
    api.bootstrap.mockRejectedValue({ code: "internal", message: "base bloqueada" });

    renderApp();

    expect(await screen.findByRole("alert")).toHaveTextContent("base bloqueada");
  });

  it("completa el onboarding y recarga el estado", async () => {
    api.bootstrap.mockResolvedValueOnce(onboarding).mockResolvedValue(ready);
    const user = userEvent.setup();

    renderApp();

    expect(await screen.findByRole("heading", { name: "Configura Tempora" })).toBeVisible();

    const timezone = screen.getByLabelText("Zona horaria");
    await user.clear(timezone);
    await user.type(timezone, "Europe/Madrid");
    await user.selectOptions(screen.getByLabelText("Primer día de la semana"), "0");
    await user.click(screen.getByRole("button", { name: "Empezar" }));

    await waitFor(() => {
      expect(api.completeOnboarding).toHaveBeenCalledWith("Europe/Madrid", 0);
    });
    expect(await screen.findByRole("button", { name: "Nuevo evento" })).toBeVisible();
  });

  it("guarda el idioma elegido en el onboarding", async () => {
    api.bootstrap.mockResolvedValueOnce(onboarding).mockResolvedValue(ready);
    const user = userEvent.setup();

    renderApp();

    const timezone = await screen.findByLabelText("Zona horaria");
    await user.clear(timezone);
    await user.type(timezone, "UTC");
    await user.selectOptions(screen.getByLabelText("Idioma"), "en");
    await user.click(screen.getByRole("button", { name: "Empezar" }));

    await waitFor(() => {
      expect(api.updateSettings).toHaveBeenCalledWith(
        "UTC",
        1,
        "24h",
        "dark",
        "en",
        "c-personal",
        false,
      );
    });
  });

  it("muestra el error del onboarding", async () => {
    api.bootstrap.mockResolvedValue(onboarding);
    api.completeOnboarding.mockRejectedValue({
      code: "invalid_input",
      message: "la zona horaria «Marte» no es válida",
    });
    const user = userEvent.setup();

    renderApp();

    await user.click(await screen.findByRole("button", { name: "Empezar" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("no es válida");
  });

  it("lista calendarios y guarda la visibilidad", async () => {
    const user = userEvent.setup();

    renderApp();

    expect(await screen.findByText("Personal")).toBeVisible();
    expect(screen.getByText("Trabajo")).toBeVisible();

    await user.click(screen.getByRole("checkbox", { name: "Mostrar Trabajo" }));

    await waitFor(() => {
      expect(api.setCalendarVisible).toHaveBeenCalledWith("c-work", false);
    });
  });

  it("crea un calendario desde la barra lateral", async () => {
    const user = userEvent.setup();

    renderApp();

    await user.click(await screen.findByRole("button", { name: "Nuevo calendario" }));
    expect(screen.getByLabelText("Nombre")).toHaveFocus();
    await user.type(screen.getByLabelText("Nombre"), "Estudio");
    await user.click(screen.getByRole("button", { name: "Crear calendario" }));

    await waitFor(() => {
      expect(api.createCalendar).toHaveBeenCalledWith("Estudio", "#4f46e5");
    });
  });

  it("cancela el formulario con Escape y devuelve el foco", async () => {
    const user = userEvent.setup();

    renderApp();

    await user.click(await screen.findByRole("button", { name: "Nuevo calendario" }));
    expect(screen.getByLabelText("Nombre")).toHaveFocus();
    await user.keyboard("{Escape}");

    expect(screen.queryByLabelText("Nombre")).not.toBeInTheDocument();
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Nuevo calendario" })).toHaveFocus();
    });
  });

  it("edita un calendario existente", async () => {
    const user = userEvent.setup();

    renderApp();

    await user.click(await screen.findByRole("button", { name: "Editar Trabajo" }));
    const name = screen.getByLabelText("Nombre");
    await user.clear(name);
    await user.type(name, "Trabajo remoto");
    await user.click(screen.getByRole("button", { name: "Guardar cambios" }));

    await waitFor(() => {
      expect(api.updateCalendar).toHaveBeenCalledWith("c-work", "Trabajo remoto", "#0ea5e9");
    });
  });

  it("carga eventos del rango y abre el editor", async () => {
    api.listEvents.mockResolvedValue([meeting]);
    const user = userEvent.setup();

    renderApp();

    await user.click(await screen.findByRole("button", { name: "Cargar rango" }));

    await waitFor(() => {
      expect(api.listEvents).toHaveBeenCalledWith(
        "2026-12-01T00:00:00.000Z",
        "2027-01-01T00:00:00.000Z",
        "America/Mexico_City",
      );
    });

    await user.click(await screen.findByRole("button", { name: "Reunión" }));
    expect(await screen.findByRole("dialog", { name: "Editar evento" })).toBeVisible();

    const title = screen.getByLabelText("Título");
    await user.clear(title);
    await user.type(title, "Reunión movida");
    await user.click(screen.getByRole("button", { name: "Guardar evento" }));

    await waitFor(() => {
      expect(api.updateEvent).toHaveBeenCalledWith(
        "e-meeting",
        expect.objectContaining({ title: "Reunión movida" }),
      );
    });
  });

  it("crea un evento y lo cierra al guardar", async () => {
    const user = userEvent.setup();

    renderApp();

    await user.click(await screen.findByRole("button", { name: "Nuevo evento" }));
    expect(screen.getByRole("dialog", { name: "Nuevo evento" })).toBeVisible();
    expect(screen.getByLabelText("Título")).toHaveFocus();

    await user.type(screen.getByLabelText("Título"), "Cita médica");
    await user.click(screen.getByRole("button", { name: "Guardar evento" }));

    await waitFor(() => {
      expect(api.createEvent).toHaveBeenCalledWith(
        expect.objectContaining({
          title: "Cita médica",
          calendarId: "c-personal",
          timezone: "America/Mexico_City",
          allDay: false,
        }),
      );
    });
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
  });

  it("mueve un evento desde la vista", async () => {
    api.listEvents.mockResolvedValue([meeting]);
    const user = userEvent.setup();

    renderApp();

    await user.click(await screen.findByRole("button", { name: "Cargar rango" }));
    await user.click(await screen.findByRole("button", { name: "Mover evento" }));

    await waitFor(() => {
      expect(api.updateEvent).toHaveBeenCalledWith(
        "e-meeting",
        expect.objectContaining({
          start: "2026-12-15T09:00",
          end: "2026-12-15T10:00",
        }),
      );
    });
  });

  it("elimina un evento con confirmación", async () => {
    api.listEvents.mockResolvedValue([meeting]);
    const user = userEvent.setup();

    renderApp();

    await user.click(await screen.findByRole("button", { name: "Cargar rango" }));
    await user.click(await screen.findByRole("button", { name: "Reunión" }));
    await user.click(screen.getByRole("button", { name: "Eliminar" }));
    await user.click(screen.getByRole("button", { name: "Sí" }));

    await waitFor(() => {
      expect(api.deleteEvent).toHaveBeenCalledWith("e-meeting");
    });
  });

  it("edita solo una instancia de una serie", async () => {
    api.listEvents.mockResolvedValue([series]);
    const user = userEvent.setup();

    renderApp();

    await user.click(await screen.findByRole("button", { name: "Cargar rango" }));
    await user.click(await screen.findByRole("button", { name: "Serie" }));

    const title = screen.getByLabelText("Título");
    await user.clear(title);
    await user.type(title, "Serie editada");
    await user.click(screen.getByRole("radio", { name: "Solo esta vez" }));
    await user.click(screen.getByRole("button", { name: "Guardar evento" }));

    await waitFor(() => {
      expect(api.updateEventOccurrence).toHaveBeenCalledWith(
        "e-series",
        "2026-12-21T09:00:00",
        expect.objectContaining({
          title: "Serie editada",
          rrule: "FREQ=DAILY;COUNT=3",
        }),
      );
    });
  });

  it("edita todas las ocurrencias usando el inicio de la serie", async () => {
    api.listEvents.mockResolvedValue([series]);
    const user = userEvent.setup();

    renderApp();

    await user.click(await screen.findByRole("button", { name: "Cargar rango" }));
    await user.click(await screen.findByRole("button", { name: "Serie" }));

    await user.click(screen.getByRole("radio", { name: "Todas las ocurrencias" }));
    const start = screen.getByLabelText("Inicio");
    expect(start).toHaveValue("2026-12-14T09:00");
    expect(screen.getByLabelText("Título")).toHaveValue("Serie maestra");

    const title = screen.getByLabelText("Título");
    await user.clear(title);
    await user.type(title, "Serie global");
    await user.click(screen.getByRole("button", { name: "Guardar evento" }));

    await waitFor(() => {
      expect(api.updateEvent).toHaveBeenCalledWith(
        "e-series",
        expect.objectContaining({
          title: "Serie global",
          start: "2026-12-14T09:00",
          end: "2026-12-14T10:00",
          rrule: "FREQ=DAILY;COUNT=3",
        }),
      );
    });
  });

  it("elimina solo una instancia de una serie", async () => {
    api.listEvents.mockResolvedValue([series]);
    const user = userEvent.setup();

    renderApp();

    await user.click(await screen.findByRole("button", { name: "Cargar rango" }));
    await user.click(await screen.findByRole("button", { name: "Serie" }));
    await user.click(screen.getByRole("radio", { name: "Solo esta vez" }));
    await user.click(screen.getByRole("button", { name: "Eliminar" }));
    await user.click(screen.getByRole("button", { name: "Sí" }));

    await waitFor(() => {
      expect(api.deleteEventOccurrence).toHaveBeenCalledWith("e-series", "2026-12-21T09:00:00");
    });
  });

  it("abre el editor con el atajo N", async () => {
    const user = userEvent.setup();

    renderApp();

    await screen.findByRole("button", { name: "Nuevo evento" });
    await user.keyboard("n");

    expect(await screen.findByRole("dialog", { name: "Nuevo evento" })).toBeVisible();
  });

  it("muestra tareas pendientes en el panel y en el calendario", async () => {
    api.listTasks.mockResolvedValue([task]);

    renderApp();

    expect(await screen.findByRole("button", { name: "Pagar renta" })).toBeVisible();
    expect(screen.getByText("☐ Pagar renta")).toBeVisible();
    expect(screen.getByText("Atrasada · 2020-01-01")).toBeVisible();
  });

  it("oculta las tareas de calendarios no visibles", async () => {
    api.bootstrap.mockResolvedValue({
      ...ready,
      calendars: [personal, { ...work, visible: false }],
    });
    api.listTasks.mockResolvedValue([{ ...task, calendarId: "c-work" }]);

    renderApp();

    await waitFor(() => {
      expect(api.listTasks).toHaveBeenCalled();
    });
    expect(screen.queryByRole("button", { name: "Pagar renta" })).not.toBeInTheDocument();
    expect(screen.queryByText("☐ Pagar renta")).not.toBeInTheDocument();
  });

  it("completa una tarea desde el panel", async () => {
    api.listTasks.mockResolvedValue([task]);
    const user = userEvent.setup();

    renderApp();

    await user.click(await screen.findByRole("checkbox", { name: "Completar Pagar renta" }));

    await waitFor(() => {
      expect(api.setTaskStatus).toHaveBeenCalledWith("t-renta", "completed");
    });
  });

  it("crea una tarea desde el panel", async () => {
    const user = userEvent.setup();

    renderApp();

    await user.click(await screen.findByRole("button", { name: "Nueva tarea" }));
    expect(screen.getByRole("dialog", { name: "Nueva tarea" })).toBeVisible();
    expect(screen.getByLabelText("Título")).toHaveFocus();
    await user.type(screen.getByLabelText("Título"), "Pagar agua");
    await user.selectOptions(screen.getByLabelText("Prioridad"), "3");
    await user.click(screen.getByRole("button", { name: "Guardar tarea" }));

    await waitFor(() => {
      expect(api.createTask).toHaveBeenCalledWith(
        expect.objectContaining({
          calendarId: "c-personal",
          title: "Pagar agua",
          priority: 3,
          status: "pending",
          dueLocal: null,
        }),
      );
    });
  });

  it("edita una tarea desde el panel", async () => {
    api.listTasks.mockResolvedValue([task]);
    const user = userEvent.setup();

    renderApp();

    await user.click(await screen.findByRole("button", { name: "Pagar renta" }));
    expect(screen.getByRole("dialog", { name: "Editar tarea" })).toBeVisible();
    const title = screen.getByLabelText("Título");
    await user.clear(title);
    await user.type(title, "Pagar luz");
    await user.click(screen.getByRole("button", { name: "Guardar tarea" }));

    await waitFor(() => {
      expect(api.updateTask).toHaveBeenCalledWith(
        "t-renta",
        expect.objectContaining({ title: "Pagar luz" }),
      );
    });
  });

  it("busca sin acentos y abre el evento encontrado", async () => {
    api.search.mockResolvedValue({ events: [meeting], tasks: [] });
    const user = userEvent.setup();

    renderApp();

    await screen.findByRole("button", { name: "Nuevo evento" });
    await user.type(screen.getByLabelText("Buscar"), "reunion");

    await waitFor(
      () => {
        expect(api.search).toHaveBeenCalledWith("reunion", null, null, null, "America/Mexico_City");
      },
      { timeout: 3000 },
    );

    await user.click(await screen.findByRole("button", { name: /Reunión/ }));
    expect(await screen.findByRole("dialog", { name: "Editar evento" })).toBeVisible();
  });

  it("abre una tarea desde los resultados de búsqueda", async () => {
    api.search.mockResolvedValue({ events: [], tasks: [task] });
    const user = userEvent.setup();

    renderApp();

    await screen.findByRole("button", { name: "Nuevo evento" });
    await user.type(screen.getByLabelText("Buscar"), "renta");

    const result = await screen.findByRole("button", { name: /Pagar renta/ });
    await user.click(result);

    expect(await screen.findByRole("dialog", { name: "Editar tarea" })).toBeVisible();
  });

  it("enfoca la búsqueda con Ctrl+K", async () => {
    const user = userEvent.setup();

    renderApp();

    await screen.findByRole("button", { name: "Nuevo evento" });
    await user.keyboard("{Control>}k{/Control}");

    expect(screen.getByLabelText("Buscar")).toHaveFocus();
  });

  it("muestra la interfaz en inglés cuando está configurado", async () => {
    api.bootstrap.mockResolvedValue({
      ...ready,
      settings: { ...ready.settings, language: "en" },
    });
    renderApp();

    expect(await screen.findByRole("button", { name: "New event" })).toBeVisible();
    expect(screen.getByRole("heading", { name: "Calendars" })).toBeVisible();
    expect(screen.getByRole("button", { name: "Settings" })).toBeVisible();
    expect(screen.getByRole("heading", { name: /Tasks/ })).toBeVisible();
  });

  it("abre ajustes, guarda formato e idioma", async () => {
    const user = userEvent.setup();
    renderApp();

    await user.click(await screen.findByRole("button", { name: "Ajustes" }));
    expect(screen.getByRole("dialog", { name: "Ajustes" })).toBeVisible();
    await user.selectOptions(screen.getByLabelText("Formato de hora"), "12h");
    await user.selectOptions(screen.getByLabelText("Idioma"), "en");
    await user.click(screen.getByRole("button", { name: "Guardar ajustes" }));

    await waitFor(() => {
      expect(api.updateSettings).toHaveBeenCalledWith(
        "America/Mexico_City",
        1,
        "12h",
        "dark",
        "en",
        "c-personal",
        false,
      );
    });
  });

  it("lista y crea copias de seguridad desde ajustes", async () => {
    api.listBackups.mockResolvedValue([
      { name: "tempora-1.db", createdAt: "2026-12-12T10:00:00Z", sizeBytes: 1024 },
    ]);
    const user = userEvent.setup();
    renderApp();

    await user.click(await screen.findByRole("button", { name: "Ajustes" }));
    expect(await screen.findByText(/1.0 KB/)).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Crear copia" }));

    await waitFor(() => {
      expect(api.createBackup).toHaveBeenCalled();
    });
  });

  it("pide confirmación antes de eliminar y muestra el error del último calendario", async () => {
    api.bootstrap.mockResolvedValue({ ...ready, calendars: [personal] });
    api.deleteCalendar.mockRejectedValue({
      code: "conflict",
      message: "no se puede eliminar el último calendario",
    });
    const user = userEvent.setup();

    renderApp();

    await user.click(await screen.findByRole("button", { name: "Eliminar Personal" }));
    expect(screen.getByRole("button", { name: "Sí" })).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Sí" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "no se puede eliminar el último calendario",
    );
  });
});
