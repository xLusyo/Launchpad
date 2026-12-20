<script setup lang="ts">
import { computed, defineAsyncComponent, ref, watch } from "vue";
import {
  Archive,
  Building2,
  ChevronRight,
  FolderClosed,
  List,
  Move,
  Pencil,
  Plus,
  Star,
  Workflow,
  Zap,
} from "lucide-vue-next";
import type { ProjectState } from "./useOrganization";
import SpaceAppearancePicker from "./SpaceAppearancePicker.vue";
import type { SpaceAppearance } from "./spaceAppearance";
import SpaceIcon from "./SpaceIcon.vue";
import MoveItemForm from "./MoveItemForm.vue";
import TaskWorkspace from "./tasks/TaskWorkspace.vue";
import TaskCatalog from "./catalog/TaskCatalog.vue";
import type { WorkBucket } from "./catalog/catalog";
import StatusWorkflow from "./StatusWorkflow.vue";
import ProjectCompany from "../integrations/ProjectCompany.vue";
import AutomationRules from "../integrations/AutomationRules.vue";
import type { Preferences } from "../time";
import {
  kindLabel,
  type Change,
  type Kind,
  type ProjectSelection,
  type ProjectNavigation,
  type StatusChange,
} from "./organization";
import "./projects.css";

const vFocus = { mounted: (element: HTMLInputElement) => element.focus() };

type Editor = { action: "create"; kind: Kind } | { action: "rename" | "move" };

const ProjectCalendar = defineAsyncComponent(
  () => import("./advanced/ProjectCalendar.vue"),
);

const props = defineProps<{
  preferences: Preferences;
  zone: string;
  now: Date;
  projects: ProjectState;
  shortcutRequest?: ProjectNavigation;
}>();

const { organization, archived, tree, activeLists, busy, error, load } =
  props.projects;
const selection = defineModel<ProjectSelection>("selection", {
  required: true,
});
const editor = ref<Editor>();
const name = ref("");
const appearance = ref<SpaceAppearance>({ icon: null, color: null });
const showWorkflow = ref(false);
const showCompany = ref(false);
const showAutomations = ref(false);
const catalogListId = ref<number | null>(null);
const calendarListId = ref<number | null>(null);
const workBucket = ref<WorkBucket>("today");
const catalogSearchRequest = ref(0);
let searchSequence = 0;
const catalogRevision = ref(0);
const selectedId = computed(() =>
  typeof selection.value === "number" ? selection.value : null,
);
const selected = computed(() =>
  tree.value.active.find(({ id }) => id === selectedId.value),
);
const editingSpace = computed(() =>
  editor.value?.action === "create"
    ? editor.value.kind === "space"
    : editor.value?.action === "rename" && selected.value?.kind === "space",
);
const previewId = computed(() => {
  if (editor.value?.action === "rename" && selected.value)
    return selected.value.id;
  return (
    (organization.value?.items.reduce(
      (max, item) => Math.max(max, item.id),
      0,
    ) ?? 0) + 1
  );
});
const selectedCompany = computed(() =>
  organization.value?.companyLinks.find(
    ({ itemId }) => itemId === selectedId.value,
  ),
);
const breadcrumbs = computed(() =>
  selected.value ? tree.value.lineage(selected.value.id) : [],
);
const children = computed(
  () => tree.value.children.get(selectedId.value) ?? [],
);
const statuses = computed(
  () =>
    organization.value?.statuses.filter(
      ({ listId }) => listId === selectedId.value,
    ) ?? [],
);
const isFavorite = computed(
  () =>
    selectedId.value !== null &&
    organization.value?.favoriteIds.includes(selectedId.value),
);
const sectionTitle = computed(() => {
  if (selection.value === "everything") return "All tasks";
  if (selection.value === "my-work") return "My Work";
  if (selection.value === "calendar") return "Calendar";
  if (selection.value === "archive") return "Archive";
  return selected.value?.name ?? "Projects";
});
const icons = { folder: FolderClosed, list: List };

