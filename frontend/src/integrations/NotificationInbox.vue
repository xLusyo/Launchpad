<script setup lang="ts">
import { onMounted, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Bell, BellOff, CheckCheck, RefreshCw } from "lucide-vue-next";
import { calendar, clock, type Preferences } from "../time";
import TaskLinkDetail from "./TaskLinkDetail.vue";
import type { Inbox } from "./types";
import "./integrations.css";

const props = defineProps<{ preferences: Preferences; zone: string }>();
const emit = defineEmits<{ unread: [count: number] }>();
const inbox = shallowRef<Inbox>();
const busy = ref(false);
const error = ref("");
const task = shallowRef<{ taskId: number; listId: number }>();

function timestamp(value: string) {
  const date = new Date(value);
  return `${calendar(date, props.zone, props.preferences.dateFormat)} · ${clock(date, props.zone, props.preferences.timeFormat)}`;
}
async function run(command: string, args?: Record<string, unknown>) {
  if (busy.value) return;
  busy.value = true;
  error.value = "";
  try {
    inbox.value = await invoke<Inbox>(command, args);
    emit("unread", inbox.value.unread);
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
function load() {
  return run("get_inbox");
}
function read(id: number | null) {
  return run("mark_notifications_read", { id });
}
function toggle() {
  return run("set_desktop_notifications", {
    enabled: !inbox.value?.desktopEnabled,
  });
}
function openTask(id: number, taskId: number, listId: number) {
  task.value = { taskId, listId };
  void read(id);
}
onMounted(load);
</script>

<template>
  <section class="integration-workspace" aria-labelledby="inbox-title">
    <div class="integration-heading">
      <h1 id="inbox-title">Inbox</h1>
      <div class="integration-actions">
        <button
          type="button"
          class="project-button"
          :disabled="busy"
          @click="load"
        >
          <RefreshCw /> Check reminders
        </button>
        <button
          v-if="inbox?.unread"
          type="button"
          :disabled="busy"
          @click="read(null)"
        >
          <CheckCheck /> Mark all read
        </button>
      </div>
    </div>
    <div v-if="inbox" class="integration-panel">
      <div class="integration-heading">
        <strong
          >Desktop notifications
          {{ inbox.desktopEnabled ? "on" : "off" }}</strong
        >
        <button
          type="button"
          class="project-button"
          :disabled="busy"
          @click="toggle"
        >
          <BellOff v-if="inbox.desktopEnabled" /><Bell v-else />
          {{
            inbox.desktopEnabled
              ? "Turn off desktop alerts"
              : "Turn on desktop alerts"
          }}
        </button>
      </div>
      <p>
        Task reminders and automation alerts stay in the Inbox. Desktop alerts
        can appear while the app is running.
      </p>
    </div>
    <p v-if="error" role="alert" class="project-error">{{ error }}</p>
    <p v-if="busy && !inbox" role="status">Loading Inbox…</p>
    <p v-else-if="inbox && !inbox.items.length" class="project-empty">
      No alerts yet.
    </p>
    <ul v-else-if="inbox" class="project-items integration-records">
      <li
        v-for="item in inbox.items"
        :key="item.id"
        :data-unread="!item.readAt"
      >
        <div class="integration-heading">
          <div>
            <small>{{
              item.kind === "reminder" ? "Due-date reminder" : "Automation"
            }}</small>
            <strong class="inbox-title">{{ item.title }}</strong>
            <p>{{ item.message }}</p>
            <time :datetime="item.createdAt">{{
              timestamp(item.createdAt)
            }}</time>
            <p v-if="item.desktopState === 'failed'">
              Desktop alert could not be sent.
            </p>
          </div>
          <div class="integration-actions">
            <button
              v-if="item.taskId !== null && item.listId !== null"
              type="button"
              class="project-button"
              @click="openTask(item.id, item.taskId, item.listId)"
            >
              Open task
            </button>
            <button
              v-if="!item.readAt"
              type="button"
              :disabled="busy"
              @click="read(item.id)"
            >
              Mark read
            </button>
          </div>
        </div>
      </li>
    </ul>
    <TaskLinkDetail
      v-if="task"
      :key="task.taskId"
      :task-id="task.taskId"
      :list-id="task.listId"
      :preferences="preferences"
      :zone="zone"
      @close="
        task = undefined;
        load();
      "
    />
  </section>
</template>
