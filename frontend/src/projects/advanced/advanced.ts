export type Recurrence = "daily" | "weekly" | "monthly";
export type FieldKind = "text" | "number" | "date" | "checkbox";

export type AdvancedChange =
  | {
      action: "schedule";
      estimateMinutes: number | null;
      recurrence: Recurrence | null;
    }
  | { action: "start_timer" | "stop_timer" }
  | { action: "log_time"; minutes: number }
  | { action: "add_dependency" | "remove_dependency"; prerequisiteId: number }
  | { action: "set_field"; fieldId: number; value: string | null };

export interface TimeEntry {
  id: number;
  startedAt: number;
  endedAt: number | null;
  isManual: boolean;
}

export interface TimeOverview {
  totalSeconds: number;
  running: { taskId: number; title: string; startedAt: number } | null;
}

export interface Dependency {
  id: number;
  listId: number;
  title: string;
  resolved: boolean;
  active: boolean;
}

export interface FieldValue {
  id: number;
  name: string;
  kind: FieldKind;
  value: string | null;
}

export type FieldChange =
  | { action: "add"; name: string; kind: FieldKind }
  | { action: "rename"; fieldId: number; name: string }
  | { action: "remove"; fieldId: number };

export interface Activity {
  id: number;
  event: string;
  detail: string | null;
  occurredAt: string;
}

export interface TaskExtras {
  entries: TimeEntry[];
  trackedSeconds: number;
  dependencies: Dependency[];
  fields: FieldValue[];
  activity: Activity[];
}

export interface TaskTemplate {
  id: number;
  name: string;
  title: string;
}

export function formatDuration(seconds: number) {
  const minutes = Math.floor(Math.max(0, seconds) / 60);
  const hours = Math.floor(minutes / 60);
  return hours ? `${hours}h ${minutes % 60}m` : `${minutes}m`;
}
