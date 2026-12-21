<script setup lang="ts">
import { ref } from "vue";
import { ArrowDownToLine } from "lucide-vue-next";
import type { Updates } from "./useUpdates";

const props = defineProps<{
  updates: Updates;
  version: string;
  blocked: boolean;
}>();
const { state } = props.updates;
const dialog = ref<HTMLDialogElement>();

function later() {
  if (state.installing) return;
  dialog.value?.close();
  props.updates.defer();
}
</script>

<template>
  <div
    v-if="state.offer && !state.deferred"
    class="update-notice"
    role="status"
  >
    <ArrowDownToLine aria-hidden="true" />
    <strong>Launchpad {{ state.offer.version }} is available</strong>
    <button type="button" @click="later">Later</button>
    <button
      type="button"
      class="primary"
      :disabled="blocked"
      @click="dialog?.showModal()"
    >
      Review update
    </button>
  </div>
  <dialog
    ref="dialog"
    class="update-dialog"
    aria-labelledby="update-title"
    @cancel.prevent="later"
  >
    <template v-if="state.offer">
      <h2 id="update-title">Update to Launchpad {{ state.offer.version }}</h2>
      <p>Installed version {{ version }}</p>
      <p v-if="state.offer.notes" class="release-notes">
        {{ state.offer.notes }}
      </p>
      <template v-if="state.installing">
        <p role="status">
          {{
            state.progress === 100
              ? "Verifying and installing…"
              : "Downloading update…"
          }}
        </p>
        <progress
          aria-label="Download progress"
          max="100"
          :value="state.progress || undefined"
        />
      </template>
      <template v-else>
        <p>Save your work before updating. Launchpad will restart.</p>
        <p v-if="state.error" role="alert">{{ state.error }}</p>
        <div class="update-actions">
          <button type="button" autofocus @click="later">Later</button>
          <button
            type="button"
            class="primary"
            :disabled="blocked"
            @click="updates.install"
          >
            Update and Restart
          </button>
        </div>
      </template>
    </template>
  </dialog>
</template>

<style scoped>
.update-notice,
.update-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.update-notice {
  padding: 8px var(--gutter);
  color: var(--accent);
  background: var(--mint);
}
.update-notice strong {
  margin-right: auto;
}
.update-dialog {
  margin: auto;
  width: min(460px, 92vw);
  max-height: 90vh;
  border: 1px solid var(--border);
  border-radius: 14px;
  padding: 24px;
  background: var(--paper);
  color: var(--ink);
  overflow-wrap: anywhere;
}
.update-dialog::backdrop {
  background: rgb(12 23 32 / 38%);
}
.update-dialog h2 {
  margin-top: 0;
  font-size: 19px;
}
.update-dialog h2 + p {
  color: var(--muted);
  margin-bottom: 18px;
}
.release-notes {
  white-space: pre-wrap;
  line-height: 1.55;
  max-height: 36vh;
  overflow: auto;
  border-block: 1px solid var(--border);
  padding-block: 14px;
  margin-bottom: 18px;
}
.update-actions {
  justify-content: flex-end;
  margin-top: 20px;
}
.update-dialog progress {
  width: 100%;
  accent-color: var(--accent);
}
</style>
