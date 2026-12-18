<script setup lang="ts">
import { computed, onMounted, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import {
  Archive,
  ChevronRight,
  FolderClosed,
  Layers,
  List,
  Move,
  Pencil,
  Plus,
} from "lucide-vue-next";
import ProjectTree from "./ProjectTree.vue";
import MoveItemForm from "./MoveItemForm.vue";
import {
  buildTree,
  dropMove,
  kindLabel,
  type Change,
  type DropZone,
  type Item,
  type Kind,
  type Organization,
} from "./organization";
import "./projects.css";

type Editor = { action: "create"; kind: Kind } | { action: "rename" | "move" };

const organization = shallowRef<Organization>();
const selection = ref<number | "archive" | null>(null);
const expanded = ref(new Set<number>());
const editor = ref<Editor>();
const name = ref("");
const busy = ref(false);
const error = ref("");
let drag: { item: Item; pointerId: number; x: number; y: number } | undefined;
const dropTarget = ref<{ id: number; zone: DropZone } | null>(null);

const tree = computed(() => buildTree(organization.value?.items ?? []));
const selectedId = computed(() =>
  typeof selection.value === "number" ? selection.value : null,
);
const selected = computed(() =>
  tree.value.active.find(({ id }) => id === selectedId.value),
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
const archived = computed(
  () =>
    organization.value?.items.filter(({ archivedAt }) => archivedAt !== null) ??
    [],
);
const icons = { space: Layers, folder: FolderClosed, list: List };

async function load() {
  error.value = "";
  try {
    organization.value = await invoke<Organization>("get_organization");
  } catch (failure) {
    error.value = String(failure);
  }
}

onMounted(load);

function select(id: typeof selection.value) {
  selection.value = id;
  editor.value = undefined;
  if (typeof id === "number") {
    for (const item of tree.value.lineage(id)) expanded.value.add(item.id);
  }
}

function toggle(id: number) {
  if (expanded.value.has(id)) expanded.value.delete(id);
  else expanded.value.add(id);
}

function openEditor(value: Editor) {
  editor.value = value;
  name.value = value.action === "rename" ? (selected.value?.name ?? "") : "";
  error.value = "";
}

async function apply(change: Change) {
  if (busy.value) return;
  const currentSelection = selection.value;
  const previousIds = new Set(tree.value.byId.keys());
  busy.value = true;
  error.value = "";
  try {
    organization.value = await invoke<Organization>("change_organization", {
      change,
    });
    if (selection.value !== currentSelection) return;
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
    } else if (change.action === "move") {
      if (change.parentId !== null) {
        for (const item of tree.value.lineage(change.parentId))
          expanded.value.add(item.id);
      }
    }
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}

function submitName() {
  if (editor.value?.action === "create") {
    const { kind } = editor.value;
    void apply({
      action: "create",
      kind,
      name: name.value,
      parentId: kind === "space" ? null : selectedId.value,
    });
  } else if (editor.value?.action === "rename" && selected.value) {
    void apply({ action: "rename", id: selected.value.id, name: name.value });
  }
}

function startDrag(item: Item, event: PointerEvent) {
  drag = {
    item,
    pointerId: event.pointerId,
    x: event.clientX,
    y: event.clientY,
  };
}

function getDrop(event: PointerEvent) {
  if (!drag || busy.value || drag.pointerId !== event.pointerId) return null;
  if (Math.hypot(event.clientX - drag.x, event.clientY - drag.y) < 5)
    return null;
  const row = document
    .elementFromPoint(event.clientX, event.clientY)
    ?.closest<HTMLElement>("[data-project-id]");
  if (!row || !(event.currentTarget as HTMLElement).contains(row)) return null;
  const target = tree.value.byId.get(Number(row.dataset.projectId));
  if (!target) return null;
  const bounds = row.getBoundingClientRect();
  const fraction = (event.clientY - bounds.top) / bounds.height;
  const zone: DropZone =
    fraction < 0.3 ? "before" : fraction > 0.7 ? "after" : "inside";
  const move = dropMove(drag.item, target, zone, tree.value);
  return move && { target: { id: target.id, zone }, move };
}

function hover(event: PointerEvent) {
  if (drag?.pointerId === event.pointerId)
    dropTarget.value = getDrop(event)?.target ?? null;
}

function endDrag(event: PointerEvent) {
  if (drag?.pointerId !== event.pointerId) return;
  drag = undefined;
  dropTarget.value = null;
}

function dropItem(event: PointerEvent) {
  const drop = getDrop(event);
  endDrag(event);
  if (drop) void apply(drop.move);
}
</script>

<template>
  <div class="project-workspace">
    <nav class="project-sidebar" aria-label="Project organization">
      <button
        class="project-overview"
        :aria-current="selection === null ? 'page' : undefined"
        @click="select(null)"
      >
        Projects
      </button>
      <div class="project-tree-heading">
        <small>Spaces</small>
        <button
          class="icon-button"
          aria-label="New Space"
          title="New Space"
          :disabled="busy || !organization"
          @click="
            select(null);
            openEditor({ action: 'create', kind: 'space' });
          "
        >
          <Plus />
        </button>
      </div>
      <div
        class="project-tree-scroll"
        @pointermove="hover"
        @pointerup="dropItem"
        @pointercancel="endDrag"
        @lostpointercapture="endDrag"
      >
        <ProjectTree
          :parent-id="null"
          :children="tree.children"
          :expanded="expanded"
          :selected-id="selectedId"
          :drop-target="dropTarget"
          :busy="busy"
          @select="select"
          @toggle="toggle"
          @drag-start="startDrag"
        />
      </div>
      <button
        class="archive-nav"
        :aria-current="selection === 'archive' ? 'page' : undefined"
        @click="select('archive')"
      >
        <Archive /> Archive
        <span v-if="archived.length" class="archive-count">{{
          archived.length
        }}</span>
      </button>
    </nav>

    <section class="project-content">
      <div v-if="error" class="project-error" role="alert">
        {{ error }} <button v-if="!organization" @click="load">Retry</button>
      </div>
      <p v-if="!organization && !error">Loading projects…</p>
      <template v-if="organization">
        <nav
          v-if="selection !== null"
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
          <template v-if="selection === 'archive'"
            ><ChevronRight aria-hidden="true" /><span aria-current="page"
              >Archive</span
            ></template
          >
        </nav>
        <small>{{
          selected ? kindLabel[selected.kind] : "Project management"
        }}</small>
        <div class="project-title">
          <h1>
            {{
              selected?.name ??
              (selection === "archive" ? "Archive" : "Projects")
            }}
          </h1>
          <div v-if="selected" class="project-actions">
            <button
              class="icon-button"
              aria-label="Rename"
              title="Rename"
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
          @submit.prevent="submitName"
        >
          <fieldset :disabled="busy">
            <legend>
              {{
                editor.action === "create"
                  ? "New " + kindLabel[editor.kind]
                  : "Rename " + selected?.name
              }}
            </legend>
            <label
              >Name <input v-model="name" required maxlength="120"
            /></label>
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
        <template v-else-if="selected?.kind === 'list'">
          <h2>Workflow</h2>
          <ol class="status-list" aria-label="List statuses">
            <li v-for="status in statuses" :key="status.id">
              <span class="status-dot" :data-category="status.category"></span
              >{{ status.name }}
            </li>
          </ol>
        </template>
        <template v-else>
          <div class="project-actions project-create">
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
                <component :is="icons[item.kind]" /><span>{{ item.name }}</span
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
