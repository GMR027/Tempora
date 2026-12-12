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

import { formatDateInZone, formatLocalDateTimeInZone } from "../lib/dates";
import { useI18n, type Language } from "../lib/i18n";

export type ViewEvent = {
  id: string;
  title: string;
  start: string;
  end: string;
  allDay: boolean;
  backgroundColor: string;
  borderColor: string;
  classNames?: string[];
  editable?: boolean;
  extendedProps: { timeZone: string; kind?: "event" | "task" };
};

type Props = {
  calendarRef: RefObject<FullCalendarRef | null>;
  events: ViewEvent[];
  firstDay: number;
  timeZone: string;
  language: Language;
  timeFormat: string;
  onRangeChange: (startUtc: string, endUtc: string) => void;
  onSelect: (start: string, end: string, allDay: boolean) => void;
  onEventClick: (id: string) => void;
  onEventChange: (id: string, start: string, end: string, allDay: boolean) => void;
};

function endOrFallback(
  start: Date | null,
  end: Date | null,
  allDay: boolean,
  timeZone: string,
): string {
  if (end) {
    return allDay ? formatDateInZone(end, timeZone) : formatLocalDateTimeInZone(end, timeZone);
  }

  const base = start ?? new Date();
  if (allDay) {
    return formatDateInZone(new Date(base.getTime() + 24 * 60 * 60 * 1000), timeZone);
  }
  return formatLocalDateTimeInZone(new Date(base.getTime() + 60 * 60 * 1000), timeZone);
}

export default function CalendarView({
  calendarRef,
  events,
  firstDay,
  timeZone,
  language,
  timeFormat,
  onRangeChange,
  onSelect,
  onEventClick,
  onEventChange,
}: Props) {
  const { t } = useI18n();
  function handleSelect(info: DateSelectInfo) {
    const start = info.allDay
      ? formatDateInZone(info.start, timeZone)
      : formatLocalDateTimeInZone(info.start, timeZone);
    const end = info.allDay
      ? formatDateInZone(info.end, timeZone)
      : formatLocalDateTimeInZone(info.end, timeZone);
    onSelect(start, end, info.allDay);
  }

  function handleDatesSet(info: DatesSetInfo) {
    onRangeChange(info.start.toISOString(), info.end.toISOString());
  }

  function handleEventClick(info: EventClickInfo) {
    onEventClick(info.event.id);
  }

  function eventTimeZone(event: EventDropInfo["event"]): string {
    const zone = event.extendedProps?.timeZone;
    return typeof zone === "string" && zone.length > 0 ? zone : timeZone;
  }

  function handleDrop(info: EventDropInfo) {
    const { event } = info;
    if (!event.start) {
      return;
    }
    const zone = eventTimeZone(event);
    const start = event.allDay
      ? formatDateInZone(event.start, zone)
      : formatLocalDateTimeInZone(event.start, zone);
    const end = endOrFallback(event.start, event.end, event.allDay, zone);
    onEventChange(event.id, start, end, event.allDay);
  }

  function handleResize(info: EventResizeDoneInfo) {
    const { event } = info;
    if (!event.start) {
      return;
    }
    const zone = eventTimeZone(event);
    const start = event.allDay
      ? formatDateInZone(event.start, zone)
      : formatLocalDateTimeInZone(event.start, zone);
    const end = endOrFallback(event.start, event.end, event.allDay, zone);
    onEventChange(event.id, start, end, event.allDay);
  }

  return (
    <div className="h-[70vh] min-h-[24rem] md:h-full md:min-h-[36rem]">
      <FullCalendar
        ref={calendarRef}
        plugins={[dayGridPlugin, timeGridPlugin, listPlugin, interactionPlugin, classicThemePlugin]}
        initialView={window.innerWidth < 700 ? "listMonth" : "dayGridMonth"}
        locale={language === "en" ? undefined : esLocale}
        firstDay={firstDay}
        timeZone={timeZone}
        headerToolbar={{
          left: "prev,next today",
          center: "title",
          right: "dayGridMonth,timeGridWeek,timeGridDay,listMonth",
        }}
        allDayText={t("Todo el día")}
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
          hour12: timeFormat === "12h",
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
