import { toast } from "sonner";

/** App toasts (shadcn Sonner). Features call these instead of importing `sonner` directly. */
export const notify = {
  success: (title: string, description?: string) => toast.success(title, { description }),
  error: (title: string, description?: string) => toast.error(title, { description }),
  info: (title: string, description?: string) => toast(title, { description }),
};
