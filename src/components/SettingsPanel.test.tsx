import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { Bootstrap } from "../bindings";
import { I18nProvider } from "../lib/i18n";
import SettingsPanel from "./SettingsPanel";

const dialog = vi.hoisted(() => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => dialog);

const api = vi.hoisted(() => ({
  updateSettings: vi.fn(),
  listBackups: vi.fn(),
  createBackup: vi.fn(),
  restoreBackup: vi.fn(),
  importIcsContent: vi.fn(),
  exportIcsContent: vi.fn(),
  importIcsFile: vi.fn(),
  exportIcsFile: vi.fn(),
  autostartSupported: vi.fn(),
  autostartEnabled: vi.fn(),
  setAutostart: vi.fn(),
}));
vi.mock("../bindings", () => ({ commands: api }));

const bootstrap: Bootstrap = {
  needsOnboarding: false,
  calendars: [
    {
      id: "c-personal",
      name: "Personal",
      color: "#4f46e5",
      visible: true,
      isDefault: true,
      sortOrder: 0,
    },
  ],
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

function renderPanel(onClose = vi.fn(), language: "es" | "en" = "es") {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, gcTime: 0 } },
  });
  render(
    <QueryClientProvider client={client}>
      <I18nProvider language={language}>
        <SettingsPanel bootstrap={bootstrap} onClose={onClose} />
      </I18nProvider>
    </QueryClientProvider>,
  );
  return { onClose };
}

describe("SettingsPanel", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    api.listBackups.mockResolvedValue([]);
    api.updateSettings.mockResolvedValue(bootstrap.settings);
    api.createBackup.mockResolvedValue({
      name: "tempora-1.db",
      createdAt: "2026-12-12T10:00:00Z",
      sizeBytes: 4096,
    });
    api.importIcsContent.mockResolvedValue({
      eventsCreated: 1,
      eventsUpdated: 0,
      tasksCreated: 2,
      tasksUpdated: 0,
      skipped: 0,
      errors: [],
    });
    api.importIcsFile.mockResolvedValue({
      eventsCreated: 1,
      eventsUpdated: 0,
      tasksCreated: 2,
      tasksUpdated: 0,
      skipped: 0,
      errors: [],
    });
    api.exportIcsContent.mockResolvedValue("BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n");
    api.exportIcsFile.mockResolvedValue(null);
    api.autostartSupported.mockResolvedValue(true);
    api.autostartEnabled.mockResolvedValue(false);
    api.setAutostart.mockResolvedValue(true);
    dialog.open.mockResolvedValue("/tmp/entrada.ics");
    dialog.save.mockResolvedValue("/tmp/salida.ics");
  });

  it("guarda el segundo plano y activa el autostart", async () => {
    api.autostartEnabled.mockResolvedValueOnce(false).mockResolvedValue(true);
    const user = userEvent.setup();
    renderPanel();

    await user.click(
      screen.getByRole("checkbox", {
        name: "Cerrar la ventana y seguir en segundo plano",
      }),
    );
    await user.click(screen.getByRole("checkbox", { name: "Iniciar Tempora con el sistema" }));
    await waitFor(() => expect(api.setAutostart).toHaveBeenCalledWith(true));

    await user.click(screen.getByRole("button", { name: "Guardar ajustes" }));

    await waitFor(() => {
      expect(api.updateSettings).toHaveBeenCalledWith(
        "America/Mexico_City",
        1,
        "24h",
        "dark",
        "es",
        "c-personal",
        true,
      );
    });
  });

  it("oculta el autostart cuando la plataforma no lo soporta", async () => {
    api.autostartSupported.mockResolvedValue(false);
    renderPanel();

    await waitFor(() => expect(api.autostartSupported).toHaveBeenCalled());
    await waitFor(() =>
      expect(
        screen.queryByRole("checkbox", { name: "Iniciar Tempora con el sistema" }),
      ).not.toBeInTheDocument(),
    );
  });

  it("exporta el calendario seleccionado a un archivo", async () => {
    const user = userEvent.setup();
    renderPanel();

    await user.click(screen.getByRole("button", { name: "Exportar ICS" }));

    await waitFor(() => {
      expect(api.exportIcsContent).toHaveBeenCalledWith("c-personal", "America/Mexico_City");
      expect(api.exportIcsFile).toHaveBeenCalledWith(
        "/tmp/salida.ics",
        "c-personal",
        "America/Mexico_City",
      );
    });
    expect(await screen.findByText("Exportación completada")).toBeVisible();
  });

  it("importa un archivo y muestra el reporte", async () => {
    const user = userEvent.setup();
    renderPanel();
    const file = new File(["contenido"], "entrada.ics", { type: "text/calendar" });

    await user.upload(screen.getByLabelText("Archivo ICS"), file);

    await waitFor(() => {
      expect(api.importIcsContent).toHaveBeenCalledWith(
        "contenido",
        "c-personal",
        "America/Mexico_City",
      );
    });
    expect(await screen.findByText("Importación completada")).toBeVisible();
    expect(
      screen.getByText(
        /1 eventos nuevos · 0 eventos actualizados · 2 tareas nuevas · 0 tareas actualizadas · 0 omitidos/,
      ),
    ).toBeVisible();
  });

  it("confirma y restaura una copia", async () => {
    api.listBackups.mockResolvedValue([
      { name: "tempora-1.db", createdAt: "2026-12-12T10:00:00Z", sizeBytes: 4096 },
    ]);
    api.restoreBackup.mockResolvedValue(bootstrap);
    const user = userEvent.setup();
    renderPanel();

    expect(await screen.findByText(/4.0 KB/)).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Restaurar" }));
    await user.click(screen.getByRole("button", { name: "Sí" }));

    await waitFor(() => {
      expect(api.restoreBackup).toHaveBeenCalledWith("tempora-1.db");
    });
  });

  it("se muestra en inglés", async () => {
    renderPanel(vi.fn(), "en");

    expect(await screen.findByRole("heading", { name: "Settings" })).toBeVisible();
    expect(screen.getByRole("button", { name: "Save settings" })).toBeVisible();
    expect(screen.getByRole("heading", { name: "Backups" })).toBeVisible();
  });

  it("cierra con el botón Cerrar", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    renderPanel(onClose);

    await user.click(screen.getByRole("button", { name: "Cerrar" }));
    expect(onClose).toHaveBeenCalled();
  });
});
