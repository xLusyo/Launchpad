<script setup lang="ts">
import {
  computed,
  nextTick,
  onDeactivated,
  onUnmounted,
  ref,
  shallowRef,
} from "vue";
import { PanelRightClose, PanelRightOpen } from "lucide-vue-next";
import type { Preferences } from "../../time";
import type { Status } from "../organization";
import { planCardMove } from "./board";
import TaskCard from "./TaskCard.vue";
import TaskMoveForm from "./TaskMoveForm.vue";
import TaskQuickAdd from "./TaskQuickAdd.vue";
import type { ApplyTaskChange, MoveTask, Task } from "./tasks";
import "./board.css";

const props = defineProps<{
  statuses: Status[];
  rootsByStatus: Map<number, Task[]>;
  childrenByParent: Map<number, Task[]>;
  dateFormat: Preferences["dateFormat"];
  busy: boolean;
  error: string;
  apply: ApplyTaskChange;
}>();
const emit = defineEmits<{ open: [id: number]; "clear-error": [] }>();

const board = ref<HTMLElement>();
const collapsed = ref(new Set<number>());
const moveTask = shallowRef<Task>();
const drop = shallowRef<MoveTask>();
const draggingId = ref<number>();
const doneStatuses = computed(
  () =>
    new Set(
      props.statuses
        .filter(({ category }) => category === "done")
        .map(({ id }) => id),
    ),
);

let pointer:
  | {
      task: Task;
      id: number;
      startX: number;
      startY: number;
      x: number;
      y: number;
    }
  | undefined;
let scrollFrame = 0;

function toggleColumn(id: number) {
  if (collapsed.value.has(id)) collapsed.value.delete(id);
  else collapsed.value.add(id);
}

function startDrag(task: Task, event: PointerEvent) {
  if (props.busy || pointer || !event.isPrimary || event.button !== 0) return;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  pointer = {
    task,
    id: event.pointerId,
    startX: event.clientX,
    startY: event.clientY,
    x: event.clientX,
    y: event.clientY,
  };
}

function moveAtPointer() {
  const current = pointer;
  if (!current || draggingId.value === undefined || !board.value || props.busy)
    return;
  const column = document
    .elementFromPoint(current.x, current.y)
    ?.closest<HTMLElement>("[data-board-status]");
  if (!column || !board.value.contains(column)) return;

  const statusId = Number(column.dataset.boardStatus);
  const cards = Array.from(
    column.querySelectorAll<HTMLElement>("[data-card-id]"),
  );
  const before = cards.find((card) => {
    if (Number(card.dataset.cardId) === current.task.id) return false;
    const bounds = card.getBoundingClientRect();
    return current.y < bounds.top + bounds.height / 2;
  });
  const beforeId = before ? Number(before.dataset.cardId) : null;
  return (
    planCardMove(current.task, statusId, beforeId, props.rootsByStatus) ??
    undefined
  );
}

function scrollWhileDragging() {
  scrollFrame = 0;
  if (!board.value || !pointer || draggingId.value === undefined) return;

  const rect = board.value.getBoundingClientRect();
  const workspace = board.value.closest<HTMLElement>(".project-content");
  const viewport = workspace?.getBoundingClientRect();
  const x = pointer.x;
  const y = pointer.y;
  const top = Math.max(rect.top, viewport?.top ?? rect.top);
  const bottom = Math.min(rect.bottom, viewport?.bottom ?? rect.bottom);
  if (x >= rect.left && x <= rect.right && y >= top && y <= bottom) {
    const edge = 42;
    const previousX = board.value.scrollLeft;
    const previousY = workspace?.scrollTop;
    if (x < rect.left + edge) board.value.scrollLeft -= 12;
    if (x > rect.right - edge) board.value.scrollLeft += 12;
    if (workspace && viewport) {
      if (y < viewport.top + edge) workspace.scrollTop -= 12;
      if (y > viewport.bottom - edge) workspace.scrollTop += 12;
    }
    if (
      board.value.scrollLeft !== previousX ||
      workspace?.scrollTop !== previousY
    ) {
      drop.value = moveAtPointer();
    }
  }
  scrollFrame = requestAnimationFrame(scrollWhileDragging);
}

