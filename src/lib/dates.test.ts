import { afterEach, describe, expect, it, vi } from "vitest";

import {
  addDays,
  defaultEventTimes,
  formatDate,
  formatDateInZone,
  formatLocalDateTime,
  formatLocalDateTimeInZone,
  toDateInput,
  toDateTimeInput,
} from "./dates";

describe("fechas", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it("formatea fechas y horas locales sin zona", () => {
    const date = new Date(2026, 11, 5, 9, 7);
    expect(formatDate(date)).toBe("2026-12-05");
    expect(formatLocalDateTime(date)).toBe("2026-12-05T09:07");
  });

  it("convierte instantes a la zona del calendario", () => {
    const instant = new Date("2026-12-14T16:00:00Z");
    expect(formatLocalDateTimeInZone(instant, "America/Mexico_City")).toBe("2026-12-14T10:00");
    expect(formatLocalDateTimeInZone(instant, "Europe/Madrid")).toBe("2026-12-14T17:00");
    expect(formatDateInZone(instant, "America/Mexico_City")).toBe("2026-12-14");
  });

  it("recorta valores para inputs nativos", () => {
    expect(toDateInput("2026-12-05T09:07:00")).toBe("2026-12-05");
    expect(toDateTimeInput("2026-12-05T09:07:00")).toBe("2026-12-05T09:07");
  });

  it("suma días sin mutar la fecha original", () => {
    const original = new Date(2026, 11, 31, 12, 0);
    const next = addDays(original, 1);

    expect(formatDate(original)).toBe("2026-12-31");
    expect(formatDate(next)).toBe("2027-01-01");
  });

  it("propone una hora razonable para un evento nuevo", () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date("2026-12-11T08:30:00Z"));

    const times = defaultEventTimes("UTC");
    expect(times).toEqual({
      start: "2026-12-11T09:00",
      end: "2026-12-11T10:00",
    });
  });

  it("mantiene la hora actual si ya es de día", () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date("2026-12-11T21:45:00Z"));

    const times = defaultEventTimes("America/Mexico_City");
    expect(times.start).toBe("2026-12-11T15:00");
    expect(times.end).toBe("2026-12-11T16:00");
  });
});
