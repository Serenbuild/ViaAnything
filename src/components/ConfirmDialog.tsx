import { useState } from "react";
import { LoaderCircle } from "lucide-react";
import { useI18n } from "@/lib/i18n";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";

export interface ConfirmRequest { title: string; description: string; action: string; run: () => Promise<void> }

/**
 * In-app replacement for window.confirm, which tauri-plugin-dialog turns into an async function:
 * its Promise is always truthy, so it cannot guard anything.
 */
export function ConfirmDialog({ request, onClose }: { request: ConfirmRequest | null; onClose: () => void }) {
  const { t } = useI18n();
  const [busy, setBusy] = useState(false);
  async function confirm() {
    if (!request) return;
    setBusy(true);
    try { await request.run(); }
    finally { setBusy(false); onClose(); }
  }
  return <Dialog open={request !== null} onOpenChange={(open) => { if (!open && !busy) onClose(); }}>
    <DialogContent role="alertdialog" className="max-w-[420px]">
      <DialogTitle className="break-words pr-9 text-[17px] font-semibold tracking-[-.025em] text-[var(--foreground)]">{request?.title}</DialogTitle>
      <DialogDescription className="mt-2.5 break-words text-[13px] leading-relaxed text-[var(--muted-foreground)]">{request?.description}</DialogDescription>
      <div className="mt-6 flex justify-end gap-2.5">
        {/* First in the DOM, so the dialog focuses the safe choice. */}
        <Button variant="secondary" disabled={busy} onClick={onClose}>{t("common.cancel")}</Button>
        <Button variant="destructive" className="border border-[var(--destructive)]" disabled={busy} onClick={() => void confirm()}>{busy && <LoaderCircle size={15} className="animate-spin"/>}{request?.action}</Button>
      </div>
    </DialogContent>
  </Dialog>;
}
