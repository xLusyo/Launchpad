<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { ref, onMounted, computed } from "vue";
import { CalendarDays, RefreshCw } from "lucide-vue-next";
import {
  settings,
  writable,
  change,
  refresh,
  observeCalendar,
  type CalendarSettings,
  type ListSetting,
} from "./api";
import CalendarReview from "./CalendarReview.vue";
import "./calendar.css";
const props = defineProps<{ lists: { id: number; name: string }[] }>();
const data = ref<CalendarSettings>();
const selected = ref<number[]>([]),
  primary = ref<number | null>(null),
  listSettings = ref<ListSetting[]>([]);
const busy = ref(false),
  error = ref(""),
  notice = ref(""),
  confirm = ref(false);
const writableSelected = computed(
  () =>
    data.value?.sources.filter(
      (s) =>
        selected.value.includes(s.id) && writable({ ...s, selected: true }),
    ) ?? [],
);
async function load(reset = true) {
  const result = await settings();
  data.value = result;
  if (!reset) return;
  selected.value = result.sources
    .filter((s) => s.selected && s.accessRole !== "unavailable")
    .map((s) => s.id);
  primary.value = result.sources.find((s) => s.isDefault)?.id ?? null;
  listSettings.value = props.lists.map(
    (l) =>
      result.lists.find((r) => r.listId === l.id) ?? {
        listId: l.id,
        syncDeadlines: false,
        sourceId: null,
      },
  );
}
async function run(action: () => Promise<unknown>, message = "") {
  busy.value = true;
  error.value = "";
  notice.value = "";
  try {
    await action();
    await load();
    notice.value = message;
    confirm.value = false;
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}
onMounted(() => run(async () => {}));
observeCalendar(() => {
  if (!busy.value) load(false).catch((e) => (error.value = String(e)));
});
function saveSources() {
  return run(
    () =>
      change({
        kind: "sources",
        selected: selected.value,
        defaultId: writableSelected.value.some((s) => s.id === primary.value)
          ? primary.value
          : null,
      }),
    "Calendar selection saved.",
  );
}
</script>
<template>
  <section class="integration-panel calendar-settings">
    <div class="calendar-line">
      <h2>Google Calendar</h2>
      <button
        v-if="data?.state === 'connected'"
        type="button"
        class="project-button"
        :disabled="busy"
        @click="run(refresh, 'Refresh requested.')"
      >
        <RefreshCw />Refresh
      </button>
    </div>
    <p v-if="error || data?.error" role="alert">{{ error || data?.error }}</p>
    <p v-if="notice" role="status">{{ notice }}</p>
    <template v-if="data">
      <p v-if="data.email">
        <strong>{{ data.email }}</strong> · {{ data.state }}
      </p>
      <p v-if="data.state !== 'connected'">
        Google grants access to events across your calendars. Launchpad syncs
        only calendars you select. Events, guests and offline edits are stored
        on this device and included in local backups.
      </p>
      <p v-if="!data.configured">
        Google sign-in needs a desktop client configured for this build. Local
        calendars and export remain available.
      </p>
      <div class="integration-actions">
        <button
          v-if="data.configured"
          class="primary"
          :disabled="busy"
          @click="run(() => invoke('connect_calendar'))"
        >
          <CalendarDays />{{
            busy
              ? "Please wait…"
              : data.email
                ? "Reconnect Google"
                : "Connect Google Calendar"
          }}
        </button>
        <button
          v-if="data.state === 'connected'"
          :disabled="busy"
          class="project-button"
          @click="
            run(
              () => invoke('disconnect_calendar', { remove: false }),
              'Disconnected. Saved events and pending edits remain on this device.',
            )
          "
        >
          Disconnect
        </button>
        <button
          v-else-if="data.email"
          :disabled="busy"
          class="project-button"
          @click="confirm = !confirm"
        >
          Remove local calendar data
        </button>
      </div>
      <div v-if="confirm">
        <p>
          Remove events, links and preferences from this device? Google events
          and existing backups stay intact.
        </p>
        <button
          class="project-button"
          @click="run(() => invoke('disconnect_calendar', { remove: true }))"
        >
          Confirm removal
        </button>
      </div>
      <fieldset v-if="data.state === 'connected'" :disabled="busy">
        <label v-for="s in data.sources" :key="s.id"
          >{{ s.name }}
          <small>
            {{ s.accessRole }}
            <template v-if="s.lastSyncAt && s.selected">
              · Last synced {{ new Date(s.lastSyncAt).toLocaleString() }}
            </template> </small
          ><input
            v-model="selected"
            type="checkbox"
            :disabled="s.accessRole === 'unavailable'"
            :value="s.id"
        /></label>
        <label
          >Default destination<select v-model="primary">
            <option :value="null">No default</option>
            <option v-for="s in writableSelected" :key="s.id" :value="s.id">
              {{ s.name }}
            </option>
          </select></label
        >
        <button class="project-button" @click="saveSources">
          Save calendars
        </button>
        <details v-if="lists.length">
          <summary>List deadlines and destinations</summary>
          <p>
            Enable deadlines to add all-day events. Existing events stay on
            their original calendar. Review bulk removals before sending.
          </p>
          <div v-for="l in listSettings" :key="l.listId" class="calendar-line">
            <label
              ><input v-model="l.syncDeadlines" type="checkbox" />
              {{ lists.find((item) => item.id === l.listId)?.name }}</label
            >
            <select
              v-model="l.sourceId"
              :aria-label="
                'Calendar for ' +
                lists.find((item) => item.id === l.listId)?.name
              "
            >
              <option :value="null">Use default</option>
              <option
                v-for="s in data.sources.filter(writable)"
                :key="s.id"
                :value="s.id"
              >
                {{ s.name }}
              </option>
            </select>
            <button
              :disabled="
                l.syncDeadlines &&
                !l.sourceId &&
                !data.sources.some((s) => s.isDefault)
              "
              class="project-button"
              @click="
                run(
                  () => change({ kind: 'list', setting: l }),
                  'List settings saved.',
                )
              "
            >
              Save
            </button>
          </div>
        </details>
      </fieldset>
      <CalendarReview :data="data" @changed="run(async () => {})" />
    </template>
  </section>
</template>
