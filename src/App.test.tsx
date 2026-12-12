import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import App from "./App";
import type { Bootstrap, Calendar } from "./bindings";

const api = vi.hoisted(() => ({
  bootstrap: vi.fn(),
  completeOnboarding: vi.fn(),
  createCalendar: vi.fn(),
  updateCalendar: vi.fn(),
  setCalendarVisible: vi.fn(),
  deleteCalendar: vi.fn(),
  updateSettings: vi.fn(),
}));

vi.mock("./bindings", () => ({ commands: api }));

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
  settings: { timezone: "America/Mexico_City", weekStart: 1 },
};

const onboarding: Bootstrap = {
  needsOnboarding: true,
  calendars: [],
  settings: { timezone: "UTC", weekStart: 1 },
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
    expect(await screen.findByText("Tu calendario está listo")).toBeVisible();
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
