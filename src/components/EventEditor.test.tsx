import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import type { Calendar, Event_Serialize as Event } from "../bindings";
import EventEditor from "./EventEditor";

const personal: Calendar = {
  id: "c-personal",
  name: "Personal",
  color: "#4f46e5",
  visible: true,
  isDefault: true,
  sortOrder: 0,
};

const event: Event = {
  id: "e-1",
  occurrenceId: "",
  recurring: false,
  rrule: null,
  calendarId: "c-personal",
  title: "Reunión",
  description: "",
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
  seriesStartLocal: "2026-12-14T09:00:00",
  seriesEndLocal: "2026-12-14T10:00:00",
  seriesTitle: "Reunión",
  seriesDescription: "",
  seriesLocation: "",
  seriesUrl: "",
  seriesStatus: "confirmed",
};

function renderCreate(onSave = vi.fn().mockResolvedValue(undefined)) {
  const onClose = vi.fn();
  render(
    <EventEditor
      calendars={[personal]}
      defaultAllDay={false}
      defaultEnd="2026-12-14T11:00"
      defaultStart="2026-12-14T10:00"
      defaultTimezone="UTC"
      mode="create"
      onClose={onClose}
      onSave={onSave}
    />,
  );
  return { onSave, onClose };
}

describe("EventEditor", () => {
  it("guarda un evento con los campos del formulario", async () => {
    const { onSave, onClose } = renderCreate();
    const user = userEvent.setup();

    await user.type(screen.getByLabelText("Título"), "Cita médica");
    await user.type(screen.getByLabelText("Ubicación"), "Clínica");
    await user.click(screen.getByRole("button", { name: "Guardar evento" }));

    await waitFor(() => {
      expect(onSave).toHaveBeenCalledWith(
        {
          calendarId: "c-personal",
          title: "Cita médica",
          description: "",
          location: "Clínica",
          url: "",
          start: "2026-12-14T10:00",
          end: "2026-12-14T11:00",
          allDay: false,
          timezone: "UTC",
          status: "confirmed",
          rrule: null,
        },
        "all",
        [],
      );
    });
    expect(onClose).toHaveBeenCalled();
  });

  it("convierte a todo el día y ajusta las fechas", async () => {
    const { onSave } = renderCreate();
    const user = userEvent.setup();

    await user.click(screen.getByRole("checkbox", { name: "Todo el día" }));
    expect(screen.getByLabelText("Inicio")).toHaveValue("2026-12-14");
    expect(screen.getByLabelText("Fin")).toHaveValue("2026-12-15");

    await user.type(screen.getByLabelText("Título"), "Puente");
    await user.click(screen.getByRole("button", { name: "Guardar evento" }));

    await waitFor(() => {
      expect(onSave).toHaveBeenCalledWith(
        expect.objectContaining({ allDay: true, start: "2026-12-14", end: "2026-12-15" }),
        "all",
        [],
      );
    });
  });

  it("convierte un preset de recurrencia en RRULE", async () => {
    const { onSave } = renderCreate();
    const user = userEvent.setup();

    await user.type(screen.getByLabelText("Título"), "Semanal");
    await user.selectOptions(screen.getByLabelText("Recurrencia"), "WEEKLY");
    await user.click(screen.getByRole("button", { name: "Guardar evento" }));

    await waitFor(() => {
      expect(onSave).toHaveBeenCalledWith(
        expect.objectContaining({ rrule: "FREQ=WEEKLY" }),
        "all",
        [],
      );
    });
  });

  it("bloquea los recordatorios al editar una sola ocurrencia", async () => {
    const onSave = vi.fn().mockResolvedValue(undefined);
    const user = userEvent.setup();
    const recurring = {
      ...event,
      recurring: true,
      occurrenceId: "2026-12-14T10:00:00",
      rrule: "FREQ=DAILY;COUNT=3",
    };

    render(
      <EventEditor
        calendars={[personal]}
        defaultAllDay={false}
        defaultEnd=""
        defaultStart=""
        defaultTimezone="UTC"
        event={recurring}
        mode="edit"
        onClose={vi.fn()}
        onSave={onSave}
      />,
    );

    const reminder = screen.getByRole("checkbox", { name: "Al empezar" });
    expect(reminder).toBeDisabled();
    expect(screen.getByText("Los recordatorios se aplican a toda la serie.")).toBeVisible();

    await user.click(screen.getByRole("radio", { name: "Todas las ocurrencias" }));
    expect(reminder).toBeEnabled();
  });

  it("envía los recordatorios seleccionados", async () => {
    const { onSave } = renderCreate();
    const user = userEvent.setup();

    await user.type(screen.getByLabelText("Título"), "Con aviso");
    await user.click(screen.getByRole("checkbox", { name: "30 minutos antes" }));
    await user.click(screen.getByRole("button", { name: "Guardar evento" }));

    await waitFor(() => {
      expect(onSave).toHaveBeenCalledWith(
        expect.objectContaining({ title: "Con aviso" }),
        "all",
        [30],
      );
    });
  });

  it("guarda una descripción multilínea", async () => {
    const { onSave } = renderCreate();
    const user = userEvent.setup();

    await user.type(screen.getByLabelText("Título"), "Notas");
    await user.type(screen.getByLabelText("Descripción"), "Línea 1{enter}Línea 2");
    await user.click(screen.getByRole("button", { name: "Guardar evento" }));

    await waitFor(() => {
      expect(onSave).toHaveBeenCalledWith(
        expect.objectContaining({ description: "Línea 1\nLínea 2" }),
        "all",
        [],
      );
    });
  });

  it("vuelve de todo el día a un rango con hora", async () => {
    const { onSave } = renderCreate();
    const user = userEvent.setup();
    const allDay = screen.getByRole("checkbox", { name: "Todo el día" });

    await user.click(allDay);
    await user.click(allDay);
    expect(screen.getByLabelText("Inicio")).toHaveValue("2026-12-14T09:00");
    expect(screen.getByLabelText("Fin")).toHaveValue("2026-12-14T10:00");

    await user.type(screen.getByLabelText("Título"), "Vuelta");
    await user.click(screen.getByRole("button", { name: "Guardar evento" }));

    await waitFor(() => {
      expect(onSave).toHaveBeenCalledWith(
        expect.objectContaining({
          allDay: false,
          start: "2026-12-14T09:00",
          end: "2026-12-14T10:00",
        }),
        "all",
        [],
      );
    });
  });

  it("muestra el error del backend y no cierra", async () => {
    const onSave = vi.fn().mockRejectedValue({ message: "las fechas no son válidas" });
    const { onClose } = renderCreate(onSave);
    const user = userEvent.setup();

    await user.type(screen.getByLabelText("Título"), "Error");
    await user.click(screen.getByRole("button", { name: "Guardar evento" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("las fechas no son válidas");
    expect(onClose).not.toHaveBeenCalled();
  });

  it("edita y elimina un evento con confirmación", async () => {
    const onSave = vi.fn().mockResolvedValue(undefined);
    const onDelete = vi.fn().mockResolvedValue(undefined);
    const onClose = vi.fn();
    const user = userEvent.setup();

    render(
      <EventEditor
        calendars={[personal]}
        defaultAllDay={false}
        defaultEnd=""
        defaultStart=""
        defaultTimezone="UTC"
        event={event}
        mode="edit"
        onClose={onClose}
        onDelete={onDelete}
        onSave={onSave}
      />,
    );

    expect(screen.getByLabelText("Título")).toHaveValue("Reunión");
    await user.click(screen.getByRole("button", { name: "Eliminar" }));
    await user.click(screen.getByRole("button", { name: "Sí" }));

    await waitFor(() => {
      expect(onDelete).toHaveBeenCalledTimes(1);
    });
    expect(onClose).toHaveBeenCalled();
  });

  it("cierra con Escape", async () => {
    const { onClose } = renderCreate();
    const user = userEvent.setup();

    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalled();
  });
});
