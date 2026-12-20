import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { onMounted, onUnmounted } from "vue";
export interface Source {
  id: number;
  name: string;
  accessRole: string;
  selected: boolean;
  isDefault: boolean;
  lastSyncAt: string | null;
}
export interface ListSetting {
  listId: number;
  syncDeadlines: boolean;
  sourceId: number | null;
}
export interface CalendarSettings {
  configured: boolean;
  email: string | null;
  state: string | null;
  sources: Source[];
  lists: ListSetting[];
  mode: string | null;
  unlinked: boolean;
  pending: Entry[];
  error: string | null;
}
export type Point = { date?: string; dateTime?: string; timeZone?: string };
export type Guest = {
  email: string;
  responseStatus?: string;
  self?: boolean;
  organizer?: boolean;
};
export interface Body {
  summary?: string;
  start?: Point;
  end?: Point;
  recurrence?: string[];
  status?: string;
  description?: string;
  location?: string;
  attendees?: Guest[];
  organizer?: { self?: boolean };
  locked?: boolean;
  recurringEventId?: string;
  originalStartTime?: Point;
  _instance?: { series: string; original: string };
}
export interface Entry {
  id: number;
  sourceId: number;
  googleEventId: string;
  revision: number;
  body: Body;
  pending: string | null;
  lastError: string | null;
  action: string | null;
  kind: "deadline" | "session" | null;
  taskId: number | null;
  remoteJson: Body | null;
}
export function writable(s: Source) {
  return (
    s.selected &&
    ["owner", "writer", "writerWithoutPrivateAccess"].includes(s.accessRole)
  );
}
export function settings(taskId?: number) {
  return invoke<CalendarSettings>("calendar_settings", { taskId });
}
export function change(change: Record<string, unknown>) {
  return invoke<void>("change_calendar", { change });
}
export function refresh() {
  return invoke<void>("refresh_calendar");
}
export function observeCalendar(load: () => void) {
  let off: (() => void) | undefined;
  let disposed = false;
  onMounted(async () => {
    try {
      const stop = await listen("calendar-refreshed", load);
      if (disposed) stop();
      else off = stop;
    } catch (e) {
      console.error("Calendar updates unavailable", e);
    }
  });
  onUnmounted(() => {
    disposed = true;
    off?.();
  });
}
export function destination(data: CalendarSettings, listId: number) {
  return (
    data.lists.find((l) => l.listId === listId)?.sourceId ??
    data.sources.find((s) => s.isDefault)?.id
  );
}
