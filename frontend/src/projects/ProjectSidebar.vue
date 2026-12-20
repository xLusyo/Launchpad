<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Archive, Plus, Star } from "lucide-vue-next";
import SpaceIcon from "./SpaceIcon.vue";
import ProjectTree from "./ProjectTree.vue";
import {
  dropMove,
  type DropZone,
  type Item,
  type ProjectSelection,
  type ProjectNavigation,
} from "./organization";
import type { ProjectState } from "./useOrganization";

const props = defineProps<{
  projects: ProjectState;
  selection: ProjectSelection;
}>();
const emit = defineEmits<{ navigate: [request: ProjectNavigation] }>();
const { organization, archived, tree, busy, change } = props.projects;
const expanded = ref(new Set<number>());
const selectedId = computed(() =>
  typeof props.selection === "number" ? props.selection : null,
);
watch(
  [selectedId, tree],
  () => {
    if (selectedId.value === null) return;
    for (const item of tree.value.lineage(selectedId.value))
      expanded.value.add(item.id);
  },
  { immediate: true },
);

function select(id: number) {
  emit("navigate", { target: "item", itemId: id });
}
const favorites = computed(() =>
  tree.value.active.filter(({ id }) =>
    organization.value?.favoriteIds.includes(id),
  ),
);
let drag: { item: Item; pointerId: number; x: number; y: number } | undefined;
const dropTarget = ref<{ id: number; zone: DropZone } | null>(null);

function toggle(id: number) {
  if (expanded.value.has(id)) expanded.value.delete(id);
  else expanded.value.add(id);
}

function startDrag(item: Item, event: PointerEvent) {
  drag = {
    item,
    pointerId: event.pointerId,
    x: event.clientX,
    y: event.clientY,
  };
}

function getDrop(event: PointerEvent) {
  if (!drag || busy.value || drag.pointerId !== event.pointerId) return null;
  if (Math.hypot(event.clientX - drag.x, event.clientY - drag.y) < 5)
    return null;
  const row = document
    .elementFromPoint(event.clientX, event.clientY)
    ?.closest<HTMLElement>("[data-project-id]");
  if (!row || !(event.currentTarget as HTMLElement).contains(row)) return null;
  const target = tree.value.byId.get(Number(row.dataset.projectId));
  if (!target) return null;
  const bounds = row.getBoundingClientRect();
  const fraction = (event.clientY - bounds.top) / bounds.height;
  const zone: DropZone =
    fraction < 0.3 ? "before" : fraction > 0.7 ? "after" : "inside";
  const move = dropMove(drag.item, target, zone, tree.value);
  return move && { target: { id: target.id, zone }, move };
}

function hover(event: PointerEvent) {
  if (drag?.pointerId === event.pointerId)
    dropTarget.value = getDrop(event)?.target ?? null;
}

function endDrag(event: PointerEvent) {
  if (drag?.pointerId !== event.pointerId) return;
  drag = undefined;
  dropTarget.value = null;
}

function dropItem(event: PointerEvent) {
  const drop = getDrop(event);
  endDrag(event);
  if (drop) void change(drop.move);
}
</script>
<template>
  <nav class="project-sidebar" aria-label="Project organization">
    <div v-if="favorites.length" class="project-favorites">
      <small>Favorites</small>
      <button
        v-for="item in favorites"
        :key="item.id"
        :aria-current="selectedId === item.id ? 'page' : undefined"
        :title="item.name"
        @click="select(item.id)"
      >
        <SpaceIcon v-if="item.kind === 'space'" :space="item" /><Star
          v-else
        /><span>{{ item.name }}</span>
      </button>
    </div>
    <div class="project-tree-heading">
      <small>Spaces</small>
      <button
        class="icon-button"
        aria-label="New Space"
        title="New Space"
        :disabled="busy || !organization"
        @click="emit('navigate', { target: 'new-space' })"
      >
        <Plus />
      </button>
    </div>
    <div
      class="project-tree-scroll"
      @pointermove="hover"
      @pointerup="dropItem"
      @pointercancel="endDrag"
      @lostpointercapture="endDrag"
    >
      <button
        v-if="organization && !tree.active.length"
        class="first-space"
        :disabled="busy"
        @click="emit('navigate', { target: 'new-space' })"
      >
        <Plus /> Create a space
      </button>
      <ProjectTree
        :parent-id="null"
        :children="tree.children"
        :expanded="expanded"
        :selected-id="selectedId"
        :drop-target="dropTarget"
        :busy="busy"
        @select="select"
        @toggle="toggle"
        @drag-start="startDrag"
      />
    </div>
    <button
      class="archive-nav"
      :aria-current="selection === 'archive' ? 'page' : undefined"
      @click="emit('navigate', { target: 'archive' })"
    >
      <Archive /> Archive
      <span v-if="archived.length" class="archive-count">{{
        archived.length
      }}</span>
    </button>
  </nav>
</template>
