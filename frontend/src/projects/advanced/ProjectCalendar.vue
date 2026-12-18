<script setup lang="ts">
import { computed, onMounted, ref, shallowRef, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { ChevronLeft, ChevronRight } from "lucide-vue-next";
import { calendar, type Preferences } from "../../time";
import type { Status } from "../organization";
import CatalogTaskDetail from "../catalog/CatalogTaskDetail.vue";
import { workDates, type TaskCatalogData } from "../catalog/catalog";
import type { Task } from "../tasks/tasks";
import { calendarDays, calendarEvents, monthOffset } from "./calendar";
import "./advanced.css";
import "./calendar.css";

const props = defineProps<{
  preferences: Preferences;
  zone: string;
  now: Date;
  lists: { id: number; name: string }[];
  statuses: Status[];
  initialListId: number | null;
}>();
const today = computed(() => workDates(props.now, props.zone).today);
const month = ref(today.value.slice(0, 7));
const list = ref<number | null>(props.initialListId);
const data = shallowRef<TaskCatalogData>();
const selected = shallowRef<Task>();
const error = ref("");
const loading = ref(false);
const days = computed(() =>
  calendarDays(month.value, props.preferences.firstDayOfWeek),
);
const events = computed(() =>
  calendarEvents(data.value?.tasks ?? [], list.value),
);
const weekdays = computed(() =>
  days.value.slice(0, 7).map(({ iso }) =>
    new Intl.DateTimeFormat("en-US", {
      weekday: "short",
      timeZone: "UTC",
    }).format(new Date(iso + "T00:00:00Z")),
  ),
);
const monthLabel = computed(() =>
  new Intl.DateTimeFormat("en-US", {
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  }).format(new Date(month.value + "-01T00:00:00Z")),
);
const statuses = computed(() =>
  props.statuses.filter(({ listId }) => listId === selected.value?.listId),
);
watch(
  () => props.initialListId,
  (value) => {
    list.value = value;
  },
);

async function load() {
  loading.value = true;
  error.value = "";
  try {
    data.value = await invoke<TaskCatalogData>("get_task_catalog");
  } catch (failure) {
    error.value = String(failure);
  } finally {
    loading.value = false;
  }
}
onMounted(load);
</script>

<template>
  <section aria-label="Project calendar">
    <div class="calendar-toolbar">
      <div class="advanced-actions">
        <button
          class="icon-button"
          type="button"
          aria-label="Previous month"
          @click="month = monthOffset(month, -1)"
        >
          <ChevronLeft />
        </button>
        <h2 aria-live="polite">{{ monthLabel }}</h2>
        <button
          class="icon-button"
          type="button"
          aria-label="Next month"
          @click="month = monthOffset(month, 1)"
        >
          <ChevronRight />
        </button>
        <button
          class="project-button"
          type="button"
          @click="month = today.slice(0, 7)"
        >
          Today
        </button>
      </div>
      <select v-model="list" aria-label="Calendar List">
        <option :value="null">All Lists</option>
        <option v-for="option in lists" :key="option.id" :value="option.id">
          {{ option.name }}
        </option>
      </select>
    </div>
    <p v-if="error" class="project-error" role="alert">
      {{ error }} <button :disabled="loading" @click="load">Retry</button>
    </p>
    <p v-if="loading && !data" class="project-empty" role="status">
      Loading calendar…
    </p>
    <div v-else-if="data" class="calendar-scroll">
      <div class="project-calendar">
        <div
          v-for="weekday in weekdays"
          :key="weekday"
          class="calendar-weekday"
        >
          {{ weekday }}
        </div>
        <section
          v-for="day in days"
          :key="day.iso"
          class="calendar-day"
          :data-in-month="day.inMonth"
          :aria-label="
            calendar(new Date(day.iso + 'T00:00:00Z'), 'UTC', 'long')
          "
        >
          <time
            :datetime="day.iso"
            :aria-current="day.iso === today ? 'date' : undefined"
            >{{ day.number }}</time
          >
          <ul v-if="events.get(day.iso)?.length">
            <li
              v-for="event in events.get(day.iso)"
              :key="event.task.id + event.kind"
            >
              <button
                type="button"
                class="calendar-event"
                :title="event.kind + ': ' + event.task.title"
                @click="selected = event.task"
              >
                <span>{{ event.kind }}</span>
                {{ event.task.title }}
              </button>
            </li>
          </ul>
        </section>
      </div>
    </div>
    <CatalogTaskDetail
      v-if="selected"
      :key="selected.id"
      :task-id="selected.id"
      :list-id="selected.listId"
      :statuses="statuses"
      :preferences="preferences"
      :zone="zone"
      @close="selected = undefined"
      @changed="load"
    />
  </section>
</template>
