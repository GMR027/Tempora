import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import type { Calendar, Task_Serialize as Task } from "../bindings";
import TaskEditor from "./TaskEditor";

const calendars: Calendar[] = [
  {
    id: "c-personal",
    name: "Personal",
    color: "#4f46e5",
    visible: true,
    isDefault: true,
    sortOrder: 0,
  },
];

const task: Task = {
  id: "t-1",
  calendarId: "c-personal",
  title: "Pagar renta",
  description: "Casa",
  status: "pending",
  priority: 2,
  dueLocal: "2026-12-20",
  completedAt: null,
};

function renderEditor(
  mode: "create" | "edit",
  overrides: Partial<React.ComponentProps<typeof TaskEditor>> = {},
) {
  const onClose = vi.fn();
  const onSave = vi.fn().mockResolvedValue(null);
  render(
    <TaskEditor
      calendars={calendars}
      defaultCalendarId="c-personal"
      mode={mode}
      onClose={onClose}
      onSave={onSave}
      task={mode === "edit" ? task : undefined}
      {...overrides}
    />,
  );
  return { onClose, onSave };
}

describe("TaskEditor", () => {
  it("crea una tarea con vencimiento, prioridad y estado", async () => {
    const user = userEvent.setup();
    const { onClose, onSave } = renderEditor("create");

    expect(screen.getByRole("dialog", { name: "Nueva tarea" })).toBeVisible();
    await user.type(screen.getByLabelText("Título"), "Pagar agua");
    fireEvent.change(screen.getByLabelText("Vencimiento"), {
      target: { value: "2026-12-22" },
    });
    await user.selectOptions(screen.getByLabelText("Prioridad"), "3");
    await user.selectOptions(screen.getByLabelText("Estado"), "completed");
    await user.type(screen.getByLabelText("Descripción"), "Servicio");
    await user.click(screen.getByRole("button", { name: "Guardar tarea" }));

    await waitFor(() => {
      expect(onSave).toHaveBeenCalledWith({
        calendarId: "c-personal",
        title: "Pagar agua",
        description: "Servicio",
        status: "completed",
        priority: 3,
        dueLocal: "2026-12-22",
      });
    });
    expect(onClose).toHaveBeenCalled();
  });

  it("edita una tarea existente", async () => {
    const user = userEvent.setup();
    const { onSave } = renderEditor("edit");

    expect(screen.getByLabelText("Título")).toHaveValue("Pagar renta");
    expect(screen.getByLabelText("Vencimiento")).toHaveValue("2026-12-20");
    expect(screen.getByLabelText("Prioridad")).toHaveValue("2");

    const title = screen.getByLabelText("Título");
    await user.clear(title);
    await user.type(title, "Pagar luz");
    await user.click(screen.getByRole("button", { name: "Guardar tarea" }));

    await waitFor(() => {
      expect(onSave).toHaveBeenCalledWith(
        expect.objectContaining({ title: "Pagar luz", dueLocal: "2026-12-20" }),
      );
    });
  });

  it("elimina con confirmación", async () => {
    const user = userEvent.setup();
    const onDelete = vi.fn().mockResolvedValue(null);
    const { onClose } = renderEditor("edit", { onDelete });

    await user.click(screen.getByRole("button", { name: "Eliminar" }));
    await user.click(screen.getByRole("button", { name: "Sí" }));

    await waitFor(() => {
      expect(onDelete).toHaveBeenCalled();
    });
    expect(onClose).toHaveBeenCalled();
  });

  it("muestra el error al guardar y no cierra", async () => {
    const user = userEvent.setup();
    const onSave = vi.fn().mockRejectedValue({ message: "la tarea falló" });
    const { onClose } = renderEditor("create", { onSave });

    await user.type(screen.getByLabelText("Título"), "Pagar agua");
    await user.click(screen.getByRole("button", { name: "Guardar tarea" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("la tarea falló");
    expect(onClose).not.toHaveBeenCalled();
  });

  it("se cierra con Escape y con Cancelar", async () => {
    const user = userEvent.setup();
    const { onClose } = renderEditor("create");

    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(onClose).toHaveBeenCalledTimes(2);
  });
});
