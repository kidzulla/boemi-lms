import type { Meta, StoryObj } from "@storybook/react-vite";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
  Outlet,
  RouterProvider,
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
} from "@tanstack/react-router";

import type { MeResponse } from "@/api/client";
import { BrandingProvider } from "@/lib/branding/BrandingProvider";
import { neutralBranding } from "@/lib/branding/branding";
import { AdminShell } from "./app-shell";

const me: MeResponse = {
  id: "00000000-0000-7000-8000-000000000001",
  username: "admin",
  full_name: "Operator Sekolah",
  role: "super_admin",
  school: { name: "SMP Nusantara 1" },
};

function Page({ title }: { title: string }) {
  return <h1 className="text-2xl font-semibold text-text">{title}</h1>;
}

function makeRouter(initialPath: string) {
  const rootRoute = createRootRoute({
    component: () => (
      <AdminShell me={me}>
        <Outlet />
      </AdminShell>
    ),
  });
  const routes = [
    ["/admin", "Dashboard"],
    ["/admin/kelas", "Kelas"],
    ["/admin/mapel", "Mata pelajaran"],
    ["/admin/pengampu", "Guru pengampu"],
    ["/admin/guru", "Akun guru"],
    ["/admin/siswa", "Akun siswa"],
    ["/admin/profil-sekolah", "Profil sekolah"],
  ].map(([path, title]) =>
    createRoute({ getParentRoute: () => rootRoute, path, component: () => <Page title={title} /> }),
  );
  return createRouter({
    routeTree: rootRoute.addChildren(routes),
    history: createMemoryHistory({ initialEntries: [initialPath] }),
  });
}

function Demo({ initialPath }: { initialPath: string }) {
  const queryClient = new QueryClient();
  return (
    <QueryClientProvider client={queryClient}>
      <BrandingProvider
        value={{ ...neutralBranding, name: "SMP Nusantara 1", app_version: "0.2.0" }}
      >
        <RouterProvider router={makeRouter(initialPath)} />
      </BrandingProvider>
    </QueryClientProvider>
  );
}

const meta = {
  title: "UI/AppShell",
  component: Demo,
  parameters: { layout: "fullscreen" },
  args: { initialPath: "/admin" },
} satisfies Meta<typeof Demo>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Dashboard: Story = {};
export const KelasActive: Story = { args: { initialPath: "/admin/kelas" } };
export const Mobile: Story = {
  args: { initialPath: "/admin/guru" },
  globals: { viewport: { value: "mobile1" } },
};
