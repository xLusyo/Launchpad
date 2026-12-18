<script setup lang="ts">
import { computed, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { Reminder } from "./types";

const props = defineProps<{
  taskId: number;
  dueDate: string | null;
  zone: string;
}>();
const reminder = shallowRef<Reminder | null>();
const daysBefore = ref<number | "">(0);
const time = ref("09:00");
const busy = ref(false);
const notice = ref("");
const error = ref("");

const minute = computed(() => {
  if (!/^\d{2}:\d{2}$/.test(time.value)) return -1;
  const [hour, min] = time.value.split(":").map(Number);
  return hour < 24 && min < 60 ? hour * 60 + min : -1;
});
const summary = computed(() => (reminder.value ? "On" : ""));
function setFields(next: Reminder | null) {
  reminder.value = next;
  daysBefore.value = next?.daysBefore ?? 0;
  const minute = next?.localMinute ?? 540;
  time.value = `${String(Math.floor(minute / 60)).padStart(2, "0")}:${String(minute % 60).padStart(2, "0")}`;
}

async function load() {
  if (busy.value) return;
  busy.value = true;
  error.value = "";
  try {
    setFields(
      await invoke<Reminder | null>("get_task_reminder", {
        taskId: props.taskId,
      }),
    );
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
async function save(next: Reminder | null) {
  busy.value = true;
  error.value = "";
  notice.value = "";
  try {
    setFields(
      await invoke<Reminder | null>("set_task_reminder", {
        taskId: props.taskId,
        reminder: next,
      }),
    );
    notice.value = next ? "Reminder saved." : "Reminder removed.";
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
function submit() {
  if (daysBefore.value !== "" && minute.value >= 0 && props.dueDate)
    void save({ daysBefore: daysBefore.value, localMinute: minute.value });
}
</script>

<template>
  <details
    class="task-detail-section advanced-section"
    @toggle="($event.target as HTMLDetailsElement).open && load()"
  >
    <summary>
      Due-date reminder <span v-if="summary">{{ summary }}</span>
    </summary>
    <p v-if="error" class="project-error" role="alert">
      {{ error }}
      <button type="button" :disabled="busy" @click="load">Retry</button>
    </p>
    <p v-if="notice" role="status">{{ notice }}</p>
    <p v-if="!dueDate" class="advanced-help">
      Set a due date to schedule a reminder.
    </p>
    <form v-else class="advanced-fields" @submit.prevent="submit">
      <label class="task-field"
        >Days before due date
        <input
          v-model.number="daysBefore"
          type="number"
          min="0"
          max="30"
          step="1"
          required
          :disabled="busy"
        />
      </label>
      <label class="task-field"
        >Time ({{ zone }})
        <input v-model="time" type="time" step="60" required :disabled="busy" />
      </label>
      <button
        class="primary"
        :disabled="busy || daysBefore === '' || minute < 0"
      >
        Save reminder
      </button>
    </form>
    <button v-if="reminder" type="button" :disabled="busy" @click="save(null)">
      Remove reminder
    </button>
  </details>
</template>
