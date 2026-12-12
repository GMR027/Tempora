import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import App from "./App";

const { appInfo } = vi.hoisted(() => ({ appInfo: vi.fn() }));

vi.mock("./bindings", () => ({
  commands: { appInfo },
}));

vi.mock("./spikes/CalendarSpike", () => ({
  default: ({ onClose }: { onClose: () => void }) => (
    <button onClick={onClose} type="button">
      spike falso
    </button>
  ),
}));

describe("App", () => {
  beforeEach(() => {
    appInfo.mockReset();
  });

  it("muestra la versión y la ruta de la base de datos", async () => {
    appInfo.mockResolvedValue({
      name: "Tempora",
      version: "0.1.0",
      dbReady: true,
      schemaVersion: 1,
    });

    render(<App />);

    expect(await screen.findByText("0.1.0")).toBeInTheDocument();
    expect(await screen.findByText("Lista (esquema 1)")).toBeInTheDocument();
  });

  it("muestra un error legible si el núcleo falla", async () => {
    appInfo.mockRejectedValue(new Error("núcleo no disponible"));

    render(<App />);

    expect(await screen.findByRole("alert")).toHaveTextContent("núcleo no disponible");
  });

  it("muestra el estado de carga mientras responde el núcleo", () => {
    appInfo.mockReturnValue(new Promise(() => {}));

    render(<App />);

    expect(screen.getByText("Consultando el núcleo…")).toBeInTheDocument();
  });

  it("abre y cierra el spike de calendario", async () => {
    appInfo.mockResolvedValue({
      name: "Tempora",
      version: "0.1.0",
      dbReady: true,
      schemaVersion: 1,
    });
    const user = userEvent.setup();

    render(<App />);

    await user.click(screen.getByRole("button", { name: /spike de calendario/i }));
    expect(screen.getByRole("button", { name: "spike falso" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "spike falso" }));
    expect(screen.getByRole("button", { name: /spike de calendario/i })).toBeInTheDocument();
  });
});
