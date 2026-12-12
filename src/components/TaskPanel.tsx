import { useState } from "react";

import type { Calendar, Task_Serialize as Task } from "../bindings";
import { formatDateInZone } from "../lib/dates";
import { useI18n } from "../lib/i18n";

type Props = {
  tasks: Task[];
  calendars: Calendar[];
  timezone: string;
  loading?: boolean;
  error?: string | null;
  onCreate: () => void;
  onEdit: (task: Task) => void;
  onToggle: (task: Task) => void;
  onRetry?: () => void;
};

const PRIORITY_LABELS: Record<number, string> = {
  1: "Baja",
  2: "Media",
  3: "Alta",
};

export default function TaskPanel({
  tasks,
  calendars,
  timezone,
  loading = false,
  error = null,
  onCreate,
  onEdit,
  onToggle,
  onRetry,
}: Props) {
  const { t } = useI18n();
  const [showFinished, setShowFinished] = useState(false);
  const today = formatDateInZone(new Date(), timezone);
  const calendarsById = new Map(calendars.map((calendar) => [calendar.id, calendar]));
  const visibleTasks = tasks.filter(
    (task) => showFinished || (task.status !== "completed" && task.status !== "cancelled"),
  );
  const pendingCount = tasks.filter((task) => task.status === "pending").length;

  return (
    <section aria-label={t("Tareas")} className="space-y-2 border-t border-neutral-800 pt-4">
      <div className="flex items-center justify-between">
        <h2 className="text-sm font-medium">
          {t("Tareas")} <span className="text-neutral-500">({pendingCount})</span>
        </h2>
        <button
          className="rounded border border-neutral-600 px-2 py-1 text-xs"
          onClick={onCreate}
          type="button"
        >
          {t("Nueva tarea")}
        </button>
      </div>

      <label className="flex items-center gap-2 text-xs text-neutral-400">
        <input
          checked={showFinished}
          onChange={(event) => setShowFinished(event.target.checked)}
          type="checkbox"
        />
        {t("Mostrar terminadas")}
      </label>

      {error ? (
        <p className="text-xs text-red-400" role="alert">
          {t("No se pudieron cargar las tareas:")} {error}{" "}
          {onRetry ? (
            <button className="underline" onClick={onRetry} type="button">
              {t("Reintentar")}
            </button>
          ) : null}
        </p>
      ) : null}

      {loading ? <p className="text-xs text-neutral-500">{t("Cargando tareas…")}</p> : null}

      {!loading && visibleTasks.length === 0 ? (
        <p className="text-xs text-neutral-500">
          {showFinished ? t("No hay tareas.") : t("No hay tareas pendientes.")}
        </p>
      ) : null}

      <ul aria-label={t("Lista de tareas")} className="space-y-1">
        {visibleTasks.map((task) => {
          const calendar = calendarsById.get(task.calendarId);
          const overdue =
            task.status === "pending" && task.dueLocal !== null && task.dueLocal < today;
          return (
            <li
              className="rounded px-1 py-1 text-sm hover:bg-neutral-900"
              key={task.id}
              style={{ opacity: task.status === "pending" ? 1 : 0.65 }}
            >
              <div className="flex items-start gap-2">
                <input
                  aria-label={
                    task.status === "completed"
                      ? t("Reabrir {name}", { name: task.title })
                      : task.status === "cancelled"
                        ? t("Tarea cancelada: {name}", { name: task.title })
                        : t("Completar {name}", { name: task.title })
                  }
                  checked={task.status === "completed"}
                  className="mt-1"
                  disabled={task.status === "cancelled"}
                  onChange={() => onToggle(task)}
                  type="checkbox"
                />
                <div className="min-w-0 flex-1">
                  <button
                    className={`block w-full truncate text-left ${
                      task.status === "completed" ? "line-through" : ""
                    }`}
                    onClick={() => onEdit(task)}
                    type="button"
                  >
                    {task.title}
                  </button>
                  <div className="flex flex-wrap items-center gap-x-2 text-[10px] text-neutral-500">
                    {calendar ? (
                      <span className="inline-flex items-center gap-1">
                        <span
                          aria-hidden="true"
                          className="h-2 w-2 rounded-full"
                          style={{ backgroundColor: calendar.color }}
                        />
                        {calendar.name}
                      </span>
                    ) : null}
                    {task.dueLocal ? (
                      <span className={overdue ? "text-red-400" : undefined}>
                        {overdue ? t("Atrasada · {date}", { date: task.dueLocal }) : task.dueLocal}
                      </span>
                    ) : null}
                    {task.priority > 0 ? (
                      <span>
                        {t("Prioridad {priority}", {
                          priority: t(PRIORITY_LABELS[task.priority] ?? String(task.priority)),
                        })}
                      </span>
                    ) : null}
                    {task.status === "cancelled" ? <span>{t("Cancelada")}</span> : null}
                  </div>
                </div>
              </div>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
