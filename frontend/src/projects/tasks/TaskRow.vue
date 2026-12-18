<script setup lang="ts">
import { ChevronDown, ChevronRight, Flag, CalendarDays } from "lucide-vue-next";
import type { Status } from "../organization";
import type { Preferences } from "../../time";
import { formatTaskDate, priorities, type Priority, type Task } from "./tasks";

const props = defineProps<{
  task: Task;
  statuses: Status[];
  busy: boolean;
  dateFormat: Preferences["dateFormat"];
  subtaskCount?: number;
  expanded?: boolean;
}>();
const emit = defineEmits<{
  open: [];
  toggle: [];
  status: [id: number];
  priority: [priority: Priority];
}>();

function changeStatus(event: Event) {
  const select = event.target as HTMLSelectElement;
  const id = Number(select.value);
  select.value = String(props.task.statusId);
  emit("status", id);
}

function changePriority(event: Event) {
  const select = event.target as HTMLSelectElement;
  const priority = priorities.find(({ value }) => value === select.value);
  select.value = props.task.priority;
  if (priority) emit("priority", priority.value);
}
</script>

<template>
  <div class="task-row" :class="{ 'task-subtask': task.parentTaskId !== null }">
    <div class="task-name">
      <button
        v-if="subtaskCount"
        type="button"
        class="task-expander"
        :aria-label="'Subtasks for ' + task.title"
        :aria-expanded="expanded"
        :title="expanded ? 'Collapse subtasks' : 'Expand subtasks'"
        @click="emit('toggle')"
      >
        <ChevronDown v-if="expanded" /><ChevronRight v-else />
      </button>
      <button
        type="button"
        class="task-name-button"
        :title="task.title"
        @click="emit('open')"
      >
        {{ task.title }}
      </button>
      <span
        v-if="subtaskCount"
        class="task-count"
        :aria-label="subtaskCount + ' subtasks'"
        >{{ subtaskCount }}</span
      >
    </div>
    <select
      :value="task.statusId"
      :aria-label="'Status for ' + task.title"
      :disabled="busy"
      @change="changeStatus"
    >
      <option v-for="status in statuses" :key="status.id" :value="status.id">
        {{ status.name }}
      </option>
    </select>
    <div class="task-priority" :data-priority="task.priority">
      <Flag aria-hidden="true" />
      <select
        :value="task.priority"
        :aria-label="'Priority for ' + task.title"
        :disabled="busy"
        @change="changePriority"
      >
        <option
          v-for="priority in priorities"
          :key="priority.value"
          :value="priority.value"
        >
          {{ priority.label }}
        </option>
      </select>
    </div>
    <time v-if="task.dueDate" :datetime="task.dueDate" class="task-due">
      <CalendarDays aria-hidden="true" />
      {{ formatTaskDate(task.dueDate, dateFormat) }}
    </time>
    <span v-else class="task-due" aria-label="No due date">—</span>
  </div>
</template>
