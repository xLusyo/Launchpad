<script setup lang="ts">
import { ref, computed, watch, onMounted, onUnmounted, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";

import { systemZone, type Preferences } from "./time";
import PreferencesForm from "./PreferencesForm.vue";
import { useBuildInfo } from "./buildInfo";
import { useUpdates } from "./updates/useUpdates";
import UpdateSettings from "./updates/UpdateSettings.vue";
import UpdateNotice from "./updates/UpdateNotice.vue";
import StartupSettings from "./StartupSettings.vue";
import DatabaseBackups from "./DatabaseBackups.vue";
import MainSidebar from "./MainSidebar.vue";
import WorkspaceHeader from "./WorkspaceHeader.vue";
import {
  currentDestination,
  type Destination,
  type WorkspacePage,
} from "./navigation";
import { useOrganization } from "./projects/useOrganization";
import type { CrmRequest } from "./integrations/types";
import ProjectWorkspace from "./projects/ProjectWorkspace.vue";
import ProjectDashboard from "./dashboard/ProjectDashboard.vue";
import CrmWorkspace from "./integrations/CrmWorkspace.vue";
import NotificationInbox from "./integrations/NotificationInbox.vue";
import IntegrationsPage from "./integrations/IntegrationsPage.vue";
import type {
  ProjectNavigation,
  ProjectSelection,
  ProjectShortcut,
} from "./projects/organization";

const { googleCalendar, releaseVersion: version } = useBuildInfo();
const updates = useUpdates();

function reconnectCalendar() {
  void invoke("refresh_calendar").catch((failure) =>
    console.error("Calendar refresh failed.", failure),
  );
}

onUnmounted(() => window.removeEventListener("online", reconnectCalendar));
const saved = ref<Preferences>();
const error = ref("");
const content = ref<HTMLElement>();
const page = ref<WorkspacePage>("home");
const unread = ref(0);
const now = ref(new Date());
const detected = ref(systemZone());
const zone = computed(() => saved.value?.timezone ?? detected.value);
const shortcutRequest = shallowRef<ProjectNavigation>();
const projects = useOrganization();
const { organization, tree, activeLists, error: projectError } = projects;
const selection = ref<ProjectSelection>(null);
const active = computed(() => currentDestination(page.value, selection.value));
const crmRequest = shallowRef<CrmRequest>();
const revision = ref(0);
const databaseBusy = ref(false);
const timer = setInterval(() => {
  now.value = new Date();
  detected.value = systemZone();
  if (saved.value && !databaseBusy.value) void refreshUnread();
}, 10000);
onUnmounted(() => {
  clearInterval(timer);
  window.removeEventListener("keydown", handleShortcut);
});
async function load() {
  error.value = "";
  try {
    saved.value = await invoke<Preferences>("get_settings");
    void projects.load();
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
    databaseBusy.value ||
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

function openCrm(request?: CrmRequest) {
  crmRequest.value = request;
  page.value = "crm";
}

function go(target: Destination) {
  if (target === "projects") return openProjects({ target: "overview" });
  if (
    target === "my-work" ||
    target === "everything" ||
    target === "calendar" ||
    target === "archive"
  )
    return openProjects({ target });
  if (target === "crm") return openCrm();
  page.value = target;
}

async function reloadWorkspace() {
  revision.value++;
  selection.value = null;
  shortcutRequest.value = undefined;
  organization.value = undefined;
  await load();
}

watch([page, shortcutRequest, selection], () => {
  content.value?.scrollTo(0, 0);
});
onMounted(() => {
  void load();
  if (version) void updates.check();
  if (googleCalendar) window.addEventListener("online", reconnectCalendar);
  window.addEventListener("keydown", handleShortcut);
});
</script>
<template>
  <div class="shell" :data-theme="saved?.theme ?? 'system'">
    <MainSidebar
      :active="active"
      :unread="unread"
      :restoring="databaseBusy || !saved"
      :selection="page === 'projects' ? selection : null"
      :projects="projects"
      @go="go"
      @navigate="openProjects"
    />
    <div class="workspace">
      <WorkspaceHeader
        v-if="saved"
        :active="active"
        :preferences="saved"
        :now="now"
        :zone="zone"
        :restoring="databaseBusy"
        @settings="page = 'settings'"
      />
      <UpdateNotice
        v-if="version && saved"
        :updates="updates"
        :version="version"
        :blocked="databaseBusy"
      />
      <main ref="content" :class="'page-' + page">
        <div
          v-if="projectError && page !== 'projects'"
          role="alert"
          class="project-error"
        >
          {{ projectError }}
          <button @click="projects.load">Refresh projects</button>
        </div>
        <div v-if="error" role="alert">
          {{ error }}<button @click="load">Retry</button>
        </div>
        <template v-else-if="saved">
          <div v-if="page === 'settings'" :inert="databaseBusy">
            <PreferencesForm
              :key="revision"
              :saved="saved"
              :now="now"
              @saved="saved = $event"
            />
            <StartupSettings />
            <UpdateSettings
              v-if="version"
              :version="version"
              :updates="updates"
            />
          </div>
          <DatabaseBackups
            v-if="page === 'settings'"
            :preferences="saved"
            :zone="zone"
            @maintaining="databaseBusy = $event"
            @restored="reloadWorkspace"
          />
          <KeepAlive :key="revision">
            <ProjectWorkspace
              v-if="page === 'projects'"
              :preferences="saved"
              :zone="zone"
              :now="now"
              :shortcut-request="shortcutRequest"
              :projects="projects"
              v-model:selection="selection"
            />
          </KeepAlive>
          <CrmWorkspace
            v-if="page === 'crm'"
            :request="crmRequest"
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
          <IntegrationsPage
            :lists="activeLists"
            v-if="page === 'integrations'"
          />
          <ProjectDashboard
            v-if="page === 'home' && organization"
            :organization="organization"
            :tree="tree"
            :lists="activeLists"
            :preferences="saved"
            :now="now"
            :zone="zone"
            @navigate="openProjects"
            @crm="openCrm"
            @changed="revision++"
          />
          <p v-else-if="page === 'home' && !projectError" role="status">
            Loading dashboard…
          </p>
        </template>
        <p v-else>Loading preferences…</p>
      </main>
    </div>
  </div>
</template>
