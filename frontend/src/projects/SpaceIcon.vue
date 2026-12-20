<script setup lang="ts">
import { computed } from "vue";
import {
  resolveAppearance,
  spaceIcons,
  type SpaceAppearance,
} from "./spaceAppearance";

const props = defineProps<{
  space: { id: number; appearance?: SpaceAppearance };
}>();
const resolved = computed(() =>
  resolveAppearance(props.space.id, props.space.appearance),
);
</script>

<template>
  <component
    :is="spaceIcons[resolved.icon]"
    :data-tone="resolved.color"
    class="space-icon"
    aria-hidden="true"
  />
</template>

<style scoped>
.space-icon {
  color: var(--tone);
  stroke-width: 2.2;
}
</style>
