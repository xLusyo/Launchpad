<script setup lang="ts">
import { ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Link2 } from "lucide-vue-next";
import type { ContactLinks } from "./types";

const props = defineProps<{ taskId: number }>();
const emit = defineEmits<{ changed: [] }>();
const contacts = shallowRef<ContactLinks>();
const selection = ref<number | null>(null);
const busy = ref(false);
const error = ref("");

async function load() {
  if (busy.value) return;
  busy.value = true;
  error.value = "";
  try {
    contacts.value = await invoke<ContactLinks>("get_task_contacts", {
      taskId: props.taskId,
    });
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}

async function link(contactId: number, linked: boolean) {
  busy.value = true;
  error.value = "";
  try {
    contacts.value = await invoke<ContactLinks>("set_task_contact", {
      taskId: props.taskId,
      contactId,
      linked,
    });
    if (linked) selection.value = null;
    emit("changed");
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <details
    class="task-detail-section advanced-section"
    @toggle="($event.target as HTMLDetailsElement).open && load()"
  >
    <summary>
      CRM contacts
      <span v-if="contacts?.linked.length">{{ contacts.linked.length }}</span>
    </summary>
    <p v-if="error" class="project-error" role="alert">
      {{ error }}
      <button type="button" :disabled="busy" @click="load">Retry</button>
    </p>
    <p v-if="busy && !contacts" role="status">Loading CRM contacts…</p>
    <template v-if="contacts">
      <ul v-if="contacts.linked.length" class="advanced-records">
        <li v-for="contact in contacts.linked" :key="contact.id">
          <span
            >{{ contact.name }}
            <small v-if="contact.archived">Archived</small></span
          >
          <button
            type="button"
            class="project-button"
            :disabled="busy"
            :aria-label="'Unlink ' + contact.name"
            @click="link(contact.id, false)"
          >
            Unlink
          </button>
        </li>
      </ul>
      <form
        v-if="contacts.available.length"
        class="task-entry-form"
        @submit.prevent="selection !== null && link(selection, true)"
      >
        <select
          v-model="selection"
          aria-label="CRM contact to link"
          :disabled="busy"
        >
          <option :value="null" disabled>Choose a contact</option>
          <option
            v-for="contact in contacts.available"
            :key="contact.id"
            :value="contact.id"
          >
            {{ contact.name }}
          </option>
        </select>
        <button class="project-button" :disabled="busy || selection === null">
          <Link2 /> Link contact
        </button>
      </form>
      <p v-else-if="!contacts.linked.length" class="advanced-help">
        Add a contact in CRM to link them here.
      </p>
    </template>
  </details>
</template>
