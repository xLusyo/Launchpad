<script setup lang="ts">
import { onUnmounted, ref, watch } from "vue";
import { PanelLeftClose, PanelLeftOpen, Search } from "lucide-vue-next";
import { navigation, type Destination } from "./navigation";
import ProjectSidebar from "./projects/ProjectSidebar.vue";
import type { ProjectState } from "./projects/useOrganization";
import type {
  ProjectNavigation,
  ProjectSelection,
} from "./projects/organization";

const props = defineProps<{
  unread: number;
  restoring: boolean;
  active: Destination;
  projects: ProjectState;
  selection: ProjectSelection;
}>();
const emit = defineEmits<{
  go: [target: Destination];
  navigate: [request: ProjectNavigation];
}>();
const primary = [
  "inbox",
  "home",
  "my-work",
  "everything",
  "projects",
  "calendar",
  "crm",
] as const;
const utilities = ["integrations", "settings"] as const;
const compact = window.matchMedia("(max-width: 900px)");
const isCollapsed = ref(compact.matches);
function resizeSidebar() {
  isCollapsed.value = compact.matches;
}
compact.addEventListener("change", resizeSidebar);
onUnmounted(() => compact.removeEventListener("change", resizeSidebar));
watch([() => props.active, () => props.selection], () => {
  if (window.matchMedia("(max-width:600px)").matches) isCollapsed.value = true;
});
const shortcut = /Mac/.test(navigator.platform) ? "⌘ K" : "Ctrl K";
</script>

<template>
  <aside
    id="main-sidebar"
    class="main-sidebar"
    :class="{ 'is-collapsed': isCollapsed }"
  >
    <div class="sidebar-brand">
      <img src="/app.svg" width="26" height="26" alt="" />
      <strong>Launchpad</strong>
      <button
        type="button"
        class="sidebar-toggle"
        aria-controls="main-sidebar"
        :aria-expanded="!isCollapsed"
        :aria-label="isCollapsed ? 'Expand sidebar' : 'Collapse sidebar'"
        :title="isCollapsed ? 'Expand sidebar' : 'Collapse sidebar'"
        @click="isCollapsed = !isCollapsed"
      >
        <PanelLeftOpen v-if="isCollapsed" /><PanelLeftClose v-else />
      </button>
    </div>
    <div class="sidebar-body" :inert="restoring">
      <div class="sidebar-scroll">
        <nav class="sidebar-navigation" aria-label="Workspace">
          <button
            title="Search tasks"
            class="sidebar-search"
            @click="emit('navigate', { target: 'search' })"
          >
            <Search /><span>Search</span><kbd>{{ shortcut }}</kbd>
          </button>
          <button
            v-for="key in primary"
            :key="key"
            :aria-current="active === key ? 'page' : undefined"
            :title="navigation[key].label"
            @click="emit('go', key)"
          >
            <component :is="navigation[key].icon" aria-hidden="true" />
            <span>{{ navigation[key].label }}</span>
            <template v-if="key === 'inbox' && unread">
              <b class="inbox-badge" aria-hidden="true">{{
                isCollapsed ? "" : unread
              }}</b>
              <span class="sr-only">{{ unread }} unread</span>
            </template>
          </button>
        </nav>
        <ProjectSidebar
          v-show="!isCollapsed"
          :projects="projects"
          :selection="selection"
          @navigate="emit('navigate', $event)"
        />
      </div>
      <nav class="sidebar-navigation sidebar-utilities" aria-label="Tools">
        <button
          v-for="key in utilities"
          :key="key"
          :title="navigation[key].label"
          :aria-current="active === key ? 'page' : undefined"
          @click="emit('go', key)"
        >
          <component :is="navigation[key].icon" aria-hidden="true" /><span>{{
            navigation[key].label
          }}</span>
        </button>
      </nav>
    </div>
  </aside>
</template>

<style scoped>
.main-sidebar {
  display: flex;
  flex-direction: column;
  width: clamp(203px, 18vw, 252px);
  background: var(--soft);
  border-right: 1px solid var(--border);
  min-height: 0;
}
.sidebar-body,
.sidebar-navigation {
  display: flex;
  flex-direction: column;
}
.sidebar-body {
  flex: 1;
  min-height: 0;
  padding: 0 0 12px;
  gap: 0;
}
.sidebar-scroll {
  overflow: auto;
  padding: 10px 11px 14px;
}
.sidebar-scroll .sidebar-navigation {
  margin-bottom: 18px;
}
.sidebar-brand {
  display: flex;
  align-items: center;
  flex: none;
  height: var(--header-height);
  padding: 0 15px 0 20px;
  gap: 8px;
  font-size: 17px;
  letter-spacing: -0.5px;
}
.sidebar-toggle {
  padding: 5px;
  margin-left: auto;
  color: var(--muted);
}
.sidebar-navigation {
  gap: 2px;
}
.sidebar-navigation button {
  position: relative;
  font-weight: 480;
  text-align: left;
  padding: 8px 10px;
  min-height: 36px;
  border: 1px solid transparent;
  color: var(--secondary);
}
.sidebar-navigation [aria-current="page"] {
  background: var(--paper);
  border-color: var(--border);
  box-shadow: var(--shadow);
  font-weight: 640;
  color: var(--ink);
}
.sidebar-navigation [aria-current="page"] svg {
  color: var(--accent);
}
.sidebar-search kbd {
  margin-left: auto;
  color: var(--muted);
  font: inherit;
  font-size: 11px;
  background: var(--paper);
  padding: 1px 5px;
  border-radius: 5px;
  border: 1px solid var(--border);
}
.sidebar-utilities {
  margin: auto 11px 0;
  padding-top: 8px;
  border-top: 1px solid var(--border);
}
.inbox-badge {
  margin-left: auto;
  padding: 1px 6px;
  border-radius: 6px;
  background: var(--mint);
  color: var(--accent);
  font-size: 11px;
}
.is-collapsed {
  width: 60px;
}
.is-collapsed .sidebar-scroll {
  padding-inline: 9px;
}
.is-collapsed .sidebar-utilities {
  margin-inline: 9px;
}
.is-collapsed :is(.sidebar-brand img, .sidebar-brand strong, kbd) {
  display: none;
}
.is-collapsed .sidebar-navigation span {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
}
.is-collapsed :is(.sidebar-brand, button) {
  justify-content: center;
  padding-inline: 0;
}
.is-collapsed .sidebar-toggle {
  margin: 0;
  padding: 6px;
}
.is-collapsed .inbox-badge {
  position: absolute;
  top: 6px;
  left: calc(50% + 4px);
  width: 8px;
  height: 8px;
  padding: 0;
  border-radius: 50%;
  background: var(--accent);
}
@media (max-height: 810px) {
  .sidebar-navigation button {
    padding-block: 5px;
    min-height: 31px;
  }
  .sidebar-scroll {
    padding-block: 5px;
  }
  .sidebar-scroll .sidebar-navigation {
    margin-bottom: 14px;
  }
}
@media (max-width: 600px) {
  .main-sidebar:not(.is-collapsed) {
    position: fixed;
    inset: 0 auto 0 0;
    z-index: 2;
    box-shadow: 0 0 0 100vw rgb(12 24 34 / 20%);
  }
}
</style>
