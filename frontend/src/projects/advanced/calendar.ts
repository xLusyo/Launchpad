import type { Task } from "../tasks/tasks";

export function monthOffset(month: string, delta: number) {
  const day = new Date(`${month}-01T00:00:00Z`);
  day.setUTCMonth(day.getUTCMonth() + delta);
  return day.toISOString().slice(0, 7);
}

export function calendarDays(month: string, weekStartsOn: 0 | 1) {
  const first = new Date(`${month}-01T00:00:00Z`);
  const last = new Date(`${monthOffset(month, 1)}-01T00:00:00Z`);
  last.setUTCDate(0);
  const leading = (first.getUTCDay() - weekStartsOn + 7) % 7;
  const cells = Math.ceil((last.getUTCDate() + leading) / 7) * 7;
  return Array.from({ length: cells }, (_, index) => {
    const day = new Date(first);
    day.setUTCDate(1 + index - leading);
    const iso = day.toISOString().slice(0, 10);
    return { iso, number: day.getUTCDate(), inMonth: iso.startsWith(month) };
  });
}

export type CalendarEvent = {
  task: Task;
  kind: "Starts" | "Due" | "Starts and due";
};

export function calendarEvents(tasks: Task[], listId: number | null) {
  const days = new Map<string, CalendarEvent[]>();
  function add(date: string, event: CalendarEvent) {
    const events = days.get(date) ?? [];
    events.push(event);
    days.set(date, events);
  }
  for (const task of tasks) {
    if (listId !== null && task.listId !== listId) continue;
    if (task.startDate && task.startDate === task.dueDate) {
      add(task.startDate, { task, kind: "Starts and due" });
    } else {
      if (task.startDate) add(task.startDate, { task, kind: "Starts" });
      if (task.dueDate) add(task.dueDate, { task, kind: "Due" });
    }
  }
  return days;
}
