<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import { Play, Square } from "lucide-vue-next";
import { calendar, clock, type Preferences } from "../../time";
import {
  formatDuration,
  type AdvancedChange,
  type TimeEntry,
} from "./advanced";

const props = defineProps<{
  entries: TimeEntry[];
  trackedSeconds: number;
  preferences: Preferences;
  zone: string;
  busy: boolean;
  apply: (update: AdvancedChange) => Promise<boolean>;
}>();
const now = ref(Date.now());
const loggedMinutes = ref<number | "">("");
const timer = setInterval(() => {
  now.value = Date.now();
}, 1000);
onBeforeUnmount(() => clearInterval(timer));
const running = computed(() =>
  props.entries.find(({ endedAt }) => endedAt === null),
);
const elapsed = computed(() =>
  running.value
    ? Math.max(0, Math.floor(now.value / 1000) - running.value.startedAt)
    : 0,
);
const total = computed(() =>
  formatDuration(props.trackedSeconds + elapsed.value),
);

function startedAt(entry: TimeEntry) {
  const date = new Date(entry.startedAt * 1000);
  return `${calendar(date, props.zone, props.preferences.dateFormat)} · ${clock(date, props.zone, props.preferences.timeFormat)}`;
}
async function log() {
  if (
    loggedMinutes.value !== "" &&
    (await props.apply({ action: "log_time", minutes: loggedMinutes.value }))
  ) {
    loggedMinutes.value = "";
  }
}
</script>

<template>
  <details class="task-detail-section advanced-section">
    <summary>
      Time tracking <span>{{ total }}</span>
    </summary>
    <div class="advanced-actions">
      <button
        v-if="running"
        type="button"
        class="project-button"
        :disabled="busy"
        @click="apply({ action: 'stop_timer' })"
      >
        <Square /> Stop timer
      </button>
      <button
        v-else
        type="button"
        class="primary"
        :disabled="busy"
        @click="apply({ action: 'start_timer' })"
      >
        <Play /> Start timer
      </button>
      <span v-if="running">{{ formatDuration(elapsed) }} running</span>
    </div>
    <form class="task-entry-form" @submit.prevent="log">
      <input
        v-model.number="loggedMinutes"
        type="number"
        min="1"
        max="43200"
        step="1"
        placeholder="Minutes"
        aria-label="Minutes worked"
        required
        :disabled="busy"
      />
      <button class="project-button" :disabled="busy || loggedMinutes === ''">
        Log time
      </button>
    </form>
    <ul v-if="entries.length" class="advanced-records">
      <li v-for="entry in entries" :key="entry.id">
        <span>{{ startedAt(entry) }}</span>
        <span
          >{{
            entry.endedAt === null
              ? "Running"
              : formatDuration(entry.endedAt - entry.startedAt)
          }}{{ entry.isManual ? " · Manual" : "" }}</span
        >
      </li>
    </ul>
  </details>
</template>
