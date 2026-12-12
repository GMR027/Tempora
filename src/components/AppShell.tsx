import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useRef, useState } from "react";

import { commands, type Bootstrap, type Calendar } from "../bindings";
import { bootstrapQueryKey, errorMessage, WEEK_START_OPTIONS } from "../lib/app";
import CalendarForm from "./CalendarForm";

type Mode = { kind: "create" } | { kind: "edit"; calendar: Calendar } | null;

export default function AppShell({ bootstrap }: { bootstrap: Bootstrap }) {
  const queryClient = useQueryClient();
  const invalidate = () => queryClient.invalidateQueries({ queryKey: bootstrapQueryKey });

  const [mode, setMode] = useState<Mode>(null);
  const [confirmingDelete, setConfirmingDelete] = useState<string | null>(null);
  const newButtonRef = useRef<HTMLButtonElement>(null);

  const create = useMutation({
    mutationFn: ({ name, color }: { name: string; color: string }) =>
      commands.createCalendar(name, color),
    onSuccess: async () => {
      closeForm();
      await invalidate();
    },
  });

  const update = useMutation({
    mutationFn: (calendar: Calendar) =>
      commands.updateCalendar(calendar.id, calendar.name, calendar.color),
    onSuccess: async () => {
      closeForm();
      await invalidate();
    },
  });

  const visibility = useMutation({
    mutationFn: ({ id, visible }: { id: string; visible: boolean }) =>
      commands.setCalendarVisible(id, visible),
    onSuccess: invalidate,
  });

  const remove = useMutation({
    mutationFn: (id: string) => commands.deleteCalendar(id),
    onSuccess: async () => {
      setConfirmingDelete(null);
      await invalidate();
      focusNewButton();
    },
  });

  const operationError = remove.error ?? visibility.error;

  function openCreate() {
    create.reset();
    update.reset();
    setMode({ kind: "create" });
  }

  function openEdit(calendar: Calendar) {
    create.reset();
    update.reset();
    setMode({ kind: "edit", calendar });
  }

  function focusNewButton() {
    requestAnimationFrame(() => newButtonRef.current?.focus());
  }

  function closeForm() {
    create.reset();
    update.reset();
    setMode(null);
    focusNewButton();
  }

  return (
    <div className="flex min-h-screen flex-col bg-neutral-950 text-neutral-100">
      <header className="flex items-baseline justify-between border-b border-neutral-800 px-6 py-4">
        <div>
          <h1 className="text-xl font-semibold">Tempora</h1>
          <p className="text-xs tracking-widest text-neutral-500 uppercase">F1 · Calendarios</p>
        </div>
        <p className="text-xs text-neutral-500">
          {bootstrap.settings.timezone} · semana empieza en{" "}
          {WEEK_START_OPTIONS.find((option) => option.value === bootstrap.settings.weekStart)
            ?.label ?? "Lunes"}
        </p>
      </header>

      <div className="flex flex-1">
        <aside
          aria-label="Calendarios"
          className="w-80 shrink-0 space-y-4 border-r border-neutral-800 p-4"
        >
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-medium">Calendarios</h2>
            <button
              className="rounded border border-neutral-600 px-2 py-1 text-xs"
              onClick={openCreate}
              ref={newButtonRef}
              type="button"
            >
              Nuevo calendario
            </button>
          </div>

          {operationError ? (
            <p className="text-xs text-red-400" role="alert">
              {errorMessage(operationError)}
            </p>
          ) : null}

          <ul className="space-y-1">
            {bootstrap.calendars.map((calendar) => (
              <li className="rounded px-2 py-1.5 hover:bg-neutral-900" key={calendar.id}>
                <div className="flex items-center gap-2">
                  <input
                    aria-label={`Mostrar ${calendar.name}`}
                    checked={calendar.visible}
                    onChange={(event) =>
                      visibility.mutate({
                        id: calendar.id,
                        visible: event.target.checked,
                      })
                    }
                    type="checkbox"
                  />
                  <span
                    aria-hidden="true"
                    className="h-3 w-3 shrink-0 rounded-full"
                    style={{ backgroundColor: calendar.color }}
                  />
                  <span className="flex-1 truncate text-sm">{calendar.name}</span>
                  <button
                    aria-label={`Editar ${calendar.name}`}
                    className="text-xs text-neutral-400 hover:text-neutral-100"
                    onClick={() => openEdit(calendar)}
                    type="button"
                  >
                    Editar
                  </button>
                  <button
                    aria-label={`Eliminar ${calendar.name}`}
                    className="text-xs text-neutral-400 hover:text-red-400"
                    onClick={() => {
                      remove.reset();
                      setConfirmingDelete(calendar.id);
                    }}
                    type="button"
                  >
                    Eliminar
                  </button>
                </div>

                {calendar.isDefault ? (
                  <p className="mt-1 pl-5 text-[10px] text-neutral-500">Predeterminado</p>
                ) : null}

                {confirmingDelete === calendar.id ? (
                  <div
                    aria-label={`Confirmar eliminación de ${calendar.name}`}
                    className="mt-2 flex items-center gap-2 pl-5 text-xs"
                    role="group"
                  >
                    <span>¿Eliminar «{calendar.name}»?</span>
                    <button
                      autoFocus
                      className="rounded bg-red-700 px-2 py-0.5 text-white"
                      disabled={remove.isPending}
                      onClick={() => remove.mutate(calendar.id)}
                      type="button"
                    >
                      Sí
                    </button>
                    <button
                      className="rounded border border-neutral-600 px-2 py-0.5"
                      onClick={() => {
                        remove.reset();
                        setConfirmingDelete(null);
                        focusNewButton();
                      }}
                      type="button"
                    >
                      No
                    </button>
                  </div>
                ) : null}

                {mode?.kind === "edit" && mode.calendar.id === calendar.id ? (
                  <div className="mt-2 pl-5">
                    <CalendarForm
                      busy={update.isPending}
                      error={update.error ? errorMessage(update.error) : null}
                      initialColor={calendar.color}
                      initialName={calendar.name}
                      key={calendar.id}
                      onCancel={closeForm}
                      onSubmit={(name, color) => update.mutate({ ...calendar, name, color })}
                      submitLabel="Guardar cambios"
                    />
                  </div>
                ) : null}
              </li>
            ))}
          </ul>

          {mode?.kind === "create" ? (
            <CalendarForm
              busy={create.isPending}
              error={create.error ? errorMessage(create.error) : null}
              onCancel={closeForm}
              onSubmit={(name, color) => create.mutate({ name, color })}
              submitLabel="Crear calendario"
            />
          ) : null}

          <p className="text-xs text-neutral-600">
            {bootstrap.calendars.length} de 50 calendarios. La visibilidad se guarda al instante.
          </p>
        </aside>

        <main className="flex flex-1 items-center justify-center p-8">
          <section className="max-w-md text-center" aria-labelledby="empty-title">
            <h2 className="text-2xl font-semibold" id="empty-title">
              Tu calendario está listo
            </h2>
            <p className="mt-3 text-sm text-neutral-400">
              Crea, oculta y edita tus calendarios desde la barra lateral. Los eventos y las vistas
              llegan en F2.
            </p>
            <dl className="mt-6 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-left text-xs text-neutral-500">
              <dt>Zona horaria</dt>
              <dd>{bootstrap.settings.timezone}</dd>
              <dt>Primer día</dt>
              <dd>
                {WEEK_START_OPTIONS.find((option) => option.value === bootstrap.settings.weekStart)
                  ?.label ?? "Lunes"}
              </dd>
              <dt>Calendarios visibles</dt>
              <dd>{bootstrap.calendars.filter((calendar) => calendar.visible).length}</dd>
            </dl>
          </section>
        </main>
      </div>
    </div>
  );
}
