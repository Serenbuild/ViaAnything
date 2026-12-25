import { useEffect, useState, type FormEvent } from "react";
import { ArrowRight, Check, LoaderCircle, Radio } from "lucide-react";
import { toast } from "sonner";
import { api } from "@/lib/api";
import type { ProxyProfile, ProxyScheme } from "@/lib/models";
import { displayEndpoint, parseBypass, validateProfile } from "@/lib/validation";
import { useI18n } from "@/lib/i18n";
import { useProgress } from "@/lib/useProgress";
import { toastError } from "@/components/errorToast";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { FormSelect } from "@/components/ui/select";

interface Props { open: boolean; initial?: ProxyProfile | null; onOpenChange: (next: boolean) => void; onSave: (profile: ProxyProfile) => Promise<void> }
const blank = (): ProxyProfile => ({ id: crypto.randomUUID(), name: "", scheme: "http", host: "127.0.0.1", port: 7890, bypass: ["localhost", "127.0.0.1", "::1"] });

export function ProxyEditor({ open, initial, onOpenChange, onSave }: Props) {
  const { t } = useI18n();
  const [form, setForm] = useState<ProxyProfile>(blank);
  // Both kept as typed: a list would lose the comma just entered, and a number cannot be empty.
  const [bypass, setBypass] = useState("");
  const [port, setPort] = useState("");
  const [busy, setBusy] = useState(false);
  const { running, track } = useProgress();
  useEffect(() => {
    if (!open) return;
    const next = initial ? structuredClone(initial) : blank();
    setForm(next);
    setBypass(next.bypass.join(", "));
    setPort(String(next.port));
  }, [open, initial]);
  const draft = (): ProxyProfile => ({ ...form, name: form.name.trim(), host: form.host.trim(), port: Number(port), bypass: parseBypass(bypass) });
  const testing = running.has(displayEndpoint(draft()));

  async function submit(event: FormEvent) {
    event.preventDefault();
    const profile = draft();
    const problem = validateProfile(profile);
    if (problem) return toast.error(t(problem));
    setBusy(true);
    try { await onSave(profile); onOpenChange(false); toast.success(t("proxyForm.saved")); }
    catch (error) { toastError(error, t); }
    finally { setBusy(false); }
  }
  async function test() {
    const profile = draft();
    const problem = validateProfile(profile);
    if (problem) return toast.error(t(problem));
    // The form can change before the reply arrives, so the result names what was tested.
    const endpoint = displayEndpoint(profile);
    await track(endpoint, async () => {
      try {
        const result = await api.testProxy(profile);
        if (result.reachable) toast.success(t("proxyForm.portOk", { endpoint, latency: result.latencyMs ?? "—" }), { description: t("proxy.reachableDetail") });
        else toast.error(t("proxyForm.portFail", { endpoint }), { description: t("proxy.unreachableDetail"), duration: 12000 });
      } catch (error) { toastError(error, t); }
    });
  }
  return <Dialog open={open} onOpenChange={onOpenChange}><DialogContent>
    <div className="mb-6 flex size-11 items-center justify-center rounded-[14px] bg-[var(--primary-subtle)] text-[var(--primary)]"><Radio size={21}/></div>
    <DialogTitle className="text-[21px] font-semibold tracking-[-.035em] text-[var(--foreground)]">{initial ? t("proxyForm.edit") : t("proxyForm.create")}</DialogTitle>
    <DialogDescription className="mb-7 mt-1.5 text-[13px] leading-relaxed text-[var(--soft-foreground)]">{t("proxyForm.description")}</DialogDescription>
    <form onSubmit={submit} className="space-y-5">
      <Field label={t("proxyForm.name")}><Input autoFocus placeholder={t("proxyForm.namePlaceholder")} value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} /></Field>
      <div className="grid grid-cols-[1fr_1.2fr_.8fr] gap-3">
        <Field label={t("proxyForm.protocol")}><FormSelect ariaLabel={t("proxyForm.protocol")} value={form.scheme} onValueChange={(scheme) => setForm((prev) => ({ ...prev, scheme: scheme as ProxyScheme }))} options={[{ value: "http", label: "HTTP" }, { value: "socks5", label: "SOCKS5" }]}/></Field>
        <Field label={t("proxyForm.host")}><Input spellCheck={false} value={form.host} onChange={(e) => setForm({ ...form, host: e.target.value })}/></Field>
        <Field label={t("proxyForm.port")}><Input inputMode="numeric" type="number" min={1} max={65535} value={port} onChange={(e) => setPort(e.target.value)}/></Field>
      </div>
      <Field label={t("proxyForm.bypass")} hint={t("proxyForm.bypassHint")}><Input spellCheck={false} value={bypass} onChange={(e) => setBypass(e.target.value)} /></Field>
      <div className="rounded-xl border border-[var(--border)] bg-[var(--surface-tinted)] p-3 text-[12px] leading-relaxed text-[var(--muted-foreground)]">{t("proxyForm.testDisclaimer")}</div>
      <div className="flex items-center justify-between gap-3 border-t border-[var(--border-subtle)] pt-5">
        <Button type="button" variant="secondary" onClick={test} disabled={testing}>{testing ? <LoaderCircle className="animate-spin" size={15}/> : <Check size={15}/>} {t("proxyForm.test")}</Button>
        <Button disabled={busy} type="submit">{busy ? <LoaderCircle className="animate-spin" size={15}/> : <ArrowRight size={15}/>} {t("proxyForm.save")}</Button>
      </div>
    </form>
  </DialogContent></Dialog>;
}

export function Field({ label, hint, children }: { label: string; hint?: string; children: React.ReactNode }) {
  return <label className="block"><span className="mb-2 block text-[10px] font-bold tracking-[.105em] text-[var(--muted-foreground)]">{label}</span>{children}{hint && <span className="mt-2 block text-[11px] text-[var(--soft-foreground)]">{hint}</span>}</label>;
}
