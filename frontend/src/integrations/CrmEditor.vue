<script setup lang="ts">
import { ref } from "vue";
import type { Company, Contact, CrmChange } from "./types";

const props = defineProps<{
  company?: Company;
  contact?: Contact;
  kind: "company" | "contact";
  companies: Company[];
  busy: boolean;
}>();
const emit = defineEmits<{ save: [CrmChange]; cancel: [] }>();
const name = ref(props.company?.name ?? props.contact?.name ?? "");
const website = ref(props.company?.website ?? "");
const email = ref(props.contact?.email ?? "");
const phone = ref(props.contact?.phone ?? "");
const companyId = ref<number | null>(props.contact?.companyId ?? null);

function save() {
  if (props.kind === "company") {
    emit("save", {
      action: "save_company",
      id: props.company?.id ?? null,
      name: name.value,
      website: website.value || null,
    });
  } else {
    emit("save", {
      action: "save_contact",
      id: props.contact?.id ?? null,
      name: name.value,
      email: email.value || null,
      phone: phone.value || null,
      companyId: companyId.value,
    });
  }
}
</script>

<template>
  <form class="project-form" @submit.prevent="save">
    <fieldset :disabled="busy">
      <legend>{{ company || contact ? "Edit" : "New" }} {{ kind }}</legend>
      <label>Name <input v-model="name" maxlength="120" required /></label>
      <label v-if="kind === 'company'"
        >Website <input v-model="website" type="url" maxlength="500"
      /></label>
      <template v-else>
        <label
          >Email <input v-model="email" type="email" maxlength="254"
        /></label>
        <label>Phone <input v-model="phone" type="tel" maxlength="60" /></label>
        <label
          >Company
          <select v-model="companyId">
            <option :value="null">No company</option>
            <option
              v-for="option in companies.filter(
                ({ archivedAt, id }) => !archivedAt || id === companyId,
              )"
              :key="option.id"
              :value="option.id"
            >
              {{ option.name }}{{ option.archivedAt ? " (archived)" : "" }}
            </option>
          </select>
        </label>
      </template>
      <div class="project-actions">
        <button type="button" @click="emit('cancel')">Cancel</button>
        <button class="primary" :disabled="!name.trim()">
          Save {{ kind }}
        </button>
      </div>
    </fieldset>
  </form>
</template>
