import { describe, expect, it } from "vitest";
import { occurrences, schedule, remainingRules } from "./schedule";
import type { Entry } from "./api";
import type { Task } from "../projects/tasks/tasks";

const meeting: Entry = {
  id: 1,
  revision: 1,
  sourceId: 1,
  googleEventId: "weekly",
  body: {
    summary: "Sync",
    start: {
      dateTime: "2027-03-07T10:00:00-05:00",
      timeZone: "America/New_York",
    },
    end: {
      dateTime: "2027-03-07T11:00:00-05:00",
      timeZone: "America/New_York",
    },
    recurrence: ["RRULE:FREQ=WEEKLY;COUNT=3"],
  },
  pending: null,
  action: null,
  remoteJson: null,
  kind: null,
  taskId: null,
  lastError: null,
};

describe("unified calendar", () => {
  it("keeps local wall time across daylight saving", () => {
    expect(
      occurrences(meeting, "2027-03-01", "2027-04-01").map((t) => t.start),
    ).toEqual([
      "2027-03-07T10:00:00.000-05:00",
      "2027-03-14T10:00:00.000-04:00",
      "2027-03-21T10:00:00.000-04:00",
    ]);
  });
  it("preserves the remaining count when splitting a bounded series", () => {
    expect(remainingRules(meeting, "2027-03-14T10:00:00-04:00")).toEqual([
      "RRULE:FREQ=WEEKLY;COUNT=2",
    ]);
  });
  it("interprets UTC exclusion dates in the original meeting zone", () => {
    const event = {
      ...meeting,
      body: {
        ...meeting.body,
        recurrence: ["RRULE:FREQ=WEEKLY;COUNT=3", "EXDATE:20270314T140000Z"],
      },
    };
    expect(
      occurrences(event, "2027-03-01", "2027-04-01").map((i) =>
        i.start.slice(0, 10),
      ),
    ).toEqual(["2027-03-07", "2027-03-21"]);
  });
  it("replaces a moved occurrence and hides a cancelled instance", () => {
    const moved = {
      ...meeting,
      id: 2,
      googleEventId: "moved",
      body: {
        summary: "Moved",
        recurringEventId: "weekly",
        originalStartTime: { dateTime: "2027-03-14T14:00:00Z" },
        start: { dateTime: "2027-03-15T14:00:00Z" },
        end: { dateTime: "2027-03-15T15:00:00Z" },
      },
    };
    const cancelled = {
      ...meeting,
      id: 3,
      googleEventId: "cancel",
      body: {
        status: "cancelled",
        recurringEventId: "weekly",
        originalStartTime: { dateTime: "2027-03-21T14:00:00Z" },
      },
    };
    expect(
      schedule(
        [meeting, moved, cancelled],
        [],
        null,
        new Set(),
        "2027-03-01",
        "2027-04-01",
      ).map((e) => e.title),
    ).toEqual(["Sync", "Moved"]);
  });
  it("shows each linked deadline once and keeps work sessions independent", () => {
    const task = {
      id: 2,
      listId: 8,
      dueDate: "2027-03-07",
      title: "Proposal",
    } as Task;
    const deadline = { ...meeting, taskId: 2, kind: "deadline" as const };
    const session = {
      ...meeting,
      id: 4,
      taskId: 2,
      kind: "session" as const,
      body: { ...meeting.body, recurrence: [] },
    };
    const items = (list: number | null) =>
      schedule(
        [deadline, session],
        [task],
        list,
        new Set(),
        "2027-03-01",
        "2027-04-01",
      );
    expect(items(null)).toHaveLength(2);
    expect(items(7)).toHaveLength(0);
    expect(items(8)[0].allDay).toBe(true);
  });
  it("treats all-day ends as exclusive", () => {
    const event = {
      ...meeting,
      body: {
        start: { date: "2027-03-13" },
        end: { date: "2027-03-14" },
        recurrence: ["RRULE:FREQ=DAILY;COUNT=2"],
      },
    };
    expect(occurrences(event, "2027-03-01", "2027-04-01")[1]).toEqual({
      start: "2027-03-14",
      end: "2027-03-15",
    });
  });
});
