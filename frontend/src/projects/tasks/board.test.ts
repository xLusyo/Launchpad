import { describe, expect, it } from "vitest";
import { planCardMove } from "./board";
import type { Task } from "./tasks";

function task(id: number, statusId: number): Task {
  return {
    id,
    listId: 1,
    statusId,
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
  };
}

describe("Board placement", () => {
  const first = task(1, 1);
  const second = task(2, 1);
  const third = task(3, 2);
  const columns = new Map([
    [1, [first, second]],
    [2, [third]],
  ]);

  it("moves before a card in another column or appends to an empty column", () => {
    expect(planCardMove(first, 2, third.id, columns)).toEqual({
      action: "move",
      taskId: 1,
      statusId: 2,
      beforeTaskId: 3,
    });
    expect(planCardMove(first, 3, null, columns)?.statusId).toBe(3);
  });

  it("supports reordering within a column and ignores unchanged placements", () => {
    expect(planCardMove(second, 1, first.id, columns)?.beforeTaskId).toBe(1);
    expect(planCardMove(first, 1, null, columns)?.beforeTaskId).toBeNull();
    expect(planCardMove(first, 1, second.id, columns)).toBeNull();
    expect(planCardMove(second, 1, null, columns)).toBeNull();
  });

  it("rejects the source itself and anchors outside the destination", () => {
    expect(planCardMove(first, 1, first.id, columns)).toBeNull();
    expect(planCardMove(first, 2, second.id, columns)).toBeNull();
  });
});
