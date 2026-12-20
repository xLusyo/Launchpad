<script setup lang="ts">
import { ref } from "vue";
import type { Task } from "../projects/tasks/tasks";
import {
  change,
  settings,
  destination,
  writable,
  type CalendarSettings,
} from "./api";
import EventEditor from "./EventEditor.vue";
import "./calendar.css";
const props = defineProps<{ task: Task; zone: string }>();
const data = ref<CalendarSettings>(),
  mode = ref("inherit"),
  error = ref(""),
  notice = ref(""),
  editing = ref(false);
async function load(save = false) {
  error.value = "";
  notice.value = "";
  try {
    if (save) {
      await change({ kind: "task", taskId: props.task.id, mode: mode.value });
      notice.value = "Deadline preference saved.";
    }
    data.value = await settings(props.task.id);
    mode.value = data.value.mode ?? "inherit";
  } catch (e) {
    error.value = String(e);
  }
}
</script>
<template>
  <details
    class="task-detail-section advanced-section"
    @toggle="($event.target as HTMLDetailsElement).open && load()"
  >
    <summary>Google Calendar</summary>
    <p v-if="error" role="alert">{{ error }}</p>
    <p v-if="notice" role="status">{{ notice }}</p>
    <template v-if="data">
      <p v-if="!data.email">
        Connect Google Calendar in Integrations to schedule work.
      </p>
      <template v-else>
        <p v-if="data.unlinked">
          This occurrence was unlinked. Save your preference to link it again.
        </p>
        <div class="advanced-actions">
          <select v-model="mode" aria-label="Deadline sync">
            <option value="inherit">Inherit from List</option>
            <option value="always">Always sync</option>
            <option value="never">Never sync</option>
          </select>
          <button type="button" class="project-button" @click="load(true)">
            Save preference
          </button>
        </div>
        <button
          v-if="
            data.sources.some(
              (s) => s.id === destination(data!, task.listId) && writable(s),
            )
          "
          type="button"
          class="project-button"
          @click="editing = true"
        >
          Schedule work
        </button>
        <p v-else>
          Choose a writable destination in Integrations to schedule work.
        </p>
        <EventEditor
          v-if="editing"
          :task="task"
          :zone="zone"
          :data="data"
          @close="editing = false"
          @saved="
            editing = false;
            notice = 'Work session saved.';
          "
        />
      </template>
    </template>
  </details>
</template>
