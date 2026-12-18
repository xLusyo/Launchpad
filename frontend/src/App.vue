<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import {
  House,
  Settings,
  Globe2,
  ArrowRight,
  Layers,
  Users,
  Bell,
  Plug,
} from "lucide-vue-next";
import {
  calendar,
  clock,
  greeting,
  systemZone,
  type Preferences,
} from "./time";
import PreferencesForm from "./PreferencesForm.vue";
import StartupSettings from "./StartupSettings.vue";
import DatabaseBackups from "./DatabaseBackups.vue";
import ProjectWorkspace from "./projects/ProjectWorkspace.vue";
import ProjectDashboard from "./projects/advanced/ProjectDashboard.vue";
import CrmWorkspace from "./integrations/CrmWorkspace.vue";
import NotificationInbox from "./integrations/NotificationInbox.vue";
import IntegrationsPage from "./integrations/IntegrationsPage.vue";
import type {
  ProjectNavigation,
  ProjectShortcut,
} from "./projects/organization";
const saved = ref<Preferences>();
const error = ref("");
const page = ref<
  "home" | "projects" | "crm" | "inbox" | "integrations" | "settings"
>("home");
const unread = ref(0);
const now = ref(new Date());
const detected = ref(systemZone());
const zone = computed(() => saved.value?.timezone ?? detected.value);
const shortcutRequest = shallowRef<ProjectNavigation>();
const revision = ref(0);
const restoring = ref(false);
const timer = setInterval(() => {
  now.value = new Date();
  detected.value = systemZone();
  if (saved.value && !restoring.value) void refreshUnread();
}, 10000);
onUnmounted(() => {
  clearInterval(timer);
  window.removeEventListener("keydown", handleShortcut);
});
async function load() {
  error.value = "";
  try {
    saved.value = await invoke<Preferences>("get_settings");
    void refreshUnread();
  } catch (e) {
    error.value = String(e);
  }
}
async function refreshUnread() {
  try {
    unread.value = await invoke<number>("unread_notifications");
  } catch (failure) {
    console.error("Could not refresh the Inbox count.", failure);
  }
}
function handleShortcut(event: KeyboardEvent) {
  if (
    event.defaultPrevented ||
    event.repeat ||
    event.isComposing ||
    event.altKey ||
    (!event.metaKey && !event.ctrlKey) ||
    restoring.value ||
    document.querySelector("dialog[open]")
  )
    return;
  const key = event.key.toLowerCase();
  let target: ProjectShortcut;
  if (key === "k" && !event.shiftKey) target = "search";
  else if (key === "m" && event.shiftKey) target = "my-work";
  else if (key === "e" && event.shiftKey) target = "everything";
  else return;
  event.preventDefault();
  openProjects({ target });
}

function openProjects(request: ProjectNavigation) {
  page.value = "projects";
  shortcutRequest.value = request;
}

async function reloadWorkspace() {
  revision.value++;
  shortcutRequest.value = undefined;
  await load();
}

onMounted(() => {
  void load();
  window.addEventListener("keydown", handleShortcut);
});
</script>
<template>
  <div class="shell" :data-theme="saved?.theme ?? 'system'">
    <aside class="flex flex-col gap-2">
      <strong class="flex items-center gap-3 mb-10"
        ><span class="brand">Λ</span> Launchpad</strong
      >
      <small>Workspace</small>
      <button
        :class="{ active: page === 'home' }"
        :disabled="restoring"
        @click="page = 'home'"
      >
        <House />Home
      </button>
      <button
        :class="{ active: page === 'projects' }"
        :disabled="restoring"
        @click="page = 'projects'"
      >
        <Layers />Projects
      </button>
      <button
        :class="{ active: page === 'crm' }"
        :disabled="restoring"
        @click="page = 'crm'"
      >
        <Users />CRM
      </button>
      <button
        :class="{ active: page === 'inbox' }"
        :disabled="restoring"
        @click="page = 'inbox'"
      >
        <Bell />Inbox
        <span
          v-if="unread"
          class="inbox-badge"
          :aria-label="unread + ' unread'"
          >{{ unread }}</span
        >
      </button>
      <button
        :class="{ active: page === 'integrations' }"
        :disabled="restoring"
        @click="page = 'integrations'"
      >
        <Plug />Integrations
      </button>
      <button
        :class="{ active: page === 'settings' }"
        :disabled="restoring"
        @click="page = 'settings'"
      >
        <Settings />Settings
      </button>
    </aside>
    <main :class="{ 'projects-main': page === 'projects' && saved }">
      <div v-if="error" role="alert">
        {{ error }}<button @click="load">Retry</button>
      </div>
      <template v-else-if="saved">
        <div v-if="page === 'settings'" :inert="restoring">
          <PreferencesForm
            :key="revision"
            :saved="saved"
            :now="now"
            @saved="saved = $event"
          />
          <StartupSettings />
        </div>
        <DatabaseBackups
          v-if="page === 'settings'"
          :preferences="saved"
          :zone="zone"
          @restored="reloadWorkspace"
          @restoring="restoring = $event"
        />
        <KeepAlive :key="revision">
          <ProjectWorkspace
            v-if="page === 'projects'"
            :preferences="saved"
            :zone="zone"
            :now="now"
            :shortcut-request="shortcutRequest"
          />
        </KeepAlive>
        <CrmWorkspace
          v-if="page === 'crm'"
          :preferences="saved"
          :zone="zone"
          @project="openProjects({ target: 'item', itemId: $event })"
          @integrations="page = 'integrations'"
        />
        <NotificationInbox
          v-if="page === 'inbox'"
          :preferences="saved"
          :zone="zone"
          @unread="unread = $event"
        />
        <IntegrationsPage v-if="page === 'integrations'" />
        <section v-if="page === 'home'">
          <small>Personal workspace</small>
          <h1 class="wrap-anywhere">
            {{ greeting(now, zone, saved.displayName) }}
          </h1>
          <div class="hero">
            <div class="flex items-center gap-2"><Globe2 />{{ zone }}</div>
            <div class="text-6xl tracking-tight my-4 tabular-nums">
              {{ clock(now, zone, saved.timeFormat) }}
            </div>
            {{ calendar(now, zone, saved.dateFormat) }}
          </div>
          <button class="mt-4" @click="page = 'settings'">
            Edit settings <ArrowRight />
          </button>
          <ProjectDashboard
            :now="now"
            :zone="zone"
            @work="openProjects({ target: 'my-work', bucket: $event })"
            @calendar="openProjects({ target: 'calendar' })"
          />
        </section>
      </template>
      <p v-else>Loading preferences…</p>
    </main>
  </div>
</template>
