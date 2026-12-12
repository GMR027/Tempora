import { Temporal } from "temporal-polyfill";

function pad(value: number): string {
  return value.toString().padStart(2, "0");
}

export function formatLocalDateTime(date: Date): string {
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(
    date.getHours(),
  )}:${pad(date.getMinutes())}`;
}

export function formatDate(date: Date): string {
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/**
 * Formatea un instante en una zona IANA. FullCalendar entrega `Date` absolutos,
 * pero la app escribe horas locales en la zona del calendario (no en la del
 * navegador), que puede ser distinta.
 */
export function formatLocalDateTimeInZone(date: Date, timeZone: string): string {
  const zoned = Temporal.Instant.fromEpochMilliseconds(date.getTime()).toZonedDateTimeISO(timeZone);
  return `${zoned.year}-${pad(zoned.month)}-${pad(zoned.day)}T${pad(zoned.hour)}:${pad(
    zoned.minute,
  )}`;
}

export function formatDateInZone(date: Date, timeZone: string): string {
  const zoned = Temporal.Instant.fromEpochMilliseconds(date.getTime()).toZonedDateTimeISO(timeZone);
  return `${zoned.year}-${pad(zoned.month)}-${pad(zoned.day)}`;
}

export function toDateTimeInput(value: string): string {
  return value.slice(0, 16);
}

export function toDateInput(value: string): string {
  return value.slice(0, 10);
}

export function addDays(date: Date, days: number): Date {
  const copy = new Date(date);
  copy.setDate(copy.getDate() + days);
  return copy;
}

function formatZoned(value: Temporal.ZonedDateTime): string {
  return `${value.year}-${pad(value.month)}-${pad(value.day)}T${pad(value.hour)}:${pad(
    value.minute,
  )}`;
}

export function defaultEventTimes(
  timeZone: string,
  now: Date = new Date(),
): { start: string; end: string } {
  const zoned = Temporal.Instant.fromEpochMilliseconds(now.getTime()).toZonedDateTimeISO(timeZone);
  const hour = zoned.hour < 9 ? 9 : zoned.hour;
  const start = zoned.with({
    hour,
    minute: 0,
    second: 0,
    millisecond: 0,
    microsecond: 0,
    nanosecond: 0,
  });
  const end = start.add({ hours: 1 });
  return { start: formatZoned(start), end: formatZoned(end) };
}
