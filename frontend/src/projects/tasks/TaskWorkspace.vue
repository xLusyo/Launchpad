<script setup lang="ts">
import { computed, onMounted, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import {
  Archive,
  CalendarDays,
  Columns3,
  Files,
  ListFilter,
  ListTodo,
} from "lucide-vue-next";
import type { Preferences } from "../../time";
import type { Status } from "../organization";
import TaskTemplates from "../advanced/TaskTemplates.vue";
import TaskDetail from "./TaskDetail.vue";
import TaskBoard from "./TaskBoard.vue";
import TaskListView from "./TaskListView.vue";
import {
  groupBy,
  organizeTasks,
  type TaskChange,
  type TaskSnapshot,
} from "./tasks";
import "./tasks.css";

const props = defineProps<{
  listId: number;
  statuses: Status[];
  preferences: Preferences;
  zone: string;
}>();
const emit = defineEmits<{ filter: []; calendar: [] }>();

const snapshot = shallowRef<TaskSnapshot>();
const error = ref("");
const busy = ref(false);
const view = ref<"list" | "board" | "archive">("list");
const selectedId = ref<number>();
const expanded = ref(new Set<number>());
const showTemplates = ref(false);

const organization = computed(() => organizeTasks(snapshot.value?.tasks ?? []));
const selected = computed(() =>
  selectedId.value === undefined
    ? undefined
    : organization.value.byId.get(selectedId.value),
);
const checklistByTask = computed(() =>
  groupBy(snapshot.value?.checklistItems ?? [], (item) => item.taskId),
);
const tagsByTask = computed(() =>
  groupBy(snapshot.value?.tags ?? [], (tag) => tag.taskId),
);

async function load() {
  busy.value = true;
  error.value = "";
  try {
    snapshot.value = await invoke<TaskSnapshot>("get_tasks", {
      listId: props.listId,
    });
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
    if (change.action === "archive" && selectedId.value === change.taskId) {
      closeTask();
    }
    if (change.action === "create" && change.parentTaskId !== undefined) {
      expanded.value.add(change.parentTaskId);
    }
    if (change.action === "use_template" && view.value === "archive")
      view.value = "list";
    return true;
  } catch (failure) {
    error.value = String(failure);
    return false;
  } finally {
    busy.value = false;
  }
}

function toggleTask(id: number) {
  if (expanded.value.has(id)) expanded.value.delete(id);
  else expanded.value.add(id);
}

function closeTask() {
  selectedId.value = undefined;
  error.value = "";
}

function showTasks(mode: typeof view.value) {
  view.value = mode;
  error.value = "";
}
</script>

<template>
  <section class="task-list" aria-label="Tasks">
    <div class="task-toolbar">
      <div class="task-view-switch" aria-label="Task view">
        <button
          type="button"
          :aria-pressed="view === 'list'"
          @click="showTasks('list')"
        >
          <ListTodo /> List
        </button>
        <button
          type="button"
          :aria-pressed="view === 'board'"
          @click="showTasks('board')"
        >
          <Columns3 /> Board
        </button>
        <button
          type="button"
          :aria-pressed="view === 'archive'"
          @click="showTasks('archive')"
        >
          <Archive /> Archived tasks
        </button>
      </div>
      <div class="advanced-actions">
        <button
          type="button"
          class="task-filter-link"
          @click="emit('calendar')"
        >
          <CalendarDays /> Calendar
        </button>
        <button type="button" class="task-filter-link" @click="emit('filter')">
          <ListFilter /> Filter tasks
        </button>
        <button
          type="button"
          class="task-filter-link"
          :disabled="busy || !snapshot"
          @click="
            error = '';
            showTemplates = true;
          "
        >
          <Files /> Templates
        </button>
      </div>
    </div>

    <p v-if="error && !selected" role="alert" class="project-error">
      {{ error }}
      <button v-if="!snapshot" type="button" :disabled="busy" @click="load">
        Retry
      </button>
    </p>
    <p v-if="!snapshot && !error" class="project-empty" role="status">
      Loading tasks…
    </p>

    <template v-if="snapshot && view === 'archive'">
      <p v-if="!organization.archived.length" class="project-empty">
        No archived tasks.
      </p>
      <ul v-else class="project-items">
        <li
          v-for="task in organization.archived"
          :key="task.id"
          class="archive-item"
        >
          <div>
            <strong>{{ task.title }}</strong>
            <p v-if="task.parentTaskId !== null">
              Subtask of {{ organization.byId.get(task.parentTaskId)?.title }}
            </p>
          </div>
          <button
            v-if="
              task.parentTaskId !== null &&
              organization.byId.get(task.parentTaskId)?.archivedAt
            "
            disabled
          >
            Restore parent first
          </button>
          <button
            v-else
            type="button"
            class="project-button"
            :disabled="busy"
            @click="apply({ action: 'restore', taskId: task.id })"
          >
            Restore
          </button>
        </li>
      </ul>
    </template>

    <template v-else-if="snapshot">
      <KeepAlive>
        <TaskBoard
          v-if="view === 'board'"
          :statuses="statuses"
          :roots-by-status="organization.rootsByStatus"
          :children-by-parent="organization.childrenByParent"
          :date-format="preferences.dateFormat"
          :busy="busy"
          :error="error"
          :apply="apply"
          @open="selectedId = $event"
          @clear-error="error = ''"
        />
        <TaskListView
          v-else
          :statuses="statuses"
          :roots-by-status="organization.rootsByStatus"
          :children-by-parent="organization.childrenByParent"
          :expanded="expanded"
          :date-format="preferences.dateFormat"
          :busy="busy"
          :apply="apply"
          @open="selectedId = $event"
          @toggle-task="toggleTask"
        />
      </KeepAlive>
    </template>

    <TaskTemplates
      v-if="showTemplates"
      :busy="busy"
      :error="error"
      :apply="apply"
      @close="
        showTemplates = false;
        error = '';
      "
    />
    <TaskDetail
      v-if="selected"
      :key="selected.id"
      :task="selected"
      :parent-title="
        selected.parentTaskId === null
          ? undefined
          : organization.byId.get(selected.parentTaskId)?.title
      "
      :statuses="statuses"
      :children="organization.childrenByParent.get(selected.id) ?? []"
      :checklist="checklistByTask.get(selected.id) ?? []"
      :tags="tagsByTask.get(selected.id) ?? []"
      :preferences="preferences"
      :zone="zone"
      :busy="busy"
      :error="error"
      :apply="apply"
      @close="closeTask"
      @open="selectedId = $event"
    />
  </section>
</template>
