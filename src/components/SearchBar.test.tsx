import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createRef } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type {
  Calendar,
  Event_Serialize as CalendarEvent,
  Task_Serialize as Task,
} from "../bindings";
import SearchBar from "./SearchBar";

const searchMock = vi.hoisted(() => vi.fn());

vi.mock("../bindings", () => ({ commands: { search: searchMock } }));

const calendars: Calendar[] = [
  {
    id: "c-personal",
    name: "Personal",
    color: "#4f46e5",
    visible: true,
    isDefault: true,
    sortOrder: 0,
  },
  {
    id: "c-work",
    name: "Trabajo",
    color: "#0ea5e9",
    visible: true,
    isDefault: false,
    sortOrder: 1,
  },
];

const event: CalendarEvent = {
  id: "e-1",
  occurrenceId: "",
  recurring: false,
  rrule: null,
  calendarId: "c-personal",
  title: "Reunión",
  description: "Sala 1",
  location: "",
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
  seriesLocation: "",
  seriesUrl: "",
  seriesStatus: "confirmed",
};

const task: Task = {
  id: "t-1",
  calendarId: "c-personal",
  title: "Pagar renta",
  description: "",
  status: "pending",
  priority: 2,
  dueLocal: "2026-12-20",
  completedAt: null,
};

function renderBar() {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, gcTime: 0 } },
  });
  const onOpenEvent = vi.fn();
  const onOpenTask = vi.fn();
  render(
    <QueryClientProvider client={client}>
      <SearchBar
        calendars={calendars}
        inputRef={createRef<HTMLInputElement>()}
        onOpenEvent={onOpenEvent}
        onOpenTask={onOpenTask}
        timezone="America/Mexico_City"
      />
    </QueryClientProvider>,
  );
  return { onOpenEvent, onOpenTask };
}

describe("SearchBar", () => {
  beforeEach(() => {
    searchMock.mockReset();
    searchMock.mockResolvedValue({ events: [], tasks: [] });
  });

  it("busca tras el debounce y agrupa resultados", async () => {
    searchMock.mockResolvedValue({ events: [event], tasks: [task] });
    const user = userEvent.setup();
    const { onOpenEvent, onOpenTask } = renderBar();

    await user.type(screen.getByLabelText("Buscar"), "reunion");
    await waitFor(
      () => {
        expect(searchMock).toHaveBeenCalledWith("reunion", null, null, null, "America/Mexico_City");
      },
      { timeout: 3000 },
    );

    expect(await screen.findByRole("heading", { name: "Eventos" })).toBeVisible();
    expect(screen.getByRole("heading", { name: "Tareas" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: /Reunión/ }));
    expect(onOpenEvent).toHaveBeenCalledWith(event);

    // El panel se cierra al abrir un resultado; al reenfocar se conserva la búsqueda.
    await user.click(screen.getByLabelText("Buscar"));
    await user.click(await screen.findByRole("button", { name: /Pagar renta/ }));
    expect(onOpenTask).toHaveBeenCalledWith(task);
  });

  it("muestra la hora del resultado en la zona del usuario", async () => {
    searchMock.mockResolvedValue({
      events: [{ ...event, timezone: "UTC", startLocal: "2026-12-14T16:00:00" }],
      tasks: [],
    });
    const user = userEvent.setup();
    renderBar();

    await user.type(screen.getByLabelText("Buscar"), "reunion");

    expect(await screen.findByText(/2026-12-14 10:00/)).toBeVisible();
  });

  it("filtra por calendario y rango de fechas", async () => {
    const user = userEvent.setup();
    renderBar();

    await user.click(screen.getByLabelText("Buscar"));
    await user.selectOptions(screen.getByLabelText("Filtrar por calendario"), "c-work");
    await waitFor(
      () => {
        expect(searchMock).toHaveBeenCalledWith("", "c-work", null, null, "America/Mexico_City");
      },
      { timeout: 3000 },
    );

    fireEvent.change(screen.getByLabelText("Desde"), {
      target: { value: "2026-12-01" },
    });
    fireEvent.change(screen.getByLabelText("Hasta"), {
      target: { value: "2026-12-31" },
    });

    await waitFor(
      () => {
        expect(searchMock).toHaveBeenCalledWith(
          "",
          "c-work",
          "2026-12-01",
          "2026-12-31",
          "America/Mexico_City",
        );
      },
      { timeout: 3000 },
    );
  });

  it("muestra el estado vacío", async () => {
    const user = userEvent.setup();
    renderBar();

    await user.type(screen.getByLabelText("Buscar"), "nada");

    expect(await screen.findByText("Sin resultados.")).toBeVisible();
  });

  it("muestra el error de búsqueda", async () => {
    searchMock.mockRejectedValue({ message: "índice roto" });
    const user = userEvent.setup();
    renderBar();

    await user.type(screen.getByLabelText("Buscar"), "fallo");

    expect(await screen.findByRole("alert")).toHaveTextContent("índice roto");
  });

  it("se cierra con Escape", async () => {
    const user = userEvent.setup();
    renderBar();

    await user.click(screen.getByLabelText("Buscar"));
    expect(screen.getByLabelText("Panel de búsqueda")).toBeVisible();
    await user.keyboard("{Escape}");
    expect(screen.queryByLabelText("Panel de búsqueda")).not.toBeInTheDocument();
  });

  it("avisa si el rango de fechas está incompleto", async () => {
    const user = userEvent.setup();
    renderBar();

    await user.click(screen.getByLabelText("Buscar"));
    fireEvent.change(screen.getByLabelText("Desde"), {
      target: { value: "2026-12-01" },
    });

    expect(screen.getByText("Completa «Desde» y «Hasta» para filtrar.")).toBeVisible();
  });
});
