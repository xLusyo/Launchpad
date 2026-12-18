<script setup lang="ts">
import { computed, onMounted, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { CalendarDays, Square } from "lucide-vue-next";
import type { Organization } from "../organization";
import {
  buildCatalog,
  matchesWork,
  workDates,
  type CatalogTask,
  type TaskCatalogData,
  type WorkBucket,
} from "../catalog/catalog";
import { formatDuration, type TimeOverview } from "./advanced";
import "./advanced.css";

const props = defineProps<{ now: Date; zone: string }>();
const emit = defineEmits<{ work: [bucket: WorkBucket]; calendar: [] }>();
const tasks = shallowRef<CatalogTask[]>();
const overview = shallowRef<TimeOverview>();
const error = ref("");
const busy = ref(false);
const dates = computed(() => workDates(props.now, props.zone));
const widgets = computed(() => {
  const buckets = [
    { bucket: "today", label: "Due today" },
    { bucket: "overdue", label: "Overdue" },
    { bucket: "completed", label: "Recently completed" },
  ] as const;
  return buckets.map(({ bucket, label }) => ({
    bucket,
    label,
    count:
      tasks.value?.filter((task) => matchesWork(task, bucket, dates.value))
        .length ?? 0,
  }));
});
const estimated = computed(
  () =>
    tasks.value
      ?.filter(
        ({ status }) =>
          status.category === "open" || status.category === "active",
      )
      .reduce((total, { task }) => total + (task.estimateMinutes ?? 0), 0) ?? 0,
);
const runningDuration = computed(() => {
  const running = overview.value?.running;
  return running
    ? Math.max(0, Math.floor(props.now.getTime() / 1000) - running.startedAt)
    : 0;
});

async function load() {
  busy.value = true;
  error.value = "";
  try {
    const [catalog, organization, time] = await Promise.all([
      invoke<TaskCatalogData>("get_task_catalog"),
      invoke<Organization>("get_organization"),
      invoke<TimeOverview>("get_time_overview"),
    ]);
    tasks.value = buildCatalog(
      catalog,
      organization.statuses,
      new Map(organization.items.map(({ id, name }) => [id, name])),
    );
    overview.value = time;
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
onMounted(load);

async function stopTimer() {
  if (!overview.value?.running) return;
  busy.value = true;
  error.value = "";
  try {
    await invoke("stop_running_timer", {
      taskId: overview.value.running.taskId,
    });
    overview.value = await invoke<TimeOverview>("get_time_overview");
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <section class="project-dashboard" aria-labelledby="dashboard-title">
    <div class="dashboard-heading">
      <h2 id="dashboard-title">My Work at a glance</h2>
      <button type="button" class="project-button" @click="emit('calendar')">
        <CalendarDays /> Calendar
      </button>
    </div>
    <p v-if="error" role="alert" class="project-error">
      {{ error }} <button :disabled="busy" @click="load">Retry</button>
    </p>
    <p v-if="busy && !tasks" role="status">Loading project summary…</p>
    <div v-if="tasks" class="dashboard-widgets">
      <button
        v-for="widget in widgets"
        :key="widget.bucket"
        type="button"
        @click="emit('work', widget.bucket)"
      >
        <strong>{{ widget.count }}</strong><span>{{ widget.label }}</span>
      </button>
      <div>
        <strong>{{ formatDuration(estimated * 60) }}</strong><span
          >Open task estimates</span
        >
      </div>
      <div v-if="overview">
        <strong>{{
          formatDuration(overview.totalSeconds + runningDuration)
        }}</strong><span>Total time tracked</span>
      </div>
    </div>
    <div v-if="overview?.running" class="dashboard-timer">
      <p>
        <strong>{{ overview.running.title }}</strong><br />{{
          formatDuration(runningDuration)
        }}
        running
      </p>
      <button
        type="button"
        class="project-button"
        :disabled="busy"
        @click="stopTimer"
      >
        <Square /> Stop timer
      </button>
    </div>
  </section>
</template>
