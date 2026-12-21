<script setup lang="ts">
import {
  Tooltip,
  TooltipTrigger,
  TooltipContent,
} from "@/components/ui/tooltip";
import { Button } from "@/components/ui/button";
defineOptions({ inheritAttrs: false });
defineProps<{ label: string; variant?: "outline" | "ghost" }>();
</script>
<template>
  <Tooltip
    ><TooltipTrigger as-child
      ><Button
        type="button"
        size="icon"
        :variant="variant ?? 'ghost'"
        :aria-label="label"
        v-bind="$attrs"
        ><slot /></Button
    ></TooltipTrigger>
    <TooltipContent>{{ label }}</TooltipContent></Tooltip
  >
</template>
