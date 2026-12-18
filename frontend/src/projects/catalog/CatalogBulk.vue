<script setup lang="ts">
import { ref } from "vue";
import type { Status } from "../organization";
import { priorities, type Priority } from "../tasks/tasks";
import type { BulkChange } from "./catalog";

defineProps<{ count: number; statuses: Status[]; busy: boolean }>();
const emit = defineEmits<{ apply: [BulkChange]; clear: [] }>();
const priority = ref<Priority | "">("");
const statusId = ref<number | "">("");
const confirming = ref(false);

function applyPriority() {
  if (priority.value)
    emit("apply", { action: "set_priority", priority: priority.value });
}
function applyStatus() {
  if (statusId.value !== "")
    emit("apply", { action: "set_status", statusId: statusId.value });
}
</script>

<template>
  <div class="catalog-bulk">
    <div class="catalog-actions">
      <strong>{{ count }} selected</strong>
      <select v-model="priority" aria-label="Bulk priority" :disabled="busy">
        <option value="" disabled>Set priority</option>
        <option
          v-for="option in priorities"
          :key="option.value"
          :value="option.value"
        >
          {{ option.label }}
        </option>
      </select>
      <button
        type="button"
        :disabled="busy || !priority"
        @click="applyPriority"
      >
        Apply priority
      </button>
      <template v-if="statuses.length">
        <select v-model="statusId" aria-label="Bulk status" :disabled="busy">
          <option value="" disabled>Set status</option>
          <option
            v-for="status in statuses"
            :key="status.id"
            :value="status.id"
          >
            {{ status.name }}
          </option>
        </select>
        <button
          type="button"
          :disabled="busy || !statuses.some(({ id }) => id === statusId)"
          @click="applyStatus"
        >
          Apply status
        </button>
      </template>
      <button
        type="button"
        class="project-button"
        :disabled="busy"
        @click="confirming = true"
      >
        Archive selected
      </button>
      <button type="button" :disabled="busy" @click="emit('clear')">
        Clear selection
      </button>
    </div>
    <div v-if="confirming" class="catalog-actions catalog-inline-form">
      <span
        >Archive {{ count }} selected
        {{ count === 1 ? "task" : "tasks" }}?</span
      >
      <button
        class="project-button"
        :disabled="busy"
        @click="emit('apply', { action: 'archive' })"
      >
        Confirm archive
      </button>
      <button :disabled="busy" @click="confirming = false">Cancel</button>
    </div>
  </div>
</template>
