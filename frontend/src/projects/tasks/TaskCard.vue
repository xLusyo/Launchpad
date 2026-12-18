<script setup lang="ts">
import { computed } from "vue";
import {
  CalendarDays,
  Flag,
  GripVertical,
  Move,
  ListChecks,
} from "lucide-vue-next";
import type { Preferences } from "../../time";
import { formatTaskDate, priorities, type Task } from "./tasks";

const props = defineProps<{
  task: Task;
  busy: boolean;
  dateFormat: Preferences["dateFormat"];
  children: Task[];
  doneStatuses: Set<number>;
}>();
const emit = defineEmits<{ open: []; move: []; drag: [event: PointerEvent] }>();

const priority = computed(() =>
  priorities.find(({ value }) => value === props.task.priority),
);
const doneChildren = computed(
  () =>
    props.children.filter((child) => props.doneStatuses.has(child.statusId))
      .length,
);
</script>

<template>
  <div class="task-card">
    <div class="task-card-heading">
      <span
        v-if="!busy"
        class="task-card-grip"
        aria-hidden="true"
        @pointerdown="emit('drag', $event)"
      >
        <GripVertical />
      </span>
      <button type="button" class="task-card-title" @click="emit('open')">
        {{ task.title }}
      </button>
      <button
        type="button"
        class="icon-button task-card-move"
        :aria-label="'Move ' + task.title"
        title="Move card"
        :disabled="busy"
        @click="emit('move')"
      >
        <Move />
      </button>
    </div>
    <div
      v-if="task.priority !== 'none' || task.dueDate || children.length"
      class="task-card-meta"
    >
      <span
        v-if="task.priority !== 'none'"
        class="task-priority"
        :data-priority="task.priority"
      >
        <Flag aria-hidden="true" /> {{ priority?.label }}
      </span>
      <time v-if="task.dueDate" :datetime="task.dueDate">
        <CalendarDays aria-hidden="true" />
        {{ formatTaskDate(task.dueDate, dateFormat) }}
      </time>
      <span
        v-if="children.length"
        :aria-label="
          doneChildren + ' of ' + children.length + ' subtasks completed'
        "
      >
        <ListChecks aria-hidden="true" /> {{ doneChildren }}/{{
          children.length
        }}
      </span>
    </div>
  </div>
</template>