function select(id: typeof selection.value) {
  selection.value = id;
  editor.value = undefined;
  showWorkflow.value = false;
  showCompany.value = false;
  showAutomations.value = false;
  if (id === "calendar") calendarListId.value = null;
  if (id === "my-work") workBucket.value = "today";
  if (id === "everything") {
    catalogListId.value = null;
    catalogSearchRequest.value = 0;
  }
}

function openSearch() {
  select("everything");
  catalogSearchRequest.value = ++searchSequence;
}

function filterList(id: number) {
  select("everything");
  catalogListId.value = id;
}

function showListCalendar(id: number) {
  select("calendar");
  calendarListId.value = id;
}

watch(
  () => props.shortcutRequest,
  (request) => {
    if (request?.target === "my-work" || request?.target === "everything")
      catalogRevision.value++;
    if (request?.target === "search") openSearch();
    else if (request?.target === "item") select(request.itemId);
    else if (request?.target === "overview") select(null);
    else if (request?.target === "new-space") {
      select(null);
      openEditor({ action: "create", kind: "space" });
    } else if (request?.target === "new-list") {
      select(request.spaceId);
      openEditor({ action: "create", kind: "list" });
    } else if (request) {
      select(request.target);
      if (request.target === "my-work" && request.bucket)
        workBucket.value = request.bucket;
    }
  },
  { immediate: true },
);

function openEditor(value: Editor) {
  editor.value = value;
  const item = value.action === "rename" ? selected.value : undefined;
  name.value = item?.name ?? "";
  appearance.value = {
    icon: item?.appearance?.icon ?? null,
    color: item?.appearance?.color ?? null,
  };
  error.value = "";
}

async function apply(change: Change) {
  if (busy.value || !organization.value) return false;
  const currentSelection = selection.value;
  const previousIds = new Set(tree.value.byId.keys());
  if (!(await props.projects.change(change))) return false;
  if (
    selection.value !== currentSelection ||
    change.action === "favorite" ||
    change.action === "customize_status"
  )
    return true;
  editor.value = undefined;
  if (change.action === "create") {
    const created = organization.value.items.find(
      ({ id }) => !previousIds.has(id),
    );
    if (created) select(created.id);
  } else if (
    change.action === "archive" &&
    !selected.value &&
    selectedId.value !== null
  ) {
    select(tree.value.byId.get(selectedId.value)?.parentId ?? null);
  }
  return true;
}

function customizeStatus(update: StatusChange) {
  if (selected.value?.kind !== "list") return Promise.resolve(false);
  return apply({
    action: "customize_status",
    listId: selected.value.id,
    update,
  });
}

function submitItem() {
  const details = {
    name: name.value,
    appearance: editingSpace.value ? appearance.value : undefined,
  };
  if (editor.value?.action === "create") {
    const { kind } = editor.value;
    void apply({
      action: "create",
      kind,
      ...details,
      parentId: kind === "space" ? null : selectedId.value,
    });
  } else if (editor.value?.action === "rename" && selected.value) {
    void apply({ action: "rename", id: selected.value.id, ...details });
  }
}
</script>

