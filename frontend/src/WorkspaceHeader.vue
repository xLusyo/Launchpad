<script setup lang="ts">
import { CalendarDays, Clock3, UserRound } from "lucide-vue-next";
import { calendar, clock, greeting, type Preferences } from "./time";
import { navigation, initials, type Destination } from "./navigation";
defineProps<{
  active: Destination;
  preferences: Preferences;
  zone: string;
  now: Date;
  restoring: boolean;
}>();
defineEmits<{ settings: [] }>();
</script>

<template>
  <header class="workspace-header">
    <strong
      ><component :is="navigation[active].icon" />{{
        navigation[active].label
      }}</strong
    >
    <span v-if="active === 'home'" class="welcome">{{
      greeting(now, zone, preferences.displayName)
    }}</span>
    <div class="header-tools">
      <span class="header-date"
        ><CalendarDays />{{ calendar(now, zone, preferences.dateFormat) }}</span
      >
      <span :title="zone"
        ><Clock3 />{{ clock(now, zone, preferences.timeFormat) }}
        <span class="zone">{{ zone }}</span></span
      >
      <button
        :disabled="restoring"
        title="Edit settings"
        aria-label="Edit settings"
        @click="$emit('settings')"
      >
        <template v-if="preferences.displayName.trim()">{{
          initials(preferences.displayName)
        }}</template>
        <UserRound v-else />
      </button>
    </div>
  </header>
</template>

<style scoped>
.workspace-header,
strong,
.header-tools,
.header-tools span {
  display: flex;
  align-items: center;
  gap: 8px;
}
.workspace-header {
  height: var(--header-height);
  padding: 0 var(--gutter);
  border-bottom: 1px solid var(--border);
  color: var(--muted);
  font-size: 13px;
  gap: 18px;
}
strong {
  font-size: 14px;
  font-weight: 650;
  color: var(--ink);
  white-space: nowrap;
}
.welcome {
  border-left: 1px solid var(--border);
  padding-left: 18px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.header-tools {
  margin-left: auto;
  font-size: 12px;
  gap: 18px;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
.header-tools svg {
  width: 15px;
  height: 15px;
}
.header-tools button {
  background: var(--mint);
  color: var(--accent);
  border-radius: 50%;
  width: 32px;
  height: 32px;
  justify-content: center;
  padding: 0;
  font-weight: 650;
}
.header-tools button:hover {
  box-shadow: 0 0 0 2px var(--accent);
}
@media (max-width: 1060px) {
  .header-tools .zone {
    display: none;
  }
}
@media (max-width: 820px) {
  .welcome {
    display: none;
  }
}
@media (max-width: 700px) {
  .header-tools .header-date {
    display: none;
  }
}
@media (max-width: 530px) {
  .header-tools span {
    display: none;
  }
}
</style>
