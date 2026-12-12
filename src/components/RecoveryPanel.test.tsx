import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { I18nProvider } from "../lib/i18n";
import RecoveryPanel from "./RecoveryPanel";

const api = vi.hoisted(() => ({
  listBackups: vi.fn(),
  restoreBackup: vi.fn(),
}));
vi.mock("../bindings", () => ({ commands: api }));

function renderPanel() {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, gcTime: 0 } },
  });
  const onRestored = vi.fn();
  render(
    <QueryClientProvider client={client}>
      <I18nProvider language="es">
        <RecoveryPanel onRestored={onRestored} />
      </I18nProvider>
    </QueryClientProvider>,
  );
  return { onRestored };
}

describe("RecoveryPanel", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    api.listBackups.mockResolvedValue([
      { name: "tempora-1.db", createdAt: "2026-12-12T10:00:00Z", sizeBytes: 4096 },
    ]);
    api.restoreBackup.mockResolvedValue({});
  });

  it("lista backups y restaura con confirmación", async () => {
    const user = userEvent.setup();
    const { onRestored } = renderPanel();

    expect(await screen.findByText(/2026-12-12 10:00:00/)).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Restaurar" }));
    await user.click(screen.getByRole("button", { name: "Sí" }));

    await waitFor(() => {
      expect(api.restoreBackup).toHaveBeenCalledWith("tempora-1.db");
    });
    expect(onRestored).toHaveBeenCalled();
  });

  it("muestra el estado sin copias", async () => {
    api.listBackups.mockResolvedValue([]);
    renderPanel();

    expect(await screen.findByText("No hay copias disponibles.")).toBeVisible();
  });
});
