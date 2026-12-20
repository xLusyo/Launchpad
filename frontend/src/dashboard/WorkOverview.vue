<script setup lang="ts">
import { computed } from "vue";
import {
  CalendarDays,
  CircleAlert,
  CircleCheck,
  ChevronRight,
  Clock3,
  Timer,
  Square,
} from "lucide-vue-next";
import {
  matchesWork,
  type CatalogTask,
  type WorkBucket,
  type workDates,
} from "../projects/catalog/catalog";
import {
  formatDuration,
  type TimeOverview,
} from "../projects/advanced/advanced";
import { isOpen } from "./dashboard";

const props = defineProps<{
  tasks: CatalogTask[];
  dates: ReturnType<typeof workDates>;
  overview: TimeOverview;
  now: Date;
  busy: boolean;
}>();
defineEmits<{ work: [bucket: WorkBucket]; stop: [] }>();
const buckets = [
  { id: "today", label: "Due today", icon: CalendarDays, tone: 1 },
  { id: "overdue", label: "Overdue", icon: CircleAlert, tone: 5 },
  { id: "completed", label: "Recently completed", icon: CircleCheck, tone: 0 },
] as const;
const summary = computed(() =>
  buckets.map((bucket) => ({
    ...bucket,
    count: props.tasks.filter((task) =>
      matchesWork(task, bucket.id, props.dates),
    ).length,
  })),
);
const estimated = computed(() =>
  props.tasks
    .filter(isOpen)
    .reduce((sum, { task }) => sum + (task.estimateMinutes ?? 0), 0),
);
const runningDuration = computed(() => {
  const running = props.overview.running;
  return running
    ? Math.max(0, Math.floor(props.now.getTime() / 1000) - running.startedAt)
    : 0;
});
</script>
<template>
  <section class="dash-panel" aria-labelledby="overview-title">
    <header class="panel-heading">
      <h2 id="overview-title">Work overview</h2>
      <button class="dash-link" @click="$emit('work', 'today')">My Work</button>
    </header>
    <button
      v-for="item in summary"
      :key="item.id"
      class="summary-row"
      @click="$emit('work', item.id)"
    >
      <component :is="item.icon" :data-tone="item.tone" />{{ item.label
      }}<strong>{{ item.count }}</strong
      ><ChevronRight />
    </button>
    <div class="time-summary">
      <div>
        <Clock3 /> Open task estimates<strong>{{
          formatDuration(estimated * 60)
        }}</strong>
      </div>
      <div>
        <Timer /> Total time tracked<strong>{{
          formatDuration(overview.totalSeconds + runningDuration)
        }}</strong>
      </div>
    </div>
    <div v-if="overview.running" class="running">
      <span
        >{{ overview.running.title }} ·
        {{ formatDuration(runningDuration) }}</span
      >
      <button class="project-button" :disabled="busy" @click="$emit('stop')">
        <Square />Stop timer
      </button>
    </div>
  </section>
</template>

<style scoped>
.summary-row,
.running {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 11px 4px;
  font-size: 13px;
}
.summary-row + .summary-row {
  border-top: 1px solid var(--border);
  border-radius: 0;
}
.summary-row svg:first-child {
  color: var(--tone);
}
.summary-row strong,
.running button {
  margin-left: auto;
}
.summary-row svg:last-child {
  width: 14px;
  color: var(--muted);
}
.time-summary {
  margin-top: 12px;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  background: var(--soft);
  border-radius: 8px;
  padding: 12px 0;
}
.time-summary div {
  color: var(--muted);
  font-size: 12px;
  padding: 0 12px;
}
.time-summary div + div {
  border-left: 1px solid var(--border);
}
.time-summary svg {
  display: inline-block;
  vertical-align: -3px;
  margin-right: 3px;
  width: 15px;
  height: 15px;
}
.time-summary strong {
  display: block;
  color: var(--ink);
  margin-top: 3px;
  font-size: 17px;
  font-variant-numeric: tabular-nums;
}
.running {
  overflow-wrap: anywhere;
}
.running button {
  flex-shrink: 0;
}
@media (max-height: 810px) and (min-width: 740px) {
  .summary-row {
    padding-block: 9px;
  }
  .time-summary {
    margin-top: 9px;
    padding-block: 9px;
  }
}
</style>
