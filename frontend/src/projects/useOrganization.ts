import { computed, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { buildTree, type Change, type Organization } from "./organization";

export function useOrganization() {
  const organization = shallowRef<Organization>();
  const tree = computed(() => buildTree(organization.value?.items ?? []));
  const archived = computed(
    () =>
      organization.value?.items.filter(
        ({ archivedAt }) => archivedAt !== null,
      ) ?? [],
  );
  const activeLists = computed(() =>
    tree.value.active
      .filter(({ kind }) => kind === "list")
      .map(({ id }) => ({
        id,
        name: tree.value
          .lineage(id)
          .map(({ name }) => name)
          .join(" / "),
      })),
  );
  const busy = ref(false);
  const error = ref("");

  async function load() {
    busy.value = true;
    error.value = "";
    try {
      organization.value = await invoke<Organization>("get_organization");
    } catch (failure) {
      error.value = String(failure);
    } finally {
      busy.value = false;
    }
  }

  async function change(update: Change) {
    if (busy.value) return false;
    busy.value = true;
    error.value = "";
    try {
      organization.value = await invoke<Organization>("change_organization", {
        change: update,
      });
      return true;
    } catch (failure) {
      error.value = String(failure);
      return false;
    } finally {
      busy.value = false;
    }
  }

  return {
    organization,
    archived,
    tree,
    activeLists,
    busy,
    error,
    load,
    change,
  };
}

export type ProjectState = ReturnType<typeof useOrganization>;
