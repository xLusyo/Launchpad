<script setup lang="ts">
import { computed, onMounted, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import {
  Archive,
  Building2,
  FileUp,
  Pencil,
  Plus,
  Users,
} from "lucide-vue-next";
import { groupBy } from "../projects/tasks/tasks";
import type { Preferences } from "../time";
import ContactAvatar from "./ContactAvatar.vue";
import CrmEditor from "./CrmEditor.vue";
import TaskLinkDetail from "./TaskLinkDetail.vue";
import type { CrmChange, CrmData, CrmRequest, LinkedTask } from "./types";
import "./integrations.css";

const props = defineProps<{
  preferences: Preferences;
  zone: string;
  request?: CrmRequest;
}>();
const emit = defineEmits<{ project: [id: number]; integrations: [] }>();
const data = shallowRef<CrmData>();
const mode = ref<"contacts" | "companies">(
  props.request?.kind === "company" ? "companies" : "contacts",
);
const archived = ref(false);
const search = ref("");
const busy = ref(false);
const error = ref("");
const editor = shallowRef<CrmRequest | undefined>(props.request);
const task = shallowRef<LinkedTask>();
const companyNames = computed(
  () => new Map(data.value?.companies.map(({ id, name }) => [id, name])),
);
const tasksByContact = computed(() =>
  groupBy(data.value?.linkedTasks ?? [], ({ contactId }) => contactId),
);
const projectsByCompany = computed(() =>
  groupBy(data.value?.linkedProjects ?? [], ({ companyId }) => companyId),
);
const visibleContacts = computed(() =>
  (data.value?.contacts ?? []).filter(
    (contact) =>
      (contact.archivedAt !== null) === archived.value &&
      matches(
        contact.name,
        contact.email,
        contact.phone,
        contact.companyId === null
          ? undefined
          : companyNames.value.get(contact.companyId),
      ),
  ),
);
const visibleCompanies = computed(() =>
  (data.value?.companies ?? []).filter(
    (company) =>
      (company.archivedAt !== null) === archived.value &&
      matches(company.name, company.website),
  ),
);
function matches(...fields: Array<string | null | undefined>) {
  const term = search.value.trim().toLowerCase();
  return !term || fields.some((field) => field?.toLowerCase().includes(term));
}

async function load() {
  busy.value = true;
  error.value = "";
  try {
    data.value = await invoke<CrmData>("get_crm");
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
onMounted(load);

function switchMode(next: typeof mode.value) {
  mode.value = next;
  editor.value = undefined;
  error.value = "";
}
function add() {
  archived.value = false;
  editor.value =
    mode.value === "contacts" ? { kind: "contact" } : { kind: "company" };
  error.value = "";
}

async function update(change: CrmChange) {
  busy.value = true;
  error.value = "";
  try {
    data.value = await invoke<CrmData>("change_crm", { update: change });
    editor.value = undefined;
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <section class="integration-workspace" aria-labelledby="crm-title">
    <div class="integration-heading">
      <h1 id="crm-title">CRM</h1>
      <button
        type="button"
        class="project-button"
        @click="emit('integrations')"
      >
        <FileUp /> Import or export contacts
      </button>
    </div>
    <div
      class="integration-actions crm-tabs"
      role="group"
      aria-label="CRM directory"
    >
      <button
        type="button"
        :aria-pressed="mode === 'contacts'"
        @click="switchMode('contacts')"
      >
        <Users /> Contacts
      </button>
      <button
        type="button"
        :aria-pressed="mode === 'companies'"
        @click="switchMode('companies')"
      >
        <Building2 /> Companies
      </button>
      <button
        type="button"
        class="primary"
        :disabled="busy || !data"
        @click="add"
      >
        <Plus /> New {{ mode === "contacts" ? "contact" : "company" }}
      </button>
    </div>
    <p v-if="error" role="alert" class="project-error">
      {{ error }} <button v-if="!data" @click="load">Retry</button>
    </p>
    <p v-if="!data && !error" role="status">Loading CRM…</p>
    <template v-if="data">
      <CrmEditor
        v-if="editor"
        :key="
          editor.kind +
          (editor.kind === 'company'
            ? (editor.company?.id ?? '')
            : (editor.contact?.id ?? ''))
        "
        :kind="editor.kind"
        :company="editor.kind === 'company' ? editor.company : undefined"
        :contact="editor.kind === 'contact' ? editor.contact : undefined"
        :companies="data.companies"
        :busy="busy"
        @save="update"
        @cancel="editor = undefined"
      />
      <div class="integration-actions">
        <input
          v-model="search"
          type="search"
          aria-label="Search CRM"
          placeholder="Search CRM"
        />
        <label class="integration-check"
          ><input v-model="archived" type="checkbox" /> Archived only</label
        >
      </div>
      <template v-if="mode === 'contacts'">
        <p v-if="!visibleContacts.length" class="project-empty">
          No contacts in this view.
        </p>
        <ul v-else class="project-items integration-records">
          <li v-for="contact in visibleContacts" :key="contact.id">
            <div class="integration-heading">
              <div class="crm-identity">
                <ContactAvatar :contact="contact" />
                <div>
                  <strong>{{ contact.name }}</strong>
                  <p v-if="contact.companyId !== null">
                    {{ companyNames.get(contact.companyId) }}
                  </p>
                  <p v-if="contact.email || contact.phone">
                    {{
                      [contact.email, contact.phone].filter(Boolean).join(" · ")
                    }}
                  </p>
                </div>
              </div>
              <div class="integration-actions">
                <button
                  v-if="!archived"
                  type="button"
                  class="icon-button"
                  :aria-label="'Edit ' + contact.name"
                  :disabled="busy"
                  @click="editor = { kind: 'contact', contact }"
                >
                  <Pencil />
                </button>
                <button
                  type="button"
                  class="project-button"
                  :aria-label="
                    (archived ? 'Restore ' : 'Archive ') + contact.name
                  "
                  :disabled="busy"
                  @click="
                    update({
                      action: 'set_contact_archived',
                      id: contact.id,
                      archived: !archived,
                    })
                  "
                >
                  <Archive /> {{ archived ? "Restore" : "Archive" }}
                </button>
              </div>
            </div>
            <div
              v-if="tasksByContact.get(contact.id)?.length"
              class="integration-actions crm-related"
            >
              <small>Linked tasks</small>
              <button
                v-for="linked in tasksByContact.get(contact.id)"
                :key="linked.taskId"
                type="button"
                @click="task = linked"
              >
                {{ linked.title }}
              </button>
            </div>
          </li>
        </ul>
      </template>
      <template v-else>
        <p v-if="!visibleCompanies.length" class="project-empty">
          No companies in this view.
        </p>
        <ul v-else class="project-items integration-records">
          <li v-for="company in visibleCompanies" :key="company.id">
            <div class="integration-heading">
              <div>
                <strong>{{ company.name }}</strong>
                <p v-if="company.website">{{ company.website }}</p>
              </div>
              <div class="integration-actions">
                <button
                  v-if="!archived"
                  type="button"
                  class="icon-button"
                  :aria-label="'Edit ' + company.name"
                  :disabled="busy"
                  @click="editor = { kind: 'company', company }"
                >
                  <Pencil />
                </button>
                <button
                  type="button"
                  class="project-button"
                  :aria-label="
                    (archived ? 'Restore ' : 'Archive ') + company.name
                  "
                  :disabled="busy"
                  @click="
                    update({
                      action: 'set_company_archived',
                      id: company.id,
                      archived: !archived,
                    })
                  "
                >
                  <Archive /> {{ archived ? "Restore" : "Archive" }}
                </button>
              </div>
            </div>
            <div
              v-if="projectsByCompany.get(company.id)?.length"
              class="integration-actions crm-related"
            >
              <small>Linked projects</small>
              <button
                v-for="project in projectsByCompany.get(company.id)"
                :key="project.itemId"
                type="button"
                @click="emit('project', project.itemId)"
              >
                {{ project.name }}
              </button>
            </div>
          </li>
        </ul>
      </template>
      <TaskLinkDetail
        v-if="task"
        :key="task.taskId"
        :task-id="task.taskId"
        :list-id="task.listId"
        :preferences="preferences"
        :zone="zone"
        @close="
          task = undefined;
          load();
        "
      />
    </template>
  </section>
</template>
