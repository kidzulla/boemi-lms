import { QueryClient, QueryClientProvider, queryOptions } from "@tanstack/react-query";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ComponentProps } from "react";

import { ApiError, type MonitorRoomInfo, type MonitorSnapshot } from "@/api/client";
import { ToastProvider } from "@/components/ui/toast";
import type * as QueriesModule from "@/lib/monitor/queries";
import { saveRooms } from "@/lib/monitor/storage";
import { PARTICIPANTS, ROOM_A, ROOM_B, ROOM_B_CLOSED, SERVER_NOW } from "./fixtures";
import { MonitorDashboard } from "./MonitorDashboard";

let current: MonitorSnapshot = { server_now: SERVER_NOW, rooms: [], items: [] };
const fetchRoom = vi.fn<(code: string) => Promise<MonitorRoomInfo>>();

vi.mock("@/lib/monitor/queries", async (importActual) => {
  const actual = await importActual<typeof QueriesModule>();
  return {
    ...actual,
    fetchMonitorRoom: (code: string) => fetchRoom(code),
    snapshotQueryOptions: (codes: string[]) =>
      queryOptions({
        queryKey: actual.monitorKeys.snapshot(codes),
        queryFn: async () => current,
        enabled: codes.length > 0,
        staleTime: 0,
      }),
  };
});

const USER = "0190a1b2-0000-7000-8000-00000000aaaa";
const sound = { enabled: true, toggle: vi.fn(), play: vi.fn() };

function setup(extra: Partial<ComponentProps<typeof MonitorDashboard>> = {}) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <ToastProvider>
        <MonitorDashboard userId={USER} heading="Pengawasan ujian" sound={sound} {...extra} />
      </ToastProvider>
    </QueryClientProvider>,
  );
  return client;
}

function roomInfo(code: string, title: string): MonitorRoomInfo {
  return {
    code,
    title,
    subject_name: "IPA",
    teacher_name: "Bu Sari",
    target_classes: [],
    status: "active",
    own: false,
  };
}

function storedRooms(): unknown {
  return JSON.parse(window.localStorage.getItem("boemi.monitor.rooms") ?? "{}");
}

beforeEach(() => {
  window.localStorage.clear();
  fetchRoom.mockReset();
  sound.play.mockReset();
  current = { server_now: SERVER_NOW, rooms: [ROOM_A, ROOM_B], items: PARTICIPANTS };
});

