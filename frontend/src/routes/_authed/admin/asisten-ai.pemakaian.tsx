import { useQuery } from "@tanstack/react-query";
import { createFileRoute, useNavigate } from "@tanstack/react-router";

import type { AiUsagePeriod } from "@/api/client";
import { AiUsagePanel } from "@/components/admin/ai/AiUsagePanel";
import { aiUsageQueryOptions } from "@/lib/admin/ai-queries";

const DEFAULT_PERIOD: AiUsagePeriod = "30d";
// Kept local on purpose: route options stay in the entry chunk that the exam
// page also loads (150 KB budget, docs/TRD.md 8), so `validateSearch` must
// not import `lib/admin/ai` with all its page copy.
const OTHER_PERIODS: readonly AiUsagePeriod[] = ["today", "7d", "month"];

export const Route = createFileRoute("/_authed/admin/asisten-ai/pemakaian")({
  // The period lives in the URL so the tab can be bookmarked and refreshed.
  validateSearch: (search: Record<string, unknown>): { periode?: AiUsagePeriod } => {
    const periode = OTHER_PERIODS.find((value) => value === search.periode);
    return periode ? { periode } : {};
  },
  component: AiUsageTab,
});

/** Tab Pemakaian (FR-84, FR-85): per guru dan per periode. */
function AiUsageTab() {
  const navigate = useNavigate({ from: Route.fullPath });
  const period = Route.useSearch().periode ?? DEFAULT_PERIOD;
  const usage = useQuery(aiUsageQueryOptions(period));

  return (
    <AiUsagePanel
      period={period}
      onPeriodChange={(next) =>
        void navigate({
          search: next === DEFAULT_PERIOD ? {} : { periode: next },
          replace: true,
        })
      }
      usage={usage.data}
      loading={usage.isPending}
      failed={usage.isError}
    />
  );
}
