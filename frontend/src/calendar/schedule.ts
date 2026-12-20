import type { EventInput } from "@fullcalendar/core";
import { DateTime } from "luxon";
import { rrulestr } from "rrule";
import type { Entry, Point } from "./api";
import { calendarEvents } from "../projects/advanced/calendar";
import type { Task } from "../projects/tasks/tasks";

export function value(p?: Point) {
  return p?.date ?? p?.dateTime;
}
function stamp(s: string) {
  return s.length === 10 ? s : DateTime.fromISO(s).toUTC().toISO();
}
function exception(source: number, master: string, original: string) {
  return JSON.stringify([source, master, stamp(original)]);
}
export interface Occurrence {
  start: string;
  end: string;
}

function wall(d: DateTime) {
  return d.toUTC(0, { keepLocalTime: true }).toJSDate();
}
function inZone(date: Date, zone: string) {
  return DateTime.fromJSDate(date, { zone: "utc" }).setZone(zone, {
    keepLocalTime: true,
  });
}

function recurrenceSet(rules: string[], first: DateTime, zone: string) {
  const floating = (s: string) =>
    DateTime.fromISO(s, { zone }).toFormat("yyyyMMdd'T'HHmmss");
  const normalized = rules.map((line) => {
    if (
      /FREQ=(SECONDLY|MINUTELY)/i.test(line) ||
      /INTERVAL=0(?:;|$)/i.test(line)
    ) {
      throw new Error("Unsupported repeat interval.");
    }
    if (/^(EXDATE|RDATE)/.test(line)) {
      const [key, dates] = line.split(":");
      const type = key.split(";")[0];
      return (
        type +
        ":" +
        dates
          .split(",")
          .map((date) => (date.endsWith("Z") ? floating(date) : date))
          .join(",")
      );
    }
    return line.replace(
      /UNTIL=(\d{8}T\d{6}Z)/g,
      (_, s) => "UNTIL=" + floating(s),
    );
  });
  return rrulestr(
    ["DTSTART:" + first.toFormat("yyyyMMdd'T'HHmmss"), ...normalized].join(
      "\n",
    ),
    { forceset: true },
  );
}

export function remainingRules(e: Entry, original: string) {
  const rules = e.body.recurrence ?? [];
  const zone = e.body.start?.timeZone ?? "utc";
  const first = DateTime.fromISO(value(e.body.start)!, { zone });
  const before = DateTime.fromISO(original, { zone }).minus({ seconds: 1 });
  return rules.map((rule) =>
    rule.replace(/COUNT=(\d+)/, (_, count) => {
      const used = recurrenceSet([rule], first, zone).between(
        wall(first),
        wall(before),
        true,
      ).length;
      return "COUNT=" + Math.max(1, Number(count) - used);
    }),
  );
}

export function occurrences(e: Entry, from: string, to: string): Occurrence[] {
  const b = e.body,
    start = value(b.start),
    end = value(b.end);
  if (!start || !end || e.action === "delete" || b.status === "cancelled")
    return [];
  if (!b.recurrence?.length) return [{ start, end }];
  const allDay = !!b.start?.date;
  const zone = b.start?.timeZone ?? "utc";
  const first = DateTime.fromISO(start, { zone }),
    last = DateTime.fromISO(end, { zone });
  const duration = last.diff(first, allDay ? "days" : "milliseconds");
  const set = recurrenceSet(b.recurrence, first, zone);
  const dates = set.between(
    wall(DateTime.fromISO(from, { zone }).minus(duration).minus({ days: 1 })),
    wall(DateTime.fromISO(to, { zone }).plus({ days: 1 })),
    true,
  );
  const show = (d: DateTime) => (allDay ? d.toISODate() : d.toISO())!;
  return dates.map((d) => {
    const date = inZone(d, zone);
    return { start: show(date), end: show(date.plus(duration)) };
  });
}
export function schedule(
  entries: Entry[],
  tasks: Task[],
  list: number | null,
  hidden: Set<number>,
  from: string,
  to: string,
  report?: (message: string) => void,
): EventInput[] {
  const result: EventInput[] = [];
  const exceptions = new Set<string>();
  for (const e of entries) {
    const b = e.body;
    const series = b._instance?.series ?? b.recurringEventId,
      original = b._instance?.original ?? value(b.originalStartTime);
    if (series && original)
      exceptions.add(exception(e.sourceId, series, original));
  }
  const available = new Map(tasks.map((t) => [t.id, t]));
  const deadlines = new Map(
    entries
      .filter((e) => e.kind === "deadline" && e.action !== "delete")
      .map((e) => [e.taskId, e]),
  );
  for (const [date, items] of calendarEvents(tasks, list)) {
    for (const { task, kind } of items) {
      const linked = kind === "Starts" ? undefined : deadlines.get(task.id);
      result.push({
        id: "task-" + task.id + "-" + date,
        title: kind + " · " + task.title,
        start: date,
        allDay: true,
        classNames: ["task-date", linked?.pending ? "is-pending" : "is-saved"],
        extendedProps: { task },
      });
    }
  }
  for (const e of entries) {
    if (hidden.has(e.sourceId)) continue;
    const task = e.taskId ? available.get(e.taskId) : undefined;
    if (
      task &&
      (e.kind === "deadline" || (list !== null && task.listId !== list))
    )
      continue;
    if (!task && e.taskId && list !== null) continue;
    let times: Occurrence[];
    try {
      times = occurrences(e, from, to);
    } catch (error) {
      if (!report) throw error;
      report(
        "Could not expand " +
          (e.body.summary || "a recurring event") +
          ". " +
          String(error),
      );
      continue;
    }
    for (const time of times) {
      if (exceptions.has(exception(e.sourceId, e.googleEventId, time.start)))
        continue;
      result.push({
        id: e.id + "-" + time.start,
        title: e.body.summary || "Busy",
        ...time,
        allDay: !!e.body.start?.date,
        classNames: [
          e.kind === "session" ? "work-session" : "google-meeting",
          e.pending ? "is-pending" : "is-saved",
        ],
        extendedProps: { entry: e, time },
      });
    }
  }
  return result;
}
