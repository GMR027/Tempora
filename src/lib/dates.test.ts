import { afterEach, describe, expect, it, vi } from "vitest";

import {
  addDays,
  defaultEventTimes,
  formatDate,
  formatLocalDateTime,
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
    vi.setSystemTime(new Date(2026, 11, 11, 8, 30));

    const times = defaultEventTimes();
    expect(times).toEqual({
      start: "2026-12-11T09:00",
      end: "2026-12-11T10:00",
    });
  });

  it("mantiene la hora actual si ya es de día", () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 11, 11, 15, 45));

    const times = defaultEventTimes();
    expect(times.start).toBe("2026-12-11T15:00");
    expect(times.end).toBe("2026-12-11T16:00");
  });
});
