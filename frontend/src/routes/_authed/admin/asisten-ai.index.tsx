import { useQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";
import { useEffect, useState } from "react";

import { AiConfigForm } from "@/components/admin/ai/AiConfigForm";
import { AiPrivacyCard } from "@/components/admin/ai/AiPrivacyCard";
import { useToast } from "@/components/ui/toast";
import { STATUS_TITLE_ID } from "@/lib/admin/ai";
import {
  aiConfigQueryOptions,
  useDeleteAiConfig,
  useSaveAiConfig,
  useTestAiConnection,
} from "@/lib/admin/ai-queries";

export const Route = createFileRoute("/_authed/admin/asisten-ai/")({
  component: AiConfigTab,
});

/**
 * Tab Konfigurasi: form di kolom kiri, kartu "Yang dikirim ke penyedia AI" di
 * kanan (turun ke bawah di HP), tata letak `/admin/profil-sekolah`.
 */
function AiConfigTab() {
  const { toast } = useToast();
  const config = useQuery(aiConfigQueryOptions);
  const test = useTestAiConnection();
  const save = useSaveAiConfig();
  const remove = useDeleteAiConfig();
  // Bumped after a successful save or delete: the form remounts with the
  // saved values. Enable/disable and background refetches do not touch it,
  // so they never wipe a typed key, a passed test, or unsaved edits.
  const [revision, setRevision] = useState(0);

  // The remount unmounts any open dialog before it can return focus, so
  // focus goes to the status card, which now shows the result.
  useEffect(() => {
    if (revision > 0) document.getElementById(STATUS_TITLE_ID)?.focus();
  }, [revision]);

  if (!config.data) return null;
  const current = config.data;

  return (
    <div className="grid gap-6 lg:grid-cols-[2fr_1fr]">
      <AiConfigForm
        key={revision}
        config={current}
        onTest={(body) => test.mutateAsync(body)}
        onSave={async (body) => {
          const wasConfigured = current.provider === body.provider;
          const keyReplaced = wasConfigured && Boolean(body.api_key);
          await save.mutateAsync(body);
          toast({
            title: !wasConfigured
              ? "Asisten AI aktif"
              : keyReplaced
                ? "API key diganti"
                : "Perubahan disimpan",
            variant: "success",
          });
          setRevision((n) => n + 1);
        }}
        onDelete={async () => {
          await remove.mutateAsync(undefined);
          toast({ title: "Konfigurasi AI dihapus", variant: "success" });
          setRevision((n) => n + 1);
        }}
      />
      <aside>
        <AiPrivacyCard />
      </aside>
    </div>
  );
}
