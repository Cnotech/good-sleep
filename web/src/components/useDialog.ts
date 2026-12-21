import { onScopeDispose } from "vue";
import { toast } from "vue-sonner";
import { useApp } from "@/store";

// Form errors stay in the open dialog. Off-page toasts should not cover it.
export function useDialog() {
  const app = useApp();
  toast.dismiss();
  app.dialogOpen = true;
  app.dialogError = "";
  onScopeDispose(() => {
    app.dialogOpen = false;
    app.dialogError = "";
  });
  return app;
}
