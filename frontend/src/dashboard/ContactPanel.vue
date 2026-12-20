<script setup lang="ts">
import { computed, onMounted, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Plus, UsersRound } from "lucide-vue-next";
import ContactAvatar from "../integrations/ContactAvatar.vue";
import type { CrmData, CrmRequest } from "../integrations/types";

defineEmits<{ crm: [request?: CrmRequest] }>();
const data = shallowRef<CrmData>();
const error = ref("");
const contacts = computed(
  () => data.value?.contacts.filter((c) => c.archivedAt === null) ?? [],
);
async function load() {
  error.value = "";
  try {
    data.value = await invoke<CrmData>("get_crm");
  } catch (failure) {
    error.value = String(failure);
  }
}
onMounted(load);
</script>

<template>
  <section class="dash-panel" aria-labelledby="contacts-title">
    <header class="panel-heading">
      <h2 id="contacts-title">
        Contacts <span v-if="data">{{ contacts.length }}</span>
      </h2>
      <button
        class="dash-link"
        aria-label="View all contacts"
        @click="$emit('crm')"
      >
        View all
      </button>
      <button
        class="panel-add"
        title="New contact"
        aria-label="New contact"
        @click="$emit('crm', { kind: 'contact' })"
      >
        <Plus />
      </button>
    </header>
    <p v-if="error" role="alert">
      {{ error }} <button @click="load">Retry</button>
    </p>
    <p v-else-if="!data" role="status">Loading contacts…</p>
    <div v-else-if="contacts.length" class="people-grid">
      <button
        v-for="contact in contacts.slice(0, 6)"
        :key="contact.id"
        class="dash-tile"
        :title="'Edit ' + contact.name"
        @click="$emit('crm', { kind: 'contact', contact })"
      >
        <ContactAvatar :contact="contact" />
        <strong>{{ contact.name }}</strong>
        <small>{{ contact.email || contact.phone || "Edit contact" }}</small>
      </button>
    </div>
    <div v-else class="dash-empty" data-tone="2">
      <UsersRound />
      <strong>No contacts yet</strong>
      <p>Add the people you work with to your CRM.</p>
      <button class="dash-link" @click="$emit('crm', { kind: 'contact' })">
        <Plus /> Add contact
      </button>
    </div>
  </section>
</template>

<style scoped>
.people-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
}
.people-grid button {
  align-items: center;
  text-align: center;
  padding: 12px 6px;
}
.contact-avatar {
  margin-bottom: 6px;
}
@container dashboard (max-width:620px) {
  .people-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
@media (max-height: 810px) and (min-width: 740px) {
  .people-grid button {
    padding-block: 8px;
  }
  .contact-avatar {
    margin-bottom: 4px;
  }
}
</style>