function hover(event: PointerEvent) {
  if (!pointer || pointer.id !== event.pointerId) return;
  pointer.x = event.clientX;
  pointer.y = event.clientY;
  if (draggingId.value === undefined) {
    if (Math.hypot(pointer.x - pointer.startX, pointer.y - pointer.startY) < 5)
      return;
    draggingId.value = pointer.task.id;
    scrollFrame = requestAnimationFrame(scrollWhileDragging);
  }
  drop.value = moveAtPointer();
}

function clearDrag() {
  cancelAnimationFrame(scrollFrame);
  scrollFrame = 0;
  pointer = undefined;
  draggingId.value = undefined;
  drop.value = undefined;
}

function cancelDrag(event: PointerEvent) {
  if (pointer?.id === event.pointerId) clearDrag();
}

function endDrag(event: PointerEvent) {
  if (pointer?.id !== event.pointerId) return;
  pointer.x = event.clientX;
  pointer.y = event.clientY;
  const move = moveAtPointer();
  clearDrag();
  if (move) void persistMove(move);
}

function openMove(task: Task) {
  emit("clear-error");
  moveTask.value = task;
}

function closeMove() {
  moveTask.value = undefined;
  emit("clear-error");
}

async function persistMove(change: MoveTask) {
  if (!(await props.apply(change))) return;
  if (moveTask.value) closeMove();
  collapsed.value.delete(change.statusId);
  await nextTick();
  const title = board.value?.querySelector<HTMLButtonElement>(
    `[data-card-id="${change.taskId}"] .task-card-title`,
  );
  title?.focus({ preventScroll: true });
  title?.scrollIntoView({ block: "nearest", inline: "nearest" });
}

onDeactivated(clearDrag);
onUnmounted(clearDrag);
</script>

<template>
  <div
    ref="board"
    class="task-board"
    :class="{ 'task-board-dragging': draggingId !== undefined }"
    @pointermove="hover"
    @pointerup="endDrag"
    @pointercancel="cancelDrag"
    @lostpointercapture="cancelDrag"
    @keydown.esc="clearDrag"
  >
    <section
      v-for="status in statuses"
      :key="status.id"
      class="task-board-column"
      :data-board-status="status.id"
      :data-collapsed="collapsed.has(status.id)"
      :data-drop-column="drop?.statusId === status.id || undefined"
      :aria-label="status.name"
    >
      <h2>
        <button
          type="button"
          class="task-board-column-toggle"
          :aria-expanded="!collapsed.has(status.id)"
          @click="toggleColumn(status.id)"
        >
          <span class="status-dot" :data-category="status.category"></span>
          <span class="task-board-status">{{ status.name }}</span>
          <span class="task-count">{{
            rootsByStatus.get(status.id)?.length ?? 0
          }}</span>
          <PanelRightOpen v-if="collapsed.has(status.id)" aria-hidden="true" />
          <PanelRightClose v-else aria-hidden="true" />
        </button>
      </h2>
      <template v-if="!collapsed.has(status.id)">
        <ul
          class="task-board-cards"
          :data-drop-end="
            (drop?.statusId === status.id && drop.beforeTaskId === null) ||
            undefined
          "
        >
          <li
            v-for="task in rootsByStatus.get(status.id)"
            :key="task.id"
            :data-card-id="task.id"
            :data-drag-source="draggingId === task.id || undefined"
            :data-drop-before="drop?.beforeTaskId === task.id || undefined"
          >
            <TaskCard
              :task="task"
              :busy="busy"
              :date-format="dateFormat"
              :children="childrenByParent.get(task.id) ?? []"
              :done-statuses="doneStatuses"
              @open="emit('open', task.id)"
              @move="openMove(task)"
              @drag="startDrag(task, $event)"
            />
          </li>
        </ul>
        <TaskQuickAdd
          :status-id="status.id"
          :status-name="status.name"
          :busy="busy"
          :apply="apply"
        />
      </template>
    </section>
  </div>
  <TaskMoveForm
    v-if="moveTask"
    :task="moveTask"
    :statuses="statuses"
    :roots-by-status="rootsByStatus"
    :busy="busy"
    :error="error"
    @close="closeMove"
    @move="persistMove"
  />
</template>
