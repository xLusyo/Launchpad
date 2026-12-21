<script setup lang="ts">
import { onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useBuildInfo } from "./buildInfo";
import { DatabaseBackup } from "lucide-vue-next";
import { calendar, clock, type Preferences } from "./time";

interface Backup {
  id: string;
  createdAt: number;
  bytes: number;
}

const { googleCalendar } = useBuildInfo();
const props = defineProps<{ preferences: Preferences; zone: string }>();
const emit = defineEmits<{
  restored: [];
  maintaining: [boolean];
}>();
const backups = ref<Backup[]>([]);
const directory = ref("");
const error = ref("");
const notice = ref("");
const busy = ref(false);
const selected = ref<Backup>();

function timestamp(backup: Backup) {
  const time = new Date(backup.createdAt);
  return `${calendar(time, props.zone, props.preferences.dateFormat)} · ${clock(time, props.zone, props.preferences.timeFormat)}`;
}

async function refresh() {
  const result = await invoke<{ directory: string; backups: Backup[] }>(
    "list_backups",
  );
  backups.value = result.backups;
  directory.value = result.directory;
}

async function run(action: () => Promise<void>) {
  busy.value = true;
  error.value = "";
  notice.value = "";
  try {
    await action();
    await refresh();
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
onMounted(() => void run(async () => {}));

async function maintain(action: () => Promise<void>) {
  emit("maintaining", true);
  try {
    await run(action);
  } finally {
    emit("maintaining", false);
  }
}

function createBackup() {
  void maintain(async () => {
    await invoke<Backup>("create_backup");
    notice.value = "Backup created.";
  });
}

function restoreBackup() {
  if (!selected.value) return;
  const id = selected.value.id;
  void maintain(async () => {
    await invoke<Backup>("restore_backup", { id });
    selected.value = undefined;
    notice.value =
      "Database restored. A recovery backup of the previous data is available.";
    emit("restored");
  });
}
</script>

<template>
  <section class="database-backups" aria-labelledby="backups-title">
    <h2 id="backups-title">Database backups</h2>
    <p v-if="!googleCalendar">
      Backups include your workspace, attachments and preferences.
    </p>
    <p v-else>
      Backups include saved calendar events, guest addresses and offline edits.
      Google sign-in credentials stay on this device.
    </p>
    <p v-if="directory" class="backup-directory">{{ directory }}</p>
    <p v-if="error" role="alert" class="project-error">
      {{ error }}
      <button type="button" :disabled="busy" @click="run(async () => {})">
        Refresh
      </button>
    </p>
    <p v-if="notice" role="status">{{ notice }}</p>
    <button
      class="project-button"
      type="button"
      :disabled="busy"
      @click="createBackup"
    >
      <DatabaseBackup /> Create backup
    </button>
    <div v-if="selected" class="backup-confirm">
      <p role="alert">
        Restore the backup from {{ timestamp(selected) }}? This replaces the
        workspace and preferences. A recovery backup will be created first.
      </p>
      <div class="project-actions">
        <button
          class="primary"
          type="button"
          :disabled="busy"
          @click="restoreBackup"
        >
          Restore backup
        </button>
        <button type="button" :disabled="busy" @click="selected = undefined">
          Cancel
        </button>
      </div>
    </div>
    <p v-if="!busy && !backups.length" class="project-empty">
      No local backups.
    </p>
    <ul v-else-if="backups.length" class="project-items">
      <li v-for="backup in backups" :key="backup.id" class="archive-item">
        <div>
          <strong>{{ timestamp(backup) }}</strong>
          <p>{{ Math.ceil(backup.bytes / 1024) }} KB · {{ backup.id }}</p>
        </div>
        <button
          class="project-button"
          type="button"
          :disabled="busy"
          @click="selected = backup"
        >
          Restore
        </button>
      </li>
    </ul>
  </section>
</template>
