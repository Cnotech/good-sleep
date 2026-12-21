<script setup lang="ts">
import {
  AlertDialog,
  AlertDialogContent,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogCancel,
} from "@/components/ui/alert-dialog";
import { useDialog } from "./useDialog";
import { Button } from "@/components/ui/button";
import Notice from "./Notice.vue";
const s = useDialog();
defineProps<{ title: string; action: string }>();
const emit = defineEmits<{ close: []; confirm: [] }>();
</script>
<template>
  <AlertDialog
    :open="true"
    @update:open="(v) => !v && !s.busy && emit('close')"
  >
    <AlertDialogContent>
      <AlertDialogHeader>
        <AlertDialogTitle>{{ title }}</AlertDialogTitle>
        <AlertDialogDescription><slot /></AlertDialogDescription>
      </AlertDialogHeader>
      <Notice v-if="s.dialogError">{{ s.dialogError }}</Notice>
      <AlertDialogFooter>
        <AlertDialogCancel :disabled="s.busy">取消</AlertDialogCancel>
        <!-- Keep the dialog open until the parent confirms the deletion. -->
        <Button
          type="button"
          variant="destructive"
          :disabled="s.busy"
          @click="emit('confirm')"
          >{{ action }}</Button
        >
      </AlertDialogFooter>
    </AlertDialogContent>
  </AlertDialog>
</template>
