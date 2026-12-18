import { describe, expect, it } from "vitest";
import { buildTree, dropMove, type Item } from "./organization";

const space: Item = {
  id: 1,
  kind: "space",
  parentId: null,
  name: "Work",
  archivedAt: null,
};
const folder: Item = {
  id: 2,
  kind: "folder",
  parentId: 1,
  name: "Clients",
  archivedAt: null,
};
const list: Item = {
  id: 3,
  kind: "list",
  parentId: 2,
  name: "Website",
  archivedAt: null,
};
const second: Item = { ...list, id: 4, name: "Support" };
const third: Item = { ...list, id: 5, name: "Launch" };

describe("project organization", () => {
  it("hides descendants of an archived Space and retains their original path", () => {
    const tree = buildTree([
      { ...space, archivedAt: "2026-12-18" },
      folder,
      list,
    ]);
    expect(tree.active).toEqual([]);
    expect(tree.lineage(list.id).map(({ name }) => name)).toEqual([
      "Work",
      "Clients",
      "Website",
    ]);
  });

  it("translates a drop after a sibling into placement before the next sibling", () => {
    const tree = buildTree([space, folder, list, second, third]);
    expect(dropMove(list, second, "after", tree)).toEqual({
      action: "move",
      id: list.id,
      parentId: folder.id,
      beforeId: third.id,
    });
  });

  it("allows a List to drop into a Space and rejects a Folder inside a List", () => {
    const tree = buildTree([space, folder, list]);
    expect(dropMove(list, space, "inside", tree)?.parentId).toBe(space.id);
    expect(dropMove(folder, list, "inside", tree)).toBeNull();
    expect(dropMove(list, list, "before", tree)).toBeNull();
  });
});
