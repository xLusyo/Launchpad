import type { CatalogTask } from "../projects/catalog/catalog";
import type { buildTree } from "../projects/organization";

export function isOpen({ status }: CatalogTask) {
  return status.category === "open" || status.category === "active";
}

export function summarizeSpaces(
  tree: ReturnType<typeof buildTree>,
  rows: CatalogTask[],
) {
  const spaces = (tree.children.get(null) ?? []).map((space) => ({
    ...space,
    open: 0,
    lists: 0,
  }));
  const byId = new Map(spaces.map((space) => [space.id, space]));
  const byList = new Map<number, (typeof spaces)[number]>();
  for (const item of tree.active) {
    if (item.kind !== "list") continue;
    const space = byId.get(tree.lineage(item.id)[0].id);
    if (!space) continue;
    space.lists++;
    byList.set(item.id, space);
  }
  for (const row of rows) {
    const space = byList.get(row.task.listId);
    if (space && isOpen(row)) space.open++;
  }
  return spaces;
}
