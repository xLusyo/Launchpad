import { describe, expect, it } from "vitest";
import type { CatalogTask } from "../projects/catalog/catalog";
import { buildTree, type Item, type Status } from "../projects/organization";
import { summarizeSpaces } from "./dashboard";

function item(id: number, kind: Item["kind"], parentId: number | null): Item {
  return { id, kind, parentId, name: "Item " + id, archivedAt: null };
}

function row(listId: number, category: Status["category"]): CatalogTask {
  return {
    status: { id: 1, listId, name: "Status", category, position: 0 },
    listName: "List " + listId,
    tags: [],
    task: {
      id: 1,
      listId,
      title: "Review",
      statusId: 1,
      parentTaskId: null,
      description: "",
      priority: "none",
      startDate: null,
      dueDate: null,
      archivedAt: null,
      completedAt: null,
      estimateMinutes: null,
      recurrence: null,
      createdAt: "2026-12-18T00:00:00Z",
      updatedAt: "2026-12-18T00:00:00Z",
    },
  };
}

describe("dashboard project spaces", () => {
  it("counts open and active tasks across direct and nested lists in their own spaces", () => {
    const tree = buildTree([
      item(1, "space", null),
      item(2, "folder", 1),
      item(3, "list", 2),
      item(4, "list", 1),
      item(5, "space", null),
      item(6, "list", 5),
      item(7, "space", null),
    ]);
    const rows = [
      row(3, "open"),
      row(4, "active"),
      row(4, "closed"),
      row(3, "done"),
      row(6, "open"),
    ];
    expect(summarizeSpaces(tree, rows)).toMatchObject([
      { id: 1, lists: 2, open: 2 },
      { id: 5, lists: 1, open: 1 },
      { id: 7, lists: 0, open: 0 },
    ]);
  });

  it("excludes archived spaces and lists under archived folders", () => {
    const archivedAt = "2026-12-20T00:00:00Z";
    const tree = buildTree([
      item(1, "space", null),
      { ...item(2, "folder", 1), archivedAt },
      item(3, "list", 2),
      { ...item(4, "space", null), archivedAt },
      item(5, "list", 4),
    ]);
    expect(
      summarizeSpaces(tree, [row(3, "active"), row(5, "open")]),
    ).toMatchObject([{ id: 1, lists: 0, open: 0 }]);
  });
});
