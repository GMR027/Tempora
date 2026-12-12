import FullCalendar from "@fullcalendar/react";
import dayGridPlugin from "@fullcalendar/react/daygrid";
import interactionPlugin from "@fullcalendar/react/interaction";
import listPlugin from "@fullcalendar/react/list";
import classicThemePlugin from "@fullcalendar/react/themes/classic";
import timeGridPlugin from "@fullcalendar/react/timegrid";

import "@fullcalendar/react/skeleton.css";
import "@fullcalendar/react/themes/classic/palette.css";
import "@fullcalendar/react/themes/classic/theme.css";

const events = [
  {
    title: "Reunión de equipo",
    start: "2026-12-14T10:00:00",
    end: "2026-12-14T11:00:00",
  },
  { title: "Cumpleaños de Ana", start: "2026-12-16", allDay: true },
  {
    title: "Dentista",
    start: "2026-12-18T16:30:00",
    end: "2026-12-18T17:15:00",
  },
  { title: "Cena de fin de año", start: "2026-12-20T20:00:00" },
];

/**
 * Spike de F0 para validar FullCalendar 7 en WebKitGTK (Linux) y WebView
 * (Android). No es la vista definitiva: en F2 se sustituye por el adaptador
 * `CalendarView`.
 */
export default function CalendarSpike({ onClose }: { onClose: () => void }) {
  return (
    <div className="min-h-screen bg-white p-4 text-neutral-900">
      <div className="mb-3 flex items-center justify-between">
        <h2 className="text-lg font-semibold">Spike · FullCalendar 7</h2>
        <button
          className="rounded border border-neutral-400 px-3 py-1 text-sm"
          onClick={onClose}
          type="button"
        >
          Volver
        </button>
      </div>

      <FullCalendar
        plugins={[dayGridPlugin, timeGridPlugin, listPlugin, interactionPlugin, classicThemePlugin]}
        initialView="dayGridMonth"
        initialDate="2026-12-11"
        events={events}
        height="auto"
        selectable
        editable
        headerToolbar={{
          left: "prev,next today",
          center: "title",
          right: "dayGridMonth,timeGridWeek,listWeek",
        }}
      />
    </div>
  );
}
