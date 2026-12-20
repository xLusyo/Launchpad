export type Kind = "space" | "folder" | "list";
import type { SpaceAppearance } from "./spaceAppearance";
import type { WorkBucket } from "./catalog/catalog";

export type ProjectShortcut = "search" | "everything" | "my-work" | "calendar";
export type ProjectSelection =
  number | "archive" | "everything" | "my-work" | "calendar" | null;
export type ProjectNavigation =
  | { target: "overview" | "archive" | "new-space" }
  | { target: "new-list"; spaceId: number }
  | { target: ProjectShortcut; bucket?: WorkBucket }
  | { target: "item"; itemId: number };

export interface Item {
  id: number;
  kind: Kind;
  name: string;
  parentId: number | null;
  archivedAt: string | null;
  appearance?: SpaceAppearance;
}

export interface Status {
  id: number;
  listId: number;
  name: string;
  category: "open" | "active" | "done" | "closed";
  position: number;
}

export interface Organization {
  items: Item[];
  statuses: Status[];
  favoriteIds: number[];
  companyLinks: {
    itemId: number;
    companyId: number;
    name: string;
    archived: boolean;
  }[];
}

export type StatusChange =
  | { action: "add"; name: string; category: Status["category"] }
  | {
      action: "edit";
      statusId: number;
      name: string;
      category: Status["category"];
    }
  | { action: "move"; statusId: number; direction: "up" | "down" }
  | { action: "remove"; statusId: number };

export type Move = {
  action: "move";
  id: number;
  parentId: number | null;
  beforeId: number | null;
};

export type Change =
  | Move
  | {
      action: "create";
      kind: Kind;
      name: string;
      parentId: number | null;
      appearance?: SpaceAppearance;
    }
  | { action: "rename"; id: number; name: string; appearance?: SpaceAppearance }
  | { action: "favorite"; id: number; isFavorite: boolean }
  | { action: "customize_status"; listId: number; update: StatusChange }
  | { action: "archive" | "restore"; id: number };

export const kindLabel: Record<Kind, string> = {
  space: "Space",
  folder: "Folder",
  list: "List",
};

export function buildTree(items: Item[]) {
  const byId = new Map(items.map((item) => [item.id, item]));

  function lineage(id: number): Item[] {
    const item = byId.get(id);
    if (!item) return [];
    return item.parentId === null ? [item] : [...lineage(item.parentId), item];
  }

  const active = items.filter((item) =>
    lineage(item.id).every((ancestor) => ancestor.archivedAt === null),
  );
  const children = new Map<number | null, Item[]>();
  for (const item of active) {
    const siblings = children.get(item.parentId) ?? [];
    siblings.push(item);
    children.set(item.parentId, siblings);
  }
  return { byId, active, children, lineage };
}

export function canPlace(kind: Kind, parent: Item | undefined): boolean {
  if (kind === "space") return parent === undefined;
  if (kind === "folder") return parent?.kind === "space";
  return parent?.kind === "space" || parent?.kind === "folder";
}

export type DropZone = "before" | "inside" | "after";

export function dropMove(
  source: Item,
  target: Item,
  zone: DropZone,
  tree: ReturnType<typeof buildTree>,
): Move | null {
  if (source.id === target.id) return null;
  const parentId = zone === "inside" ? target.id : target.parentId;
  const parent = parentId === null ? undefined : tree.byId.get(parentId);
  if (!canPlace(source.kind, parent)) return null;

  let beforeId = null;
  if (zone === "before") beforeId = target.id;
  if (zone === "after") {
    const siblings = (tree.children.get(parentId) ?? []).filter(
      (item) => item.id !== source.id,
    );
    beforeId =
      siblings[siblings.findIndex((item) => item.id === target.id) + 1]?.id ??
      null;
  }
  return { action: "move", id: source.id, parentId, beforeId };
}
