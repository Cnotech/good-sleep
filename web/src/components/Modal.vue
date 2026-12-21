<script setup lang="ts">
import Notice from "@/components/Notice.vue";

import {
  Dialog,
  DialogContent,
  DialogTitle,
  DialogHeader,
  DialogDescription,
} from "@/components/ui/dialog";
import { useDialog } from "./useDialog";
defineProps<{ title: string; wide?: boolean; description?: string }>();
const emit = defineEmits<{ close: [] }>();
const app = useDialog();
</script>
<template>
  <Dialog :open="true" @update:open="(v) => !v && !app.busy && emit('close')"
    ><DialogContent
      :class="['modal', wide ? 'sm:max-w-3xl' : 'sm:max-w-lg']"
      :show-close-button="!app.busy"
      @interact-outside.prevent
    >
      <DialogHeader>
        <DialogTitle class="text-lg font-semibold">{{
          title
        }}</DialogTitle><DialogDescription
          :class="description ? 'help mt-1' : 'sr-only'"
          >{{ description || title }}</DialogDescription
        >
      </DialogHeader>
      <Notice class="form-error" v-if="app.dialogError">{{
        app.dialogError
      }}</Notice>
      <slot /> </DialogContent
  ></Dialog>
</template>
