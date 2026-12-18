export interface Preferences {
  displayName: string;
  timezone: string | null;
  dateFormat: "short" | "medium" | "long";
  timeFormat: "12h" | "24h";
  firstDayOfWeek: 0 | 1;
  theme: "system" | "light" | "dark";
}
export function systemZone() {
  return Intl.DateTimeFormat().resolvedOptions().timeZone;
}
export function greeting(date: Date, timeZone: string, displayName: string) {
  const hour = Number(
    new Intl.DateTimeFormat("en-US", {
      timeZone,
      hour: "numeric",
      hourCycle: "h23",
    }).format(date),
  );
  let message = "Good morning";
  if (hour >= 18) message = "Good evening";
  else if (hour >= 12) message = "Good afternoon";

  const name = displayName.trim();
  return name ? `${message}, ${name}` : message;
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
