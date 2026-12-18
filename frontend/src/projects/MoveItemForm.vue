<script setup lang="ts">
import { computed, ref } from "vue";
import { buildTree, canPlace, type Item, type Move } from "./organization";

const props = defineProps<{
  item: Item;
  tree: ReturnType<typeof buildTree>;
  busy: boolean;
}>();
const emit = defineEmits<{ move: [Move]; cancel: [] }>();
const parentId = ref(props.item.parentId);
const beforeId = ref<number | null>(null);
const destinations = computed(() =>
  props.tree.active.filter((candidate) => canPlace(props.item.kind, candidate)),
);
const siblings = computed(() =>
  (props.tree.children.get(parentId.value) ?? []).filter(
    ({ id }) => id !== props.item.id,
  ),
);
</script>

<template>
  <form
    class="project-form"
    @submit.prevent="
      emit('move', { action: 'move', id: item.id, parentId, beforeId })
    "
  >
    <fieldset :disabled="busy">
      <legend>Move {{ item.name }}</legend>
      <label v-if="item.kind !== 'space'">
        Destination
        <select v-model="parentId" @change="beforeId = null">
          <option
            v-for="destination in destinations"
            :key="destination.id"
            :value="destination.id"
          >
            {{
              tree
                .lineage(destination.id)
                .map(({ name }) => name)
                .join(" / ")
            }}
          </option>
        </select>
      </label>
      <label>
        Place before
        <select v-model="beforeId">
          <option :value="null">At the end</option>
          <option
            v-for="sibling in siblings"
            :key="sibling.id"
            :value="sibling.id"
          >
            {{ sibling.name }}
          </option>
        </select>
      </label>
      <div class="project-actions">
        <button type="button" class="project-button" @click="emit('cancel')">
          Cancel
        </button>
        <button class="primary">Move</button>
      </div>
    </fieldset>
  </form>
</template>
