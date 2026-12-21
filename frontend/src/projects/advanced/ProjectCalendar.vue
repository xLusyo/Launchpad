<script setup lang="ts">
import { ref, shallowRef, watch, computed, onMounted } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { ChevronLeft, ChevronRight, Plus, RefreshCw } from "lucide-vue-next";
import FullCalendar from "@fullcalendar/vue3";
import type { CalendarOptions } from "@fullcalendar/core";
import dayGridPlugin from "@fullcalendar/daygrid";
import timeGridPlugin from "@fullcalendar/timegrid";
import listPlugin from "@fullcalendar/list";
import luxonPlugin from "@fullcalendar/luxon3";
import type { Preferences } from "../../time";
import type { Status } from "../organization";
import type { Task } from "../tasks/tasks";
import type { TaskCatalogData } from "../catalog/catalog";
import CatalogTaskDetail from "../catalog/CatalogTaskDetail.vue";
import {
  settings,
  refresh,
  writable,
  observeCalendar,
  type Entry,
  type CalendarSettings,
} from "../../calendar/api";
import { useBuildInfo } from "../../buildInfo";
import { schedule, type Occurrence } from "../../calendar/schedule";
import EventEditor from "../../calendar/EventEditor.vue";
import CalendarReview from "../../calendar/CalendarReview.vue";
import "./advanced.css";
import "./calendar.css";
import "../../calendar/calendar.css";

const { googleCalendar } = useBuildInfo();
const props = defineProps<{
  preferences: Preferences;
  zone: string;
  now: Date;
  lists: { id: number; name: string }[];
  statuses: Status[];
  initialListId: number | null;
}>();
const calendar = ref<InstanceType<typeof FullCalendar>>();
const list = ref(props.initialListId);
const selected = shallowRef<Task>();
const editing = shallowRef<{ entry?: Entry; time?: Occurrence }>();
const data = shallowRef<CalendarSettings>();
const hidden = ref<number[]>([]);
const period = ref(""),
  view = ref("dayGridMonth"),
  error = ref(""),
  busy = ref(false);
