import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import type { Calendar, Task_Serialize as Task } from "../bindings";
import TaskPanel from "./TaskPanel";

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

const pending: Task = {
  id: "t-1",
  calendarId: "c-personal",
  title: "Pagar renta",
  description: "",
  status: "pending",
  priority: 2,
  dueLocal: "2020-01-01",
  completedAt: null,
};

const completed: Task = {
  ...pending,
  id: "t-2",
  title: "Tarea hecha",
  status: "completed",
  completedAt: "2026-12-12T10:00:00Z",
};

const cancelled: Task = {
  ...pending,
  id: "t-3",
  title: "Tarea cancelada",
  status: "cancelled",
  completedAt: null,
};

function setup(tasks: Task[] = [pending]) {
  const onCreate = vi.fn();
  const onEdit = vi.fn();
  const onToggle = vi.fn();
  render(
    <TaskPanel
      calendars={calendars}
      onCreate={onCreate}
      onEdit={onEdit}
      onToggle={onToggle}
      tasks={tasks}
      timezone="America/Mexico_City"
    />,
  );
  return { onCreate, onEdit, onToggle };
}

describe("TaskPanel", () => {
  it("lista pendientes con vencimiento atrasado y prioridad", () => {
    setup();

    expect(screen.getByRole("heading", { name: /Tareas/ })).toHaveTextContent("(1)");
    expect(screen.getByRole("button", { name: "Pagar renta" })).toBeVisible();
    expect(screen.getByText("Atrasada · 2020-01-01")).toBeVisible();
    expect(screen.getByText("Prioridad Media")).toBeVisible();
    expect(screen.queryByRole("button", { name: "Tarea hecha" })).not.toBeInTheDocument();
  });

  it("completa y reabre desde la casilla", async () => {
    const user = userEvent.setup();
    const { onToggle } = setup();

    await user.click(screen.getByRole("checkbox", { name: "Completar Pagar renta" }));
    expect(onToggle).toHaveBeenCalledWith(pending);
  });

  it("muestra terminadas al activar el filtro", async () => {
    const user = userEvent.setup();
    const { onEdit } = setup([pending, completed, cancelled]);

    await user.click(screen.getByRole("checkbox", { name: "Mostrar terminadas" }));

    expect(screen.getByRole("button", { name: "Tarea hecha" })).toBeVisible();
    expect(screen.getByRole("checkbox", { name: "Reabrir Tarea hecha" })).toBeChecked();
    expect(
      screen.getByRole("checkbox", { name: "Tarea cancelada: Tarea cancelada" }),
    ).toBeDisabled();
    expect(screen.getByText("Cancelada")).toBeVisible();

    await user.click(screen.getByRole("button", { name: "Pagar renta" }));
    expect(onEdit).toHaveBeenCalledWith(pending);
  });

  it("abre el editor y muestra el estado vacío", async () => {
    const user = userEvent.setup();
    const { onCreate } = setup([]);

    expect(screen.getByText("No hay tareas pendientes.")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Nueva tarea" }));
    expect(onCreate).toHaveBeenCalled();
  });

  it("muestra el error y reintenta", async () => {
    const user = userEvent.setup();
    const onRetry = vi.fn();
    render(
      <TaskPanel
        calendars={calendars}
        error="base bloqueada"
        onCreate={vi.fn()}
        onEdit={vi.fn()}
        onRetry={onRetry}
        onToggle={vi.fn()}
        tasks={[]}
        timezone="America/Mexico_City"
      />,
    );

    expect(screen.getByRole("alert")).toHaveTextContent("base bloqueada");
    await user.click(screen.getByRole("button", { name: "Reintentar" }));
    expect(onRetry).toHaveBeenCalled();
  });
});
