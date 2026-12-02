import { useQuery } from "@tanstack/react-query";
import { Outlet, createFileRoute, useRouterState } from "@tanstack/react-router";

import { errorMessage } from "@/api/client";
import { AiStatusCard } from "@/components/admin/ai/AiStatusCard";
import { AiTabs, type AiTab } from "@/components/admin/ai/AiTabs";
import { PageHeader } from "@/components/admin/PageHeader";
import { Banner } from "@/components/ui/banner";
import { useToast } from "@/components/ui/toast";
import {
  AI_PAGE_DESCRIPTION,
  AI_PAGE_TITLE,
  PROBLEM_BANNER_TITLE,
  SECRET_KEY_MISSING_MESSAGE,
  problemCause,
} from "@/lib/admin/ai";
import { aiConfigQueryOptions, useDisableAi, useEnableAi } from "@/lib/admin/ai-queries";
import { usePageTitle } from "@/lib/branding/BrandingProvider";

export const Route = createFileRoute("/_authed/admin/asisten-ai")({
  component: AiAssistantLayout,
});

const AI_PANEL_ID = "ai-tab-panel";

/**
 * /admin/asisten-ai (S16, FR-75–FR-87): kepala halaman, banner masalah, kartu
 * Status fitur, dan tab. Kartu status ada di atas tab supaya terlihat dari
 * Konfigurasi maupun Pemakaian (docs/DESIGN_SYSTEM.md 5.4).
 */
function AiAssistantLayout() {
  usePageTitle("Asisten AI");
  const { toast } = useToast();
  const config = useQuery(aiConfigQueryOptions);
  const enable = useEnableAi();
  const disable = useDisableAi();
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const current: AiTab = pathname.endsWith("/pemakaian") ? "pemakaian" : "konfigurasi";
  const cause = config.data ? problemCause(config.data) : null;

  const fail = (err: unknown) => toast({ title: errorMessage(err), variant: "error" });

  return (
    <>
      <PageHeader title={AI_PAGE_TITLE} description={AI_PAGE_DESCRIPTION} />

      {config.isError ? (
        <Banner variant="warning">Konfigurasi AI tidak bisa dimuat. Muat ulang halaman.</Banner>
      ) : null}
      {config.data && !config.data.secret_key_configured ? (
        <Banner variant="warning">{SECRET_KEY_MISSING_MESSAGE}</Banner>
      ) : null}
      {cause ? (
        <Banner variant="warning" title={PROBLEM_BANNER_TITLE}>
          {cause}
        </Banner>
      ) : null}

      {config.data ? (
        <AiStatusCard
          config={config.data}
          busy={enable.isPending || disable.isPending}
          onEnable={() =>
            enable.mutate(undefined, {
              onSuccess: () => toast({ title: "Asisten AI aktif lagi", variant: "success" }),
              onError: fail,
            })
          }
          onDisable={() =>
            disable.mutate(undefined, {
              onSuccess: () => toast({ title: "Asisten AI dinonaktifkan", variant: "success" }),
              onError: fail,
            })
          }
        />
      ) : null}

      <AiTabs current={current} panelId={AI_PANEL_ID} />
      <div id={AI_PANEL_ID} role="tabpanel" aria-labelledby={`ai-tab-${current}`}>
        <Outlet />
      </div>
    </>
  );
}