const views = [
  ["timeGridDay", "Day"],
  ["timeGridWeek", "Week"],
  ["dayGridMonth", "Month"],
  ["listMonth", "Agenda"],
];
const sources = computed(
  () => data.value?.sources.filter((s) => s.selected) ?? [],
);
const api = () => calendar.value?.getApi();
const options: CalendarOptions = {
  plugins: [dayGridPlugin, timeGridPlugin, listPlugin, luxonPlugin],
  initialView: view.value,
  timeZone: props.zone,
  firstDay: props.preferences.firstDayOfWeek,
  headerToolbar: false,
  height: "auto",
  nowIndicator: true,
  dayMaxEvents: 4,
  eventTimeFormat: {
    hour: "numeric",
    minute: "2-digit",
    hour12: props.preferences.timeFormat === "12h",
  },
  eventInteractive: true,
  slotLabelFormat: {
    hour: "numeric",
    minute: "2-digit",
    hour12: props.preferences.timeFormat === "12h",
  },
  noEventsContent: "No events or task dates this month.",
  datesSet(info) {
    period.value = info.view.title;
    view.value = info.view.type;
  },
  loading(value) {
    busy.value = value;
  },
  eventClick(info) {
    const { task, entry, time } = info.event.extendedProps;
    if (task) selected.value = task;
    else editing.value = { entry, time };
  },
  events: async (range: { startStr: string; endStr: string }) => {
    const [tasks, entries] = await Promise.all([
      invoke<TaskCatalogData>("get_task_catalog"),
      !googleCalendar
        ? []
        : invoke<Entry[]>("calendar_events", {
            start: range.startStr.slice(0, 10),
            end: range.endStr.slice(0, 10),
          }),
    ]);
    return schedule(
      entries,
      tasks.tasks,
      list.value,
      new Set(hidden.value),
      range.startStr.slice(0, 10),
      range.endStr.slice(0, 10),
      (message) => (error.value = message),
    );
  },
  eventSourceFailure(failure) {
    error.value = String(failure);
  },
};
async function load() {
  error.value = "";
  try {
    if (googleCalendar) data.value = await settings();
    api()?.refetchEvents();
  } catch (e) {
    error.value = String(e);
  }
}
async function sync() {
  try {
    await refresh();
    await load();
  } catch (e) {
    error.value = String(e);
  }
}
watch(
  () => props.initialListId,
  (id) => (list.value = id),
);
watch([list, hidden], () => api()?.refetchEvents(), { deep: true });
watch(
  () => props.zone,
  (z) => api()?.setOption("timeZone", z),
);
if (googleCalendar) {
  onMounted(async () => {
    try {
      data.value = await settings();
    } catch (e) {
      error.value = String(e);
    }
  });
  observeCalendar(load);
}
</script>
<template>
  <section class="unified-calendar" aria-label="Project calendar">
    <div class="calendar-toolbar">
      <div class="advanced-actions">
        <button
          class="icon-button"
          aria-label="Previous period"
          @click="api()?.prev()"
        >
          <ChevronLeft /></button
        ><button
          class="icon-button"
          aria-label="Next period"
          @click="api()?.next()"
        >
          <ChevronRight />
        </button>
        <h2 aria-live="polite">{{ period }}</h2>
        <button class="project-button" @click="api()?.today()">Today</button>
      </div>
      <div class="view-switch">
        <button
          v-for="[key, name] in views"
          :key="key"
          :aria-pressed="view === key"
          @click="api()?.changeView(key)"
        >
          {{ name }}
        </button>
      </div>
    </div>
    <div class="calendar-toolbar">
      <div class="advanced-actions">
        <select v-model="list" aria-label="Calendar List">
          <option :value="null">All Lists</option>
          <option v-for="l in lists" :key="l.id" :value="l.id">
            {{ l.name }}
          </option>
        </select>
        <button
          v-for="s in sources"
          :key="s.id"
          :aria-pressed="!hidden.includes(s.id)"
          class="calendar-source"
          @click="
            hidden = hidden.includes(s.id)
              ? hidden.filter((id) => id !== s.id)
              : [...hidden, s.id]
          "
        >
          {{ s.name }}
        </button>
      </div>
      <div v-if="data?.email" class="advanced-actions">
        <small v-if="data.state === 'connected' && !sources.length"
          >Select calendars in Integrations</small
        >
        <small v-if="data.state !== 'connected'"
          >Sync paused · Reconnect in Integrations</small
        >
        <button
          class="icon-button"
          aria-label="Refresh Google Calendar"
          :disabled="busy"
          @click="sync"
        >
          <RefreshCw />
        </button>
        <button
          v-if="sources.some(writable)"
          class="primary"
          @click="editing = {}"
        >
          <Plus />New event
        </button>
      </div>
    </div>
    <p v-if="error || data?.error" role="alert" class="project-error">
      {{ error || data?.error
      }}<button @click="googleCalendar ? sync() : load()">Retry</button>
    </p>
    <CalendarReview v-if="data" :data="data" @changed="load" />
    <div class="calendar-scroll">
      <FullCalendar ref="calendar" :options="options" />
    </div>
    <EventEditor
      v-if="editing && data"
      :entry="editing.entry"
      :time="editing.time"
      :data="data"
      :zone="zone"
      @close="editing = undefined"
      @saved="
        editing = undefined;
        load();
      "
    />
    <CatalogTaskDetail
      v-if="selected"
      :key="selected.id"
      :task-id="selected.id"
      :list-id="selected.listId"
      :statuses="statuses.filter((s) => s.listId === selected?.listId)"
      :preferences="preferences"
      :zone="zone"
      @close="selected = undefined"
      @changed="load"
    />
  </section>
</template>
