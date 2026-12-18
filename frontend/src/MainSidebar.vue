<script lang="ts">
import {
  Bell,
  House,
  Layers,
  PanelLeftClose,
  PanelLeftOpen,
  Plug,
  Settings,
  Users,
} from "lucide-vue-next";

const navigationItems = [
  { page: "home", label: "Home", icon: House },
  { page: "projects", label: "Projects", icon: Layers },
  { page: "crm", label: "CRM", icon: Users },
  { page: "inbox", label: "Inbox", icon: Bell },
  { page: "integrations", label: "Integrations", icon: Plug },
  { page: "settings", label: "Settings", icon: Settings },
] as const;

export type WorkspacePage = (typeof navigationItems)[number]["page"];
</script>

<script setup lang="ts">
import { ref } from "vue";

defineProps<{ unread: number; restoring: boolean }>();
const page = defineModel<WorkspacePage>("page", { required: true });
const isCollapsed = ref(false);
</script>

<template>
  <aside
    id="main-sidebar"
    class="main-sidebar"
    :class="{ 'is-collapsed': isCollapsed }"
  >
    <strong class="sidebar-brand">
      <span class="brand-mark" aria-hidden="true">Λ</span>
      <span :class="{ 'sr-only': isCollapsed }">Launchpad</span>
    </strong>
    <nav class="sidebar-navigation" aria-label="Workspace">
      <small aria-hidden="true">Workspace</small>
      <button
        v-for="item in navigationItems"
        :key="item.page"
        type="button"
        :class="{ active: page === item.page }"
        :aria-current="page === item.page ? 'page' : undefined"
        :disabled="restoring"
        :title="isCollapsed ? item.label : undefined"
        @click="page = item.page"
      >
        <component :is="item.icon" aria-hidden="true" />
        <span :class="{ 'sr-only': isCollapsed }">{{ item.label }}</span>
        <template v-if="item.page === 'inbox' && unread">
          <span class="inbox-badge" aria-hidden="true">{{
            isCollapsed ? "" : unread
          }}</span>
          <span class="sr-only">{{ unread }} unread</span>
        </template>
      </button>
    </nav>
    <button
      type="button"
      class="sidebar-toggle"
      aria-controls="main-sidebar"
      :aria-expanded="!isCollapsed"
      :aria-label="isCollapsed ? 'Expand sidebar' : 'Collapse sidebar'"
      :title="isCollapsed ? 'Expand sidebar' : undefined"
      @click="isCollapsed = !isCollapsed"
    >
      <PanelLeftOpen v-if="isCollapsed" aria-hidden="true" />
      <PanelLeftClose v-else aria-hidden="true" />
      <span v-if="!isCollapsed">Collapse</span>
    </button>
  </aside>
</template>

<style scoped>
.main-sidebar {
  display: flex;
  flex-direction: column;
  gap: 8px;
  width: var(--expanded-sidebar-width, 210px);
  padding: 28px var(--expanded-sidebar-padding, 16px);
  background: var(--soft);
  border-right: 1px solid var(--border);
  overflow-y: auto;
}

.sidebar-brand {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 40px;
}

.brand-mark {
  padding: 6px 11px;
  border-radius: 10px;
  background: #215846;
  color: #cafa94;
  font-weight: 800;
}

.sidebar-navigation {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.sidebar-navigation small {
  padding-left: 12px;
}

.main-sidebar button {
  position: relative;
  padding-inline: 10px;
}

.main-sidebar button > svg {
  flex-shrink: 0;
}

.sidebar-toggle {
  margin-top: auto;
  color: var(--muted);
}

.inbox-badge {
  margin-left: auto;
  padding: 1px 5px;
  border-radius: 8px;
  background: var(--mint);
  font-size: 11px;
}

.main-sidebar.is-collapsed {
  width: 64px;
  padding-inline: 10px;
  overflow-x: hidden;
}

.is-collapsed :is(.sidebar-brand, button) {
  justify-content: center;
}

.is-collapsed .sidebar-navigation small {
  visibility: hidden;
}

.is-collapsed .inbox-badge {
  position: absolute;
  top: 7px;
  left: calc(50% + 5px);
  width: 8px;
  height: 8px;
  padding: 0;
  border: 1px solid var(--soft);
  background: var(--ink);
}
</style>
