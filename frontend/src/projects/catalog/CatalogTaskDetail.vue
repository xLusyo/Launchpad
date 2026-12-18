<script setup lang="ts">
import { computed, onMounted, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { Preferences } from "../../time";
import type { Status } from "../organization";
import TaskDetail from "../tasks/TaskDetail.vue";
import {
  organizeTasks,
  type TaskChange,
  type TaskSnapshot,
} from "../tasks/tasks";

const props = defineProps<{
  taskId: number;
  listId: number;
  statuses: Status[];
  preferences: Preferences;
  zone: string;
}>();
const emit = defineEmits<{ close: []; changed: [] }>();
const snapshot = shallowRef<TaskSnapshot>();
const selectedId = ref(props.taskId);
const busy = ref(false);
const error = ref("");
const organization = computed(() => organizeTasks(snapshot.value?.tasks ?? []));
const selected = computed(() => organization.value.byId.get(selectedId.value));
const checklist = computed(
  () =>
    snapshot.value?.checklistItems.filter(
      ({ taskId }) => taskId === selectedId.value,
    ) ?? [],
);
const tags = computed(
  () =>
    snapshot.value?.tags.filter(({ taskId }) => taskId === selectedId.value) ??
    [],
);

async function load() {
  busy.value = true;
  error.value = "";
  try {
    snapshot.value = await invoke<TaskSnapshot>("get_tasks", {
      listId: props.listId,
    });
    if (!selected.value || selected.value.archivedAt !== null) {
      error.value = "This task is unavailable. It may have been archived.";
    }
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
onMounted(load);

async function apply(change: TaskChange) {
  if (busy.value) return false;
  busy.value = true;
  error.value = "";
  try {
    snapshot.value = await invoke<TaskSnapshot>("change_tasks", {
      listId: props.listId,
      change,
    });
    emit("changed");
    if (change.action === "archive" && change.taskId === selectedId.value)
      emit("close");
    return true;
  } catch (failure) {
    error.value = String(failure);
    return false;
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <TaskDetail
    v-if="selected && selected.archivedAt === null"
    :key="selected.id"
    :task="selected"
    :parent-title="
      selected.parentTaskId === null
        ? undefined
        : organization.byId.get(selected.parentTaskId)?.title
    "
    :statuses="statuses"
    :children="organization.childrenByParent.get(selected.id) ?? []"
    :checklist="checklist"
    :tags="tags"
    :preferences="preferences"
    :zone="zone"
    :busy="busy"
    :error="error"
    :apply="apply"
    @close="emit('close')"
    @open="selectedId = $event"
  />
  <p v-else-if="error" class="project-error" role="alert">
    {{ error }} <button @click="emit('close')">Dismiss</button>
  </p>
  <p v-else role="status">Loading task…</p>
</template>