describe("MonitorDashboard (S11)", () => {
  it("pop-up Tambah room terbuka otomatis; Room tidak tersedia lalu berhasil", async () => {
    const user = userEvent.setup();
    fetchRoom.mockRejectedValueOnce(
      new ApiError(404, { code: "ROOM_UNAVAILABLE", message: "Room tidak tersedia" }),
    );
    fetchRoom.mockResolvedValueOnce(roomInfo("K7M4QX", ROOM_A.title ?? ""));
    current = { server_now: SERVER_NOW, rooms: [ROOM_A], items: PARTICIPANTS.slice(0, 6) };
    setup();

    const dialog = await screen.findByRole("dialog", { name: "Tambah room" });
    const input = within(dialog).getByLabelText("Room ID");
    await user.type(input, "zzzzzz");
    await user.click(within(dialog).getByRole("button", { name: "Tambah" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Room tidak tersedia");

    await user.clear(input);
    await user.type(input, "k7m4qx");
    await user.click(within(dialog).getByRole("button", { name: "Tambah" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(fetchRoom).toHaveBeenLastCalledWith("K7M4QX");
    expect(storedRooms()).toEqual({ [USER]: ["K7M4QX"] });
    expect(await screen.findByText("Salsabila Putri")).toBeInTheDocument();
    expect(screen.getByText("6 dari 6 siswa")).toBeInTheDocument();
  });

  it("bunyi + toast hanya untuk pelanggaran baru dari siswa yang lolos filter", async () => {
    saveRooms(USER, ["K7M4QX", "P3HW9R"]);
    const client = setup();
    expect(await screen.findByText("Gita Anjani")).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

    // Filter kelas 9A lewat bottom sheet HP.
    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: "Filter" }));
    const sheet = await screen.findByRole("dialog", { name: "Filter siswa" });
    await user.click(within(sheet).getByRole("button", { name: "Kelas" }));
    await user.click(within(sheet).getByRole("option", { name: /9A/ }));
    await user.click(within(sheet).getByRole("button", { name: "Tampilkan 2 siswa" }));
    expect(screen.getByText("2 dari 8 siswa")).toBeInTheDocument();

    // Ahmad (8A, tersembunyi filter) dan Gita (9A, tampil) melanggar.
    current = {
      ...current,
      items: PARTICIPANTS.map((p) =>
        p.full_name === "Ahmad Fauzi" || p.full_name === "Gita Anjani"
          ? {
              ...p,
              violation_count: 1,
              needs_attention: true,
              last_violation_kind: "tab_hidden" as const,
              last_violation_at: SERVER_NOW,
            }
          : p,
      ),
    };
    await act(() => client.invalidateQueries());
    expect(await screen.findByText("Gita Anjani perlu ditegur")).toBeInTheDocument();
    expect(screen.queryByText("Ahmad Fauzi perlu ditegur")).not.toBeInTheDocument();
    expect(sound.play).toHaveBeenCalledTimes(1);
  });

  it("room ditutup bertanda Ditutup; berhenti mengawasi menghapusnya dari daftar", async () => {
    saveRooms(USER, ["K7M4QX", "P3HW9R"]);
    current = { ...current, rooms: [ROOM_A, ROOM_B_CLOSED] };
    setup();
    const user = userEvent.setup();
    const toggle = await screen.findByRole("button", { name: /Room yang diawasi · 2/ });
    await waitFor(() => expect(toggle).toHaveTextContent("P3HW9R (ditutup)"));
    await user.click(toggle);
    expect(screen.getByText(/tidak diperbarui lagi/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Berhenti mengawasi P3HW9R" }));
    const confirm = await screen.findByRole("alertdialog", {
      name: "Berhenti mengawasi room ini?",
    });
    await user.click(within(confirm).getByRole("button", { name: "Berhenti mengawasi" }));
    await waitFor(() => expect(storedRooms()).toEqual({ [USER]: ["K7M4QX"] }));
  });

  it("room yang tidak tersedia lagi dibuang dari daftar", async () => {
    saveRooms(USER, ["K7M4QX", "ZZZZZZ"]);
    current = {
      ...current,
      rooms: [
        ROOM_A,
        { code: "ZZZZZZ", title: null, status: "unavailable", closed_at: null, entered_count: 0 },
      ],
    };
    setup();
    expect(await screen.findByText("Room tidak tersedia lagi")).toBeInTheDocument();
    expect(storedRooms()).toEqual({ [USER]: ["K7M4QX"] });
  });
});

describe("MonitorDashboard mode pengawas guru (S12)", () => {
  const ownLink = (code: string) => (
    <a href={`/guru/room/${code}`}>Room milikmu · Buka halaman room</a>
  );

  it("room milik guru (ownCodes) bertanda Room milikmu; room guru lain tidak", async () => {
    saveRooms(USER, ["K7M4QX", "P3HW9R"]);
    setup({ heading: "Mode pengawas", ownCodes: ["P3HW9R"], renderOwnRoomLink: ownLink });
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: /Room yang diawasi · 2/ }));
    const links = screen.getAllByRole("link", { name: "Room milikmu · Buka halaman room" });
    expect(links).toHaveLength(1);
    expect(links[0]).toHaveAttribute("href", "/guru/room/P3HW9R");
  });

  it("MonitorRoomInfo.own dari Tambah room langsung memberi tanda", async () => {
    const user = userEvent.setup();
    fetchRoom.mockResolvedValueOnce({ ...roomInfo("K7M4QX", ROOM_A.title ?? ""), own: true });
    current = { server_now: SERVER_NOW, rooms: [ROOM_A], items: PARTICIPANTS.slice(0, 6) };
    setup({ heading: "Mode pengawas", renderOwnRoomLink: ownLink });
    const dialog = await screen.findByRole("dialog", { name: "Tambah room" });
    await user.type(within(dialog).getByLabelText("Room ID"), "k7m4qx");
    await user.click(within(dialog).getByRole("button", { name: "Tambah" }));
    await user.click(await screen.findByRole("button", { name: /Room yang diawasi · 1/ }));
    expect(
      screen.getByRole("link", { name: "Room milikmu · Buka halaman room" }),
    ).toBeInTheDocument();
  });

  it("pengawas (tanpa renderOwnRoomLink) tidak pernah melihat tanda", async () => {
    saveRooms(USER, ["P3HW9R"]);
    setup({ ownCodes: ["P3HW9R"] });
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: /Room yang diawasi · 1/ }));
    expect(screen.queryByText("Room milikmu · Buka halaman room")).not.toBeInTheDocument();
  });
});
