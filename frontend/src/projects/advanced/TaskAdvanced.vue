<script setup lang="ts">
import { nextTick, ref, shallowRef, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { Preferences } from "../../time";
import { calendar, clock } from "../../time";
import type { ApplyTaskChange, Task } from "../tasks/tasks";
import TaskCustomFields from "./TaskCustomFields.vue";
import TaskDependencies from "./TaskDependencies.vue";
import TaskTime from "./TaskTime.vue";
import type { AdvancedChange, Recurrence, TaskExtras } from "./advanced";
import "./advanced.css";

const props = defineProps<{
  task: Task;
  revision?: number;
  preferences: Preferences;
  zone: string;
  busy: boolean;
  apply: ApplyTaskChange;
}>();
const estimate = ref<number | "">(props.task.estimateMinutes ?? "");
const recurrence = ref<Recurrence | null>(props.task.recurrence);
const templateName = ref("");
const templateBusy = ref(false);
const extras = shallowRef<TaskExtras>();
const error = ref("");
const notice = ref("");
let request = 0;

async function load() {
  const current = ++request;
  error.value = "";
  try {
    const response = await invoke<TaskExtras>("get_task_extras", {
      listId: props.task.listId,
      taskId: props.task.id,
    });
    if (current === request) extras.value = response;
  } catch (failure) {
    if (current === request) error.value = String(failure);
  }
}
watch([() => props.task, () => props.revision], load, { immediate: true });
watch(
  () => props.task.estimateMinutes,
  (value) => {
    estimate.value = value ?? "";
  },
);
watch(
  () => props.task.recurrence,
  (value) => {
    recurrence.value = value;
  },
);

async function apply(update: AdvancedChange) {
  return props.apply({ action: "advanced", taskId: props.task.id, update });
}

function saveSchedule() {
  return apply({
    action: "schedule",
    estimateMinutes: estimate.value === "" ? null : estimate.value,
    recurrence: recurrence.value,
  });
}

async function saveTemplate() {
  templateBusy.value = true;
  notice.value = "";
  error.value = "";
  const name = templateName.value.trim();
  try {
    await invoke("change_task_templates", {
      update: {
        action: "capture",
        listId: props.task.listId,
        taskId: props.task.id,
        name,
      },
    });
    templateName.value = "";
    notice.value = `Saved “${name}” as a task template.`;
    await nextTick();
    await load();
  } catch (failure) {
    error.value = String(failure);
  } finally {
    templateBusy.value = false;
  }
}

function stamp(value: string) {
  const date = new Date(value);
  return `${calendar(date, props.zone, props.preferences.dateFormat)} · ${clock(date, props.zone, props.preferences.timeFormat)}`;
}
</script>

<template>
  <p v-if="error" class="project-error" role="alert">
    {{ error }} <button type="button" @click="load">Refresh</button>
  </p>
  <details class="task-detail-section advanced-section">
    <summary>
      Estimate and repeat
      <span v-if="task.estimateMinutes !== null"
        >{{ task.estimateMinutes }} min</span
      >
    </summary>
    <form class="advanced-fields" @submit.prevent="saveSchedule">
      <label class="task-field"
        >Estimate in minutes
        <input
          v-model.number="estimate"
          type="number"
          min="1"
          max="525600"
          step="1"
          :disabled="busy"
        />
      </label>
      <label v-if="task.parentTaskId === null" class="task-field"
        >Repeat after completion
        <select v-model="recurrence" :disabled="busy || !task.dueDate">
          <option :value="null">Off</option>
          <option value="daily">Daily</option>
          <option value="weekly">Weekly</option>
          <option value="monthly">Monthly</option>
        </select>
      </label>
      <p
        v-if="task.parentTaskId === null && !task.dueDate"
        class="advanced-help"
      >
        Set a due date to repeat this task.
      </p>
      <button
        class="primary"
        :disabled="
          busy ||
          ((estimate === '' ? null : estimate) === task.estimateMinutes &&
            recurrence === task.recurrence)
        "
      >
        Save schedule
      </button>
    </form>
  </details>
  <template v-if="extras">
    <TaskTime
      :entries="extras.entries"
      :tracked-seconds="extras.trackedSeconds"
      :preferences="preferences"
      :zone="zone"
      :busy="busy"
      :apply="apply"
    />
    <TaskDependencies
      :task-id="task.id"
      :dependencies="extras.dependencies"
      :busy="busy"
      :apply="apply"
    />
    <TaskCustomFields
      :list-id="task.listId"
      :fields="extras.fields"
      :busy="busy"
      :apply="apply"
      @changed="load"
    />
    <details class="task-detail-section advanced-section">
      <summary>Activity history</summary>
      <ol
        v-if="extras.activity.length"
        class="advanced-records advanced-activity"
      >
        <li v-for="entry in extras.activity" :key="entry.id">
          <strong>{{ entry.event }}</strong>
          <span v-if="entry.detail">{{ entry.detail }}</span>
          <time :datetime="entry.occurredAt">{{
            stamp(entry.occurredAt)
          }}</time>
        </li>
      </ol>
      <p v-else class="advanced-help">No activity recorded yet.</p>
    </details>
  </template>
  <p v-else-if="!error" role="status" class="advanced-help">
    Loading task activity and tracking…
  </p>
  <details class="task-detail-section advanced-section">
    <summary>Task template</summary>
    <p v-if="notice" role="status">{{ notice }}</p>
    <form class="task-entry-form" @submit.prevent="saveTemplate">
      <input
        v-model="templateName"
        maxlength="80"
        aria-label="Template name"
        placeholder="Template name"
        required
        :disabled="busy || templateBusy"
      />
      <button
        class="project-button"
        :disabled="busy || templateBusy || !templateName.trim()"
      >
        Save template
      </button>
    </form>
  </details>
</template>
