import FullCalendar, {
  type CalendarRef as FullCalendarRef,
  type DateSelectInfo,
  type DatesSetInfo,
  type EventClickInfo,
  type EventDropInfo,
  type EventResizeDoneInfo,
} from "@fullcalendar/react";
import dayGridPlugin from "@fullcalendar/react/daygrid";
import interactionPlugin from "@fullcalendar/react/interaction";
import listPlugin from "@fullcalendar/react/list";
import esLocale from "@fullcalendar/react/locales/es";
import classicThemePlugin from "@fullcalendar/react/themes/classic";
import timeGridPlugin from "@fullcalendar/react/timegrid";

import "@fullcalendar/react/skeleton.css";
import "@fullcalendar/react/themes/classic/palette.css";
import "@fullcalendar/react/themes/classic/theme.css";

import type { RefObject } from "react";

import { addDays, formatDate, formatLocalDateTime } from "../lib/dates";

export type ViewEvent = {
  id: string;
  title: string;
  start: string;
  end: string;
  allDay: boolean;
  backgroundColor: string;
  borderColor: string;
};

type Props = {
  calendarRef: RefObject<FullCalendarRef | null>;
  events: ViewEvent[];
  firstDay: number;
  onRangeChange: (startUtc: string, endUtc: string) => void;
  onSelect: (start: string, end: string, allDay: boolean) => void;
  onEventClick: (id: string) => void;
  onEventChange: (id: string, start: string, end: string, allDay: boolean) => void;
};

function endOrFallback(start: Date | null, end: Date | null, allDay: boolean): string {
  if (end) {
    return allDay ? formatDate(end) : formatLocalDateTime(end);
  }
  return allDay
    ? formatDate(addDays(start ?? new Date(), 1))
    : formatLocalDateTime(new Date((start ?? new Date()).getTime() + 60 * 60 * 1000));
}

export default function CalendarView({
  calendarRef,
  events,
  firstDay,
  onRangeChange,
  onSelect,
  onEventClick,
  onEventChange,
}: Props) {
  function handleSelect(info: DateSelectInfo) {
    const start = info.allDay ? formatDate(info.start) : formatLocalDateTime(info.start);
    const end = info.allDay ? formatDate(info.end) : formatLocalDateTime(info.end);
    onSelect(start, end, info.allDay);
  }

  function handleDatesSet(info: DatesSetInfo) {
    onRangeChange(info.start.toISOString(), info.end.toISOString());
  }

  function handleEventClick(info: EventClickInfo) {
    onEventClick(info.event.id);
  }

  function handleDrop(info: EventDropInfo) {
    const { event } = info;
    if (!event.start) {
      return;
    }
    const start = event.allDay ? formatDate(event.start) : formatLocalDateTime(event.start);
    const end = endOrFallback(event.start, event.end, event.allDay);
    onEventChange(event.id, start, end, event.allDay);
  }

  function handleResize(info: EventResizeDoneInfo) {
    const { event } = info;
    if (!event.start) {
      return;
    }
    const start = event.allDay ? formatDate(event.start) : formatLocalDateTime(event.start);
    const end = endOrFallback(event.start, event.end, event.allDay);
    onEventChange(event.id, start, end, event.allDay);
  }

  return (
    <div className="h-full min-h-[36rem]">
      <FullCalendar
        ref={calendarRef}
        plugins={[dayGridPlugin, timeGridPlugin, listPlugin, interactionPlugin, classicThemePlugin]}
        initialView="dayGridMonth"
        locale={esLocale}
        firstDay={firstDay}
        headerToolbar={{
          left: "prev,next today",
          center: "title",
          right: "dayGridMonth,timeGridWeek,timeGridDay,listMonth",
        }}
        allDayText="Todo el día"
        height="100%"
        selectable
        selectMirror
        editable
        eventResizableFromStart
        dayMaxEvents
        nowIndicator
        eventTimeFormat={{
          hour: "2-digit",
          minute: "2-digit",
          hour12: false,
        }}
        events={events}
        datesSet={handleDatesSet}
        select={handleSelect}
        eventClick={handleEventClick}
        eventDrop={handleDrop}
        eventResize={handleResize}
      />
    </div>
  );
}
