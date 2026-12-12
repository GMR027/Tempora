import { useState } from "react";

import { CALENDAR_COLORS } from "../lib/app";
import { useI18n } from "../lib/i18n";

type Props = {
  initialName?: string;
  initialColor?: string;
  submitLabel: string;
  busy?: boolean;
  error?: string | null;
  onSubmit: (name: string, color: string) => void;
  onCancel: () => void;
};

export default function CalendarForm({
  initialName = "",
  initialColor = CALENDAR_COLORS[0],
  submitLabel,
  busy = false,
  error = null,
  onSubmit,
  onCancel,
}: Props) {
  const { t } = useI18n();
  const [name, setName] = useState(initialName);
  const [color, setColor] = useState(initialColor);

  function handleSubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    onSubmit(name, color);
  }

  return (
    <form
      className="space-y-3 rounded border border-neutral-700 bg-neutral-950 p-3"
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          onCancel();
        }
      }}
      onSubmit={handleSubmit}
    >
      <label className="block text-xs text-neutral-300">
        {t("Nombre")}
        <input
          aria-label={t("Nombre")}
          autoFocus
          className="mt-1 w-full rounded border border-neutral-600 bg-neutral-900 px-2 py-1.5 text-sm text-neutral-100"
          maxLength={80}
          name="calendarName"
          onChange={(event) => setName(event.target.value)}
          required
          value={name}
        />
      </label>

      <fieldset>
        <legend className="text-xs text-neutral-300">{t("Color")}</legend>
        <div className="mt-1 flex flex-wrap gap-2">
          {CALENDAR_COLORS.map((value) => (
            <label
              className="flex cursor-pointer items-center gap-1 rounded border border-neutral-700 px-2 py-1 text-xs"
              key={value}
            >
              <input
                checked={color === value}
                name="calendarColor"
                onChange={() => setColor(value)}
                type="radio"
                value={value}
              />
              <span
                aria-hidden="true"
                className="inline-block h-3 w-3 rounded-full"
                style={{ backgroundColor: value }}
              />
              {value}
            </label>
          ))}
        </div>
      </fieldset>

      {error ? (
        <p className="text-xs text-red-400" role="alert">
          {error}
        </p>
      ) : null}

      <div className="flex gap-2">
        <button
          className="rounded bg-indigo-600 px-3 py-1.5 text-xs font-medium text-white disabled:opacity-60"
          disabled={busy}
          type="submit"
        >
          {busy ? t("Guardando…") : t(submitLabel)}
        </button>
        <button
          className="rounded border border-neutral-600 px-3 py-1.5 text-xs text-neutral-300"
          onClick={onCancel}
          type="button"
        >
          {t("Cancelar")}
        </button>
      </div>
    </form>
  );
}
