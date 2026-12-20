<script setup lang="ts">
import {
  ChevronDown,
  ChevronRight,
  FolderClosed,
  GripVertical,
  List,
} from "lucide-vue-next";
import SpaceIcon from "./SpaceIcon.vue";
import { type DropZone, type Item } from "./organization";

const props = defineProps<{
  parentId: number | null;
  children: Map<number | null, Item[]>;
  expanded: Set<number>;
  selectedId: number | null;
  dropTarget: { id: number; zone: DropZone } | null;
  busy: boolean;
}>();

const emit = defineEmits<{
  select: [number];
  toggle: [number];
  dragStart: [Item, PointerEvent];
}>();

const icons = { folder: FolderClosed, list: List };

function startDrag(item: Item, event: PointerEvent) {
  if (props.busy || !event.isPrimary || event.button !== 0) return;
  event.preventDefault();
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  emit("dragStart", item, event);
}
</script>

<template>
  <ul class="project-tree">
    <li v-for="item in children.get(parentId)" :key="item.id">
      <div
        class="tree-row"
        :class="{ 'tree-selected': selectedId === item.id }"
        :data-drop="dropTarget?.id === item.id ? dropTarget.zone : undefined"
        :data-project-id="item.id"
      >
        <button
          v-if="item.kind !== 'list'"
          class="tree-toggle"
          :aria-expanded="expanded.has(item.id)"
          :aria-label="
            (expanded.has(item.id) ? 'Collapse ' : 'Expand ') + item.name
          "
          @click="emit('toggle', item.id)"
        >
          <ChevronDown v-if="expanded.has(item.id)" /><ChevronRight v-else />
        </button>
        <span v-else class="tree-spacer"></span>
        <button
          class="tree-label"
          :aria-current="selectedId === item.id ? 'page' : undefined"
          :title="item.name"
          @click="emit('select', item.id)"
        >
          <SpaceIcon v-if="item.kind === 'space'" :space="item" /><component
            v-else
            :is="icons[item.kind]"
          /><span>{{ item.name }}</span>
        </button>
        <span
          class="tree-grip"
          aria-hidden="true"
          title="Drag to move or reorder"
          @pointerdown="startDrag(item, $event)"
          ><GripVertical
        /></span>
      </div>
      <ProjectTree
        v-if="expanded.has(item.id) && children.has(item.id)"
        :parent-id="item.id"
        :children="children"
        :expanded="expanded"
        :selected-id="selectedId"
        :drop-target="dropTarget"
        :busy="busy"
        @select="emit('select', $event)"
        @toggle="emit('toggle', $event)"
        @drag-start="(item, event) => emit('dragStart', item, event)"
      />
    </li>
  </ul>
</template>
