import type { MoveTask, Task } from "./tasks";

export function planCardMove(
  task: Task,
  statusId: number,
  beforeTaskId: number | null,
  cardsByStatus: Map<number, Task[]>,
): MoveTask | null {
  const destination = cardsByStatus.get(statusId) ?? [];
  if (
    beforeTaskId !== null &&
    (beforeTaskId === task.id ||
      !destination.some((card) => card.id === beforeTaskId))
  ) {
    return null;
  }

  if (task.statusId === statusId) {
    const currentIndex = destination.findIndex((card) => card.id === task.id);
    const nextId = destination[currentIndex + 1]?.id ?? null;
    if (nextId === beforeTaskId) return null;
  }

  return { action: "move", taskId: task.id, statusId, beforeTaskId };
}
