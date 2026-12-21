<script setup lang="ts">
import { RefreshCw } from "lucide-vue-next";
import type { Updates } from "./useUpdates";

const props = defineProps<{ updates: Updates; version: string }>();
const { state } = props.updates;
</script>

<template>
  <section class="mt-8" aria-labelledby="updates-title">
    <h2 id="updates-title">Software updates</h2>
    <div class="version-row">
      <div>
        <strong>Launchpad {{ version }}</strong>
        <p v-if="state.error" role="alert">{{ state.error }}</p>
        <p v-else role="status">
          <template v-if="state.checking">Checking for updates…</template>
          <template v-else-if="state.offer"
            >Version {{ state.offer.version }} is available.</template
          >
          <template v-else>Launchpad is up to date.</template>
        </p>
      </div>
      <button
        type="button"
        class="project-button"
        :disabled="state.checking || state.installing"
        @click="updates.check"
      >
        <RefreshCw aria-hidden="true" />
        {{ state.error ? "Try again" : "Check for Updates" }}
      </button>
    </div>
  </section>
</template>

<style scoped>
.version-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  overflow-wrap: anywhere;
}
.version-row p[role="status"] {
  color: var(--muted);
}
</style>
