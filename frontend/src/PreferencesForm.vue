<script setup lang="ts">
import { computed, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { calendar, clock, systemZone, type Preferences } from "./time";
const props = defineProps<{ saved: Preferences; now: Date }>();
const emit = defineEmits<{ saved: [Preferences] }>();
const draft = ref({ ...props.saved });
const zones = Array.from(
  new Set(["UTC", systemZone(), ...Intl.supportedValuesOf("timeZone")]),
).sort();
const zone = ref(props.saved.timezone ?? systemZone());
const automatic = ref(!props.saved.timezone);
const busy = ref(false);
const error = ref("");
const success = ref(false);
const preview = computed(() => {
  const name = automatic.value ? systemZone() : zone.value;
  if (!zones.includes(name) && name !== props.saved.timezone) return "";
  return (
    calendar(props.now, name, draft.value.dateFormat) +
    " · " +
    clock(props.now, name, draft.value.timeFormat) +
    " · " +
    name
  );
});
async function save() {
  const settings = {
    ...draft.value,
    displayName: draft.value.displayName.trim(),
    timezone: automatic.value ? null : zone.value,
  };
  busy.value = true;
  error.value = "";
  success.value = false;
  try {
    await invoke("save_settings", { settings });
    emit("saved", settings);
    success.value = true;
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}
</script>
<template>
  <small>Workspace</small>
  <h1>Settings</h1>
  <form
    @submit.prevent="save"
    @input="
      success = false;
      error = '';
    "
  >
    <fieldset :disabled="busy">
      <h2>Profile</h2>
      <label>
        Display name
        <input
          v-model="draft.displayName"
          type="text"
          autocomplete="nickname"
        />
      </label>
      <h2>Appearance</h2>
      <label
        >Theme<select v-model="draft.theme">
          <option value="system">System</option>
          <option value="light">Light</option>
          <option value="dark">Dark</option>
        </select></label
      >
      <h2>Date &amp; time</h2>
      <label
        >Use system time zone<input type="checkbox" v-model="automatic"
      /></label>
      <label v-if="!automatic"
        >Time zone<input
          v-model="zone"
          list="zones"
          required
          @focus="($event.target as HTMLInputElement).select()"
      /></label>
      <datalist id="zones">
        <option v-for="name in zones" :key="name" :value="name" />
      </datalist>
      <label
        >Date format<select v-model="draft.dateFormat">
          <option
            v-for="style in ['short', 'medium', 'long'] as const"
            :key="style"
            :value="style"
          >
            {{ calendar(now, "UTC", style) }}
          </option>
        </select></label
      >
      <label
        >Time format<select v-model="draft.timeFormat">
          <option value="24h">24-hour</option>
          <option value="12h">12-hour</option>
        </select></label
      >
      <label
        >Week starts on<select v-model="draft.firstDayOfWeek">
          <option :value="1">Monday</option>
          <option :value="0">Sunday</option>
        </select></label
      >
      <p class="preview">
        {{ preview || "Choose a time zone from the list." }}
      </p>
      <div class="flex items-center justify-end gap-4 mt-5">
        <span role="alert" v-if="error">{{ error }}</span><span
          role="status"
          v-if="success"
          >Saved</span
        >
        <button class="primary" :disabled="!preview">Save changes</button>
      </div>
    </fieldset>
  </form>
</template>