<template>
  <div class="project-workspace">
    <section class="project-content">
      <div v-if="error" class="project-error" role="alert">
        {{ error }} <button v-if="!organization" @click="load">Retry</button>
      </div>
      <p v-if="!organization && !error">Loading projects…</p>
      <template v-if="organization">
        <nav
          v-if="selected"
          class="project-breadcrumbs"
          aria-label="Breadcrumb"
        >
          <button @click="select(null)">Projects</button>
          <template v-for="item in breadcrumbs" :key="item.id">
            <ChevronRight aria-hidden="true" />
            <span v-if="item.id === selectedId" aria-current="page">{{
              item.name
            }}</span>
            <button v-else @click="select(item.id)">{{ item.name }}</button>
          </template>
        </nav>
        <small v-if="selected">{{ kindLabel[selected.kind] }}</small>
        <div class="project-title">
          <h1>
            <SpaceIcon v-if="selected?.kind === 'space'" :space="selected" />
            {{ sectionTitle }}
          </h1>
          <div v-if="selected" class="project-actions">
            <button
              class="icon-button"
              aria-label="Link CRM company"
              :title="
                selectedCompany
                  ? 'CRM company: ' + selectedCompany.name
                  : 'Link CRM company'
              "
              :disabled="busy"
              @click="showCompany = true"
            >
              <Building2 />
            </button>
            <button
              v-if="selected.kind === 'list'"
              class="icon-button"
              aria-label="Manage automations"
              title="Manage automations"
              :disabled="busy"
              @click="showAutomations = true"
            >
              <Zap />
            </button>
            <button
              class="icon-button project-favorite-button"
              :aria-label="
                isFavorite ? 'Remove from favorites' : 'Add to favorites'
              "
              :aria-pressed="Boolean(isFavorite)"
              :title="isFavorite ? 'Remove from favorites' : 'Add to favorites'"
              :disabled="busy"
              @click="
                apply({
                  action: 'favorite',
                  id: selected.id,
                  isFavorite: !isFavorite,
                })
              "
            >
              <Star />
            </button>
            <button
              v-if="selected.kind === 'list'"
              class="icon-button"
              aria-label="Manage List statuses"
              title="Manage List statuses"
              :disabled="busy"
              @click="
                error = '';
                showWorkflow = true;
              "
            >
              <Workflow />
            </button>
            <button
              class="icon-button"
              :aria-label="selected.kind === 'space' ? 'Edit space' : 'Rename'"
              :title="selected.kind === 'space' ? 'Edit space' : 'Rename'"
              :disabled="busy"
              @click="openEditor({ action: 'rename' })"
            >
              <Pencil />
            </button>
            <button
              class="icon-button"
              aria-label="Move or reorder"
              title="Move or reorder"
              :disabled="busy"
              @click="openEditor({ action: 'move' })"
            >
              <Move />
            </button>
            <button
              class="icon-button"
              aria-label="Archive item"
              title="Archive item"
              :disabled="busy"
              @click="apply({ action: 'archive', id: selected.id })"
            >
              <Archive />
            </button>
          </div>
        </div>

        <button
          v-if="selectedCompany"
          type="button"
          class="project-company-badge project-button"
          @click="showCompany = true"
        >
          <Building2 /> {{ selectedCompany.name
          }}{{ selectedCompany.archived ? " (archived)" : "" }}
        </button>

        <ProjectCompany
          v-if="showCompany && selected"
          :item-id="selected.id"
          :item-name="selected.name"
          @close="
            showCompany = false;
            load();
          "
        />
        <AutomationRules
          v-if="showAutomations && selected?.kind === 'list'"
          :list-id="selected.id"
          :statuses="statuses"
          @close="showAutomations = false"
        />
        <StatusWorkflow
          v-if="showWorkflow && selected?.kind === 'list'"
          :statuses="statuses"
          :busy="busy"
          :error="error"
          :apply="customizeStatus"
          @close="
            showWorkflow = false;
            error = '';
          "
        />

        <MoveItemForm
          v-if="editor?.action === 'move' && selected"
          :key="selected.id"
          :item="selected"
          :tree="tree"
          :busy="busy"
          @move="apply"
          @cancel="editor = undefined"
        />
        <form
          v-else-if="editor"
          class="project-form"
          :class="{ 'space-editor': editingSpace }"
          @submit.prevent="submitItem"
        >
          <fieldset :disabled="busy">
            <legend>
              {{
                editor.action === "create"
                  ? "New " + kindLabel[editor.kind]
                  : editingSpace
                    ? "Edit space"
                    : "Rename " + selected?.name
              }}
            </legend>
            <label :class="{ 'space-name': editingSpace }">
              <span v-if="editingSpace" class="space-preview"
                ><SpaceIcon :space="{ id: previewId, appearance }"
              /></span>
              <span :class="{ 'sr-only': editingSpace }">Name</span>
              <input
                v-focus
                v-model="name"
                :placeholder="editingSpace ? 'Space name' : undefined"
                required
                maxlength="120"
              />
            </label>
            <SpaceAppearancePicker
              v-if="editingSpace"
              v-model:icon="appearance.icon"
              v-model:color="appearance.color"
            />
            <div class="project-actions">
              <button
                type="button"
                class="project-button"
                @click="editor = undefined"
              >
                Cancel
              </button>
              <button class="primary" :disabled="!name.trim()">
                {{ editor.action === "create" ? "Create" : "Save" }}
              </button>
            </div>
          </fieldset>
        </form>

        <template v-if="selection === 'archive'">
          <p v-if="!archived.length" class="project-empty">
            No archived items.
          </p>
          <ul v-else class="project-items">
            <li v-for="item in archived" :key="item.id" class="archive-item">
              <div>
                <strong>{{ item.name }}</strong>
                <p>
                  {{ kindLabel[item.kind]
                  }}<template v-if="item.parentId !== null">
                    ·
                    {{
                      tree
                        .lineage(item.parentId)
                        .map(({ name }) => name)
                        .join(" / ")
                    }}</template
                  >
                </p>
              </div>
              <button
                v-if="
                  tree
                    .lineage(item.id)
                    .slice(0, -1)
                    .some(({ archivedAt }) => archivedAt)
                "
                disabled
              >
                Restore parent first
              </button>
              <button
                v-else
                class="project-button"
                :disabled="busy"
                @click="apply({ action: 'restore', id: item.id })"
              >
                Restore
              </button>
            </li>
          </ul>
        </template>
        <TaskCatalog
          v-else-if="selection === 'everything' || selection === 'my-work'"
          :key="selection + catalogRevision"
          :mode="selection"
          :lists="activeLists"
          :statuses="organization.statuses"
          :preferences="preferences"
          :zone="zone"
          :now="now"
          :initial-list-id="catalogListId"
          :initial-bucket="workBucket"
          :search-request="
            selection === 'everything' ? catalogSearchRequest : 0
          "
          @open-list="select"
        />
        <ProjectCalendar
          v-else-if="selection === 'calendar'"
          :preferences="preferences"
          :zone="zone"
          :now="now"
          :lists="activeLists"
          :statuses="organization.statuses"
          :initial-list-id="calendarListId"
        />
        <TaskWorkspace
          v-else-if="selected?.kind === 'list'"
          :key="selected.id"
          :list-id="selected.id"
          :statuses="statuses"
          :preferences="preferences"
          :zone="zone"
          @filter="filterList(selected.id)"
          @calendar="showListCalendar(selected.id)"
        />
        <template v-else>
          <div v-if="!editor" class="project-actions project-create">
            <button
              v-if="selection === null"
              class="primary"
              :disabled="busy"
              @click="openEditor({ action: 'create', kind: 'space' })"
            >
              <Plus /> New Space
            </button>
            <button
              v-if="selected?.kind === 'space'"
              class="project-button"
              :disabled="busy"
              @click="openEditor({ action: 'create', kind: 'folder' })"
            >
              <Plus /> New Folder
            </button>
            <button
              v-if="selected"
              class="primary"
              :disabled="busy"
              @click="openEditor({ action: 'create', kind: 'list' })"
            >
              <Plus /> New List
            </button>
          </div>
          <p v-if="!children.length && !editor" class="project-empty">
            {{
              selected?.kind === "space"
                ? "Create a Folder or List to organize this Space."
                : selected?.kind === "folder"
                  ? "Create a List in this Folder."
                  : "Create your first Space to organize your projects."
            }}
          </p>
          <ul v-if="children.length" class="project-items">
            <li v-for="item in children" :key="item.id">
              <button class="project-item" @click="select(item.id)">
                <SpaceIcon
                  v-if="item.kind === 'space'"
                  :space="item"
                /><component v-else :is="icons[item.kind]" /><span>{{
                  item.name
                }}</span
                ><small>{{ kindLabel[item.kind] }}</small
                ><ChevronRight aria-hidden="true" />
              </button>
            </li>
          </ul>
        </template>
      </template>
    </section>
  </div>
</template>
