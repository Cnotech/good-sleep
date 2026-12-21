<script setup lang="ts">
import {
  Smartphone,
  Tablet,
  Laptop,
  Monitor,
  Tv,
  Gamepad2,
  Globe,
} from "lucide-vue-next";
defineProps<{ icon: string }>();
const icons: Record<string, typeof Smartphone> = {
  phone: Smartphone,
  tablet: Tablet,
  laptop: Laptop,
  desktop: Monitor,
  tv: Tv,
  game: Gamepad2,
};
</script>
<template>
  <span :class="['devicon', icon]">
    <component :is="icons[icon] || Globe" :size="21" />
  </span>
</template>
