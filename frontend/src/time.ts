export interface Preferences {
  timezone: string | null;
  dateFormat: "short" | "medium" | "long";
  timeFormat: "12h" | "24h";
  firstDayOfWeek: 0 | 1;
  theme: "system" | "light" | "dark";
}
export function systemZone() {
  return Intl.DateTimeFormat().resolvedOptions().timeZone;
}
export function clock(
  date: Date,
  timeZone: string,
  format: Preferences["timeFormat"],
) {
  return new Intl.DateTimeFormat("en-US", {
    timeZone,
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: format === "24h" ? "h23" : "h12",
  }).format(date);
}
export function calendar(
  date: Date,
  timeZone: string,
  dateStyle: Preferences["dateFormat"],
) {
  return new Intl.DateTimeFormat("en-US", { timeZone, dateStyle }).format(date);
}
