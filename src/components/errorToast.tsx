import { toast } from "sonner";
import { describeError } from "@/lib/errors";
import type { useI18n } from "@/lib/i18n";

/** Shows what went wrong and what to do about it, long enough to be read. */
export function toastError(error: unknown, t: ReturnType<typeof useI18n>["t"], title?: string) {
  const { message, detail } = describeError(error, t);
  const technical = detail && <span className="mt-1.5 block break-words opacity-75">{t("error.detail", { detail })}</span>;
  toast.error(title ?? message, {
    description: title ? <><span className="block">{message}</span>{technical}</> : technical,
    duration: 12000,
  });
}
