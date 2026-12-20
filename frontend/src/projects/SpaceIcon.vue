<script setup lang="ts">
import {
  Box,
  Layers,
  Orbit,
  Hexagon,
  Component,
  Shapes,
} from "lucide-vue-next";
defineProps<{ id: number }>();
const icons = [Box, Layers, Orbit, Hexagon, Component, Shapes];
</script>

<template>
  <component
    :is="icons[(id - 1) % icons.length]"
    :data-tone="(id - 1) % icons.length"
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
