import { describe, expect, it } from "vitest";
import type { Status } from "../organization";
import type { Task } from "../tasks/tasks";
import {
  defaultFilters,
  filterCatalog,
  matchesWork,
  workDates,
  type CatalogTask,
} from "./catalog";

function row(
  id: number,
  fields: Partial<Task> = {},
  category: Status["category"] = "open",
): CatalogTask {
  return {
    task: {
      id,
      listId: 1,
      statusId: 1,
      title: `Task ${id}`,
      description: "",
      priority: "none",
      parentTaskId: null,
      startDate: null,
      dueDate: null,
      createdAt: "2026-12-18T00:00:00Z",
      updatedAt: "2026-12-18T00:00:00Z",
      completedAt: null,
      archivedAt: null,
      estimateMinutes: null,
      recurrence: null,
      ...fields,
    },
    status: {
      id: 1,
      listId: 1,
      category,
      name: "Workflow status",
      position: 0,
    },
    listName: "Editorial",
    tags: [],
  };
}

describe("My Work", () => {
  it("uses the selected zone to classify calendar days", () => {
    const now = new Date("2026-12-19T01:00:00Z");
    const manila = workDates(now, "Asia/Manila");
    const losAngeles = workDates(now, "America/Los_Angeles");
    const due = row(1, { dueDate: "2026-12-18" });
    expect(matchesWork(due, "overdue", manila)).toBe(true);
    expect(matchesWork(due, "today", losAngeles)).toBe(true);
    expect(matchesWork(due, "overdue", losAngeles)).toBe(false);
  });

  it("excludes completed and closed tasks from upcoming and tracks recent completion locally", () => {
    const dates = workDates(
      new Date("2026-12-19T23:00:00Z"),
      "America/Los_Angeles",
    );
    const done = row(
      1,
      { dueDate: "2026-12-20", completedAt: "2026-12-19T05:00:00Z" },
      "done",
    );
    const closed = row(2, { dueDate: "2026-12-20" }, "closed");
    const active = row(3, { dueDate: "2026-12-26" }, "active");
    expect(matchesWork(done, "completed", dates)).toBe(true);
    expect(matchesWork(done, "upcoming", dates)).toBe(false);
    expect(matchesWork(closed, "upcoming", dates)).toBe(false);
    expect(matchesWork(active, "upcoming", dates)).toBe(true);
    expect(
      matchesWork(row(4, { dueDate: "2026-12-27" }), "upcoming", dates),
    ).toBe(false);
  });
});

describe("Everything", () => {
  it("combines text, List, tag, status and priority filters and sorts undated tasks last", () => {
    const dates = workDates(new Date("2026-12-19T23:00:00Z"), "UTC");
    const urgent = row(
      1,
      {
        title: "Homepage",
        description: "Review launch assets",
        priority: "urgent",
      },
      "active",
    );
    urgent.tags.push({ taskId: 1, tagId: 5, name: "Design" });
    const dated = row(2, { dueDate: "2026-12-20", priority: "high" }, "active");
    const other = row(
      3,
      { listId: 2, title: "Homepage launch", priority: "urgent" },
      "active",
    );
    expect(
      filterCatalog(
        [urgent, dated, other],
        {
          ...defaultFilters(1),
          search: "launch DESIGN",
          priority: "urgent",
          tagId: 5,
          category: "active",
        },
        dates,
      ).map(({ task }) => task.id),
    ).toEqual([1]);
    expect(
      filterCatalog([urgent, dated], defaultFilters(), dates).map(
        ({ task }) => task.id,
      ),
    ).toEqual([2, 1]);
  });
});
