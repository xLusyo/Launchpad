import { calendar, type Preferences } from "../../time";
import type { AdvancedChange, Recurrence } from "../advanced/advanced";

export const priorities = [
  { value: "none", label: "None" },
  { value: "low", label: "Low" },
  { value: "normal", label: "Normal" },
  { value: "high", label: "High" },
  { value: "urgent", label: "Urgent" },
] as const;

export type Priority = (typeof priorities)[number]["value"];

export interface TaskDetails {
  title: string;
  description: string;
  statusId: number;
  priority: Priority;
  startDate: string | null;
  dueDate: string | null;
}

export interface Task extends TaskDetails {
  id: number;
  listId: number;
  parentTaskId: number | null;
  createdAt: string;
  updatedAt: string;
  completedAt: string | null;
  archivedAt: string | null;
  estimateMinutes: number | null;
  recurrence: Recurrence | null;
}

export interface ChecklistItem {
  id: number;
  taskId: number;
  title: string;
  isChecked: boolean;
}

export interface TaskTag {
  taskId: number;
  tagId: number;
  name: string;
}

export interface TaskSnapshot {
  tasks: Task[];
  checklistItems: ChecklistItem[];
  tags: TaskTag[];
}

export type TaskChange =
  | {
      action: "create";
      title: string;
      parentTaskId?: number;
      statusId?: number;
    }
  | { action: "edit"; taskId: number; details: TaskDetails }
  | { action: "set_status"; taskId: number; statusId: number }
  | { action: "set_description"; taskId: number; description: string }
  | MoveTask
  | { action: "set_priority"; taskId: number; priority: Priority }
  | { action: "archive" | "restore"; taskId: number }
  | { action: "add_checklist_item"; taskId: number; title: string }
  | {
      action: "set_checklist_item";
      taskId: number;
      itemId: number;
      isChecked: boolean;
    }
  | {
      action: "rename_checklist_item";
      taskId: number;
      itemId: number;
      title: string;
    }
  | { action: "remove_checklist_item"; taskId: number; itemId: number }
  | { action: "add_tag"; taskId: number; name: string }
  | { action: "remove_tag"; taskId: number; tagId: number }
  | { action: "advanced"; taskId: number; update: AdvancedChange }
  | { action: "use_template"; templateId: number; title: string | null };

export type ApplyTaskChange = (change: TaskChange) => Promise<boolean>;

export interface MoveTask {
  action: "move";
  taskId: number;
  statusId: number;
  beforeTaskId: number | null;
}

export function groupBy<T>(items: T[], key: (item: T) => number) {
  const groups = new Map<number, T[]>();
  for (const item of items) {
    const id = key(item);
    const group = groups.get(id);
    if (group) group.push(item);
    else groups.set(id, [item]);
  }
  return groups;
}

export function organizeTasks(tasks: Task[]) {
  const byId = new Map(tasks.map((task) => [task.id, task]));
  const archived = tasks
    .filter((task) => task.archivedAt !== null)
    .sort((first, second) => second.id - first.id);
  const activeRoots = tasks.filter(
    (task) => task.parentTaskId === null && task.archivedAt === null,
  );
  const activeChildren = tasks.flatMap((task) =>
    task.parentTaskId !== null &&
    task.archivedAt === null &&
    byId.get(task.parentTaskId)?.archivedAt === null
      ? [{ ...task, parentTaskId: task.parentTaskId }]
      : [],
  );
  return {
    byId,
    archived,
    rootsByStatus: groupBy(activeRoots, (task) => task.statusId),
    childrenByParent: groupBy(activeChildren, (task) => task.parentTaskId),
  };
}

export function formatTaskDate(
  value: string,
  style: Preferences["dateFormat"],
) {
  return calendar(new Date(`${value}T00:00:00Z`), "UTC", style);
}
