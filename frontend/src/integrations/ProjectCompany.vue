<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { X } from "lucide-vue-next";
import type { CompanyLink } from "./types";

const props = defineProps<{ itemId: number; itemName: string }>();
const emit = defineEmits<{ close: [] }>();
const dialog = ref<HTMLDialogElement>();
const link = shallowRef<CompanyLink>();
const selection = ref<number | null>(null);
const busy = ref(false);
const error = ref("");

async function load() {
  busy.value = true;
  error.value = "";
  try {
    link.value = await invoke<CompanyLink>("get_company_link", {
      itemId: props.itemId,
    });
    selection.value = link.value.linked?.id ?? null;
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
onMounted(() => {
  dialog.value?.showModal();
  void load();
});
onBeforeUnmount(() => dialog.value?.close());

async function save() {
  busy.value = true;
  error.value = "";
  try {
    await invoke<CompanyLink>("set_company_link", {
      itemId: props.itemId,
      companyId: selection.value,
    });
    emit("close");
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <dialog
    ref="dialog"
    class="task-move-dialog integration-dialog"
    aria-labelledby="company-link-title"
    @cancel.prevent="!busy && emit('close')"
  >
    <header>
      <h2 id="company-link-title">Company for {{ itemName }}</h2>
      <button
        type="button"
        class="icon-button"
        aria-label="Close company link"
        :disabled="busy"
        @click="emit('close')"
      >
        <X />
      </button>
    </header>
    <p v-if="error" class="project-error" role="alert">
      {{ error }}
      <button v-if="!link" type="button" :disabled="busy" @click="load">
        Retry
      </button>
    </p>
    <p v-if="busy && !link" role="status">Loading companies…</p>
    <form v-if="link" @submit.prevent="save">
      <label
        >CRM company
        <select v-model="selection" :disabled="busy">
          <option :value="null">No linked company</option>
          <option v-if="link.linked?.archived" :value="link.linked.id" disabled>
            {{ link.linked.name }} (archived)
          </option>
          <option
            v-for="company in link.available"
            :key="company.id"
            :value="company.id"
          >
            {{ company.name }}
          </option>
        </select>
      </label>
      <p v-if="!link.available.length && !link.linked" class="advanced-help">
        Add a company in CRM to link it here.
      </p>
      <div class="project-actions">
        <button type="button" :disabled="busy" @click="emit('close')">
          Cancel
        </button>
        <button
          class="primary"
          :disabled="busy || selection === (link.linked?.id ?? null)"
        >
          Save company link
        </button>
      </div>
    </form>
  </dialog>
</template>
