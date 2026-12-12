import type { CalendarRef } from "@fullcalendar/react";
import { render, screen } from "@testing-library/react";
import { createRef } from "react";
import { describe, expect, it, vi } from "vitest";

import CalendarView from "./CalendarView";

type CapturedProps = {
  datesSet: (info: { start: Date; end: Date }) => void;
  select: (info: { start: Date; end: Date; allDay: boolean }) => void;
  eventClick: (info: { event: { id: string } }) => void;
  eventDrop: (info: {
    event: {
      id: string;
      start: Date | null;
      end: Date | null;
      allDay: boolean;
      extendedProps?: { timeZone?: string };
    };
  }) => void;
  eventResize: (info: {
    event: { id: string; start: Date | null; end: Date | null; allDay: boolean };
  }) => void;
};

const captured = vi.hoisted(() => ({ props: null as null | Record<string, unknown> }));

vi.mock("@fullcalendar/react", () => ({
  default: (props: Record<string, unknown>) => {
    captured.props = props;
    return <div data-testid="fullcalendar" />;
  },
}));

function props(): CapturedProps {
  if (!captured.props) {
    throw new Error("FullCalendar no se renderizó");
  }
  return captured.props as unknown as CapturedProps;
}

describe("CalendarView", () => {
  it("traduce selección, rango, clic y arrastre a cadenas locales", () => {
    const onRangeChange = vi.fn();
    const onSelect = vi.fn();
    const onEventClick = vi.fn();
    const onEventChange = vi.fn();
    const calendarRef = createRef<CalendarRef>();

    render(
      <CalendarView
        calendarRef={calendarRef}
        events={[]}
        firstDay={1}
        language="es"
        timeFormat="24h"
        timeZone="America/Mexico_City"
        onEventChange={onEventChange}
        onEventClick={onEventClick}
        onRangeChange={onRangeChange}
        onSelect={onSelect}
      />,
    );

    expect(screen.getByTestId("fullcalendar")).toBeInTheDocument();

    const start = new Date("2026-12-14T16:00:00Z");
    const end = new Date("2026-12-14T17:00:00Z");
    props().datesSet({ start, end });
    expect(onRangeChange).toHaveBeenCalledWith(start.toISOString(), end.toISOString());

    props().select({ start, end, allDay: false });
    expect(onSelect).toHaveBeenCalledWith("2026-12-14T10:00", "2026-12-14T11:00", false);

    props().select({
      start: new Date("2026-12-16T12:00:00Z"),
      end: new Date("2026-12-17T12:00:00Z"),
      allDay: true,
    });
    expect(onSelect).toHaveBeenCalledWith("2026-12-16", "2026-12-17", true);

    props().eventClick({ event: { id: "ev-1" } });
    expect(onEventClick).toHaveBeenCalledWith("ev-1");

    props().eventDrop({
      event: { id: "ev-1", start, end, allDay: false },
    });
    expect(onEventChange).toHaveBeenCalledWith(
      "ev-1",
      "2026-12-14T10:00",
      "2026-12-14T11:00",
      false,
    );

    props().eventResize({
      event: { id: "ev-1", start, end, allDay: false },
    });
    expect(onEventChange).toHaveBeenCalledTimes(2);

    props().eventDrop({
      event: {
        id: "ev-2",
        start: new Date("2026-12-20T12:00:00Z"),
        end: null,
        allDay: true,
      },
    });
    expect(onEventChange).toHaveBeenCalledWith("ev-2", "2026-12-20", "2026-12-21", true);

    props().eventDrop({
      event: { id: "ev-3", start: null, end: null, allDay: false },
    });
    expect(onEventChange).toHaveBeenCalledTimes(3);

    props().eventDrop({
      event: {
        id: "ev-4",
        start,
        end,
        allDay: false,
        extendedProps: { timeZone: "Europe/Madrid" },
      },
    });
    expect(onEventChange).toHaveBeenLastCalledWith(
      "ev-4",
      "2026-12-14T17:00",
      "2026-12-14T18:00",
      false,
    );
  });
});
