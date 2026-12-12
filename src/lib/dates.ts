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

export function defaultEventTimes(): { start: string; end: string } {
  const start = new Date();
  start.setSeconds(0, 0);
  start.setMinutes(0);
  if (start.getHours() < 9) {
    start.setHours(9);
  }
  const end = new Date(start.getTime() + 60 * 60 * 1000);
  return { start: formatLocalDateTime(start), end: formatLocalDateTime(end) };
}
