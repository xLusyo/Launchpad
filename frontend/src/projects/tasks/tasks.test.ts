import { describe, expect, it } from "vitest";
import { formatTaskDate, organizeTasks, type Task } from "./tasks";

function task(
  id: number,
  statusId: number,
  parentTaskId: number | null = null,
): Task {
  return {
    id,
    listId: 1,
    title: `Task ${id}`,
    description: "",
    statusId,
    priority: "none",
    startDate: null,
    dueDate: null,
    parentTaskId,
    createdAt: "2026-12-18T00:00:00Z",
    updatedAt: "2026-12-18T00:00:00Z",
    completedAt: null,
    archivedAt: null,
    estimateMinutes: null,
    recurrence: null,
  };
}

describe("List view", () => {
  it("groups top-level tasks by status and keeps subtasks with their parent", () => {
    const first = task(1, 1);
    const second = task(2, 2);
    const child = task(3, 2, 1);
    const { rootsByStatus, childrenByParent } = organizeTasks([
      first,
      second,
      child,
    ]);

    expect(rootsByStatus.get(1)).toEqual([first]);
    expect(rootsByStatus.get(2)).toEqual([second]);
    expect(childrenByParent.get(1)).toEqual([child]);
  });

  it("hides descendants of archived tasks and lists independently archived tasks", () => {
    const parent = { ...task(1, 1), archivedAt: "2026-12-18T00:00:00Z" };
    const child = task(2, 1, 1);
    const archivedChild = {
      ...task(3, 1, 1),
      archivedAt: "2026-12-18T00:00:00Z",
    };
    const { rootsByStatus, childrenByParent, archived } = organizeTasks([
      parent,
      child,
      archivedChild,
    ]);

    expect(rootsByStatus.size).toBe(0);
    expect(childrenByParent.size).toBe(0);
    expect(archived.map(({ id }) => id)).toEqual([3, 1]);
  });

  it("formats a date-only deadline without shifting its calendar day", () => {
    expect(formatTaskDate("2028-02-29", "long")).toBe("February 29, 2028");
  });
});
