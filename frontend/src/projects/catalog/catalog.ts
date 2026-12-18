import type { Status } from "../organization";
import {
  groupBy,
  type Priority,
  type Task,
  type TaskTag,
} from "../tasks/tasks";

export type Deadline = "today" | "overdue" | "upcoming" | "unscheduled";
export type WorkBucket = Deadline | "in_progress" | "completed";
export type Sort = "due" | "priority" | "title" | "updated";

export interface Filters {
  search: string;
  listId: number | null;
  category: Status["category"] | null;
  priority: Priority | null;
  tagId: number | null;
  deadline: Deadline | null;
  sort: Sort;
}

export interface SavedView extends Filters {
  id: number;
  name: string;
}

export interface TaskCatalogData {
  tasks: Task[];
  taskTags: TaskTag[];
  tags: { id: number; name: string }[];
}

export interface CatalogTask {
  task: Task;
  status: Status;
  listName: string;
  tags: TaskTag[];
  parentTitle?: string;
}

export type BulkChange =
  | { action: "archive" }
  | { action: "set_priority"; priority: Priority }
  | { action: "set_status"; statusId: number };

export const workBuckets: { id: WorkBucket; label: string }[] = [
  { id: "today", label: "Today" },
  { id: "overdue", label: "Overdue" },
  { id: "upcoming", label: "Upcoming" },
  { id: "in_progress", label: "In progress" },
  { id: "unscheduled", label: "Unscheduled" },
  { id: "completed", label: "Recently completed" },
];

export const statusCategories: { value: Status["category"]; label: string }[] =
  [
    { value: "open", label: "Open" },
    { value: "active", label: "Active" },
    { value: "done", label: "Done" },
    { value: "closed", label: "Closed" },
  ];

export function defaultFilters(listId: number | null = null): Filters {
  return {
    search: "",
    listId,
    category: null,
    priority: null,
    tagId: null,
    deadline: null,
    sort: "due",
  };
}

export function viewFilters(view: SavedView): Filters {
  const { search, listId, category, priority, tagId, deadline, sort } = view;
  return { search, listId, category, priority, tagId, deadline, sort };
}

export function buildCatalog(
  data: TaskCatalogData,
  statuses: Status[],
  listNames: Map<number, string>,
): CatalogTask[] {
  const byStatus = new Map(statuses.map((status) => [status.id, status]));
  const byTask = new Map(data.tasks.map((task) => [task.id, task]));
  const byTag = groupBy(data.taskTags, (tag) => tag.taskId);
  return data.tasks.flatMap((task) => {
    const status = byStatus.get(task.statusId);
    const listName = listNames.get(task.listId);
    if (!status || listName === undefined) return [];
    return [
      {
        task,
        status,
        listName,
        tags: byTag.get(task.id) ?? [],
        parentTitle:
          task.parentTaskId === null
            ? undefined
            : byTask.get(task.parentTaskId)?.title,
      },
    ];
  });
}

export function workDates(now: Date, timeZone: string) {
  const formatter = new Intl.DateTimeFormat("en-US", {
    timeZone,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
  });
  function localDay(value: Date) {
    const parts = new Map(
      formatter.formatToParts(value).map(({ type, value }) => [type, value]),
    );
    return `${parts.get("year")}-${parts.get("month")}-${parts.get("day")}`;
  }
  const today = localDay(now);
  function offset(days: number) {
    const date = new Date(`${today}T00:00:00Z`);
    date.setUTCDate(date.getUTCDate() + days);
    return date.toISOString().slice(0, 10);
  }
  return {
    today,
    upcomingEnd: offset(7),
    completedStart: offset(-6),
    localDay,
  };
}

type WorkDates = ReturnType<typeof workDates>;

function matchesDeadline(
  due: string | null,
  deadline: Deadline,
  dates: WorkDates,
) {
  if (deadline === "unscheduled") return due === null;
  if (due === null) return false;
  if (deadline === "today") return due === dates.today;
  if (deadline === "overdue") return due < dates.today;
  return due > dates.today && due <= dates.upcomingEnd;
}

export function matchesWork(
  row: CatalogTask,
  bucket: WorkBucket,
  dates: WorkDates,
) {
  const { task, status } = row;
  if (bucket === "completed") {
    if (status.category !== "done" || task.completedAt === null) return false;
    const completedDay = dates.localDay(new Date(task.completedAt));
    return completedDay >= dates.completedStart && completedDay <= dates.today;
  }
  if (bucket === "in_progress") return status.category === "active";
  if (status.category === "done" || status.category === "closed") return false;
  return matchesDeadline(task.dueDate, bucket, dates);
}

const priorityRank: Record<Priority, number> = {
  urgent: 0,
  high: 1,
  normal: 2,
  low: 3,
  none: 4,
};

function compareTasks(a: Task, b: Task, sort: Sort) {
  switch (sort) {
    case "due": {
      if (a.dueDate === null) return b.dueDate === null ? 0 : 1;
      if (b.dueDate === null) return -1;
      return a.dueDate.localeCompare(b.dueDate);
    }
    case "priority":
      return priorityRank[a.priority] - priorityRank[b.priority];
    case "title":
      return a.title.localeCompare(b.title, undefined, {
        sensitivity: "base",
        numeric: true,
      });
    case "updated":
      return b.updatedAt.localeCompare(a.updatedAt);
  }
}

export function filterCatalog(
  rows: CatalogTask[],
  filters: Filters,
  dates: WorkDates,
) {
  const terms = filters.search
    .trim()
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean);
  return rows
    .filter((row) => {
      const { task, status, tags } = row;
      if (filters.listId !== null && task.listId !== filters.listId)
        return false;
      if (filters.category && status.category !== filters.category)
        return false;
      if (filters.priority && task.priority !== filters.priority) return false;
      if (
        filters.tagId !== null &&
        !tags.some(({ tagId }) => tagId === filters.tagId)
      )
        return false;
      if (
        filters.deadline &&
        !matchesDeadline(task.dueDate, filters.deadline, dates)
      )
        return false;
      if (!terms.length) return true;
      const searchable = [
        task.title,
        task.description,
        row.listName,
        ...tags.map(({ name }) => name),
      ]
        .join(" ")
        .toLowerCase();
      return terms.every((term) => searchable.includes(term));
    })
    .sort(
      (first, second) =>
        compareTasks(first.task, second.task, filters.sort) ||
        first.task.id - second.task.id,
    );
}
