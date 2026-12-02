import { useNavigate } from "@tanstack/react-router";
import { Play } from "lucide-react";
import { useState } from "react";

import { ApiError, errorMessage, type RoomItem, type RoomProblem } from "@/api/client";
import { Button } from "@/components/ui/button";
import { useToast } from "@/components/ui/toast";
import { useActivateRoom } from "@/lib/teacher";
import { NO_QUESTIONS_TITLE } from "./RoomActions";
import { ActivateRoomDialog } from "./RoomDialogs";

export interface ActivateRoomControlProps {
  room: RoomItem;
  questionCount: number;
  allKeyed: boolean;
  /** `409 ROOM_NOT_READY`: daftar soal bermasalah untuk `ActivationProblems`. */
  onProblems: (problems: RoomProblem[]) => void;
  /** Sebelum dialog dibuka (mis. simpan soal yang sedang diubah); `false` membatalkan. */
  beforeOpen?: () => Promise<boolean>;
}

/**
 * Tombol "Aktifkan room" + dialog konfirmasi (desain 04–06). Berhasil: toast
 * dan pindah ke halaman room aktif (desain 07).
 */
export function ActivateRoomControl({
  room,
  questionCount,
  allKeyed,
  onProblems,
  beforeOpen,
}: ActivateRoomControlProps) {
  const [open, setOpen] = useState(false);
  const activate = useActivateRoom();
  const navigate = useNavigate();
  const { toast } = useToast();

  const confirm = () =>
    activate.mutate(room.id, {
      onSuccess: () => {
        setOpen(false);
        toast({
          title: "Room aktif",
          description: "Bagikan Room ID atau link ke siswa.",
          variant: "success",
        });
        void navigate({ to: "/guru/room/$id", params: { id: room.id } });
      },
      onError: (err) => {
        setOpen(false);
        if (err instanceof ApiError && err.code === "ROOM_NOT_READY") {
          onProblems(err.problems);
          return;
        }
        toast({ title: "Room gagal diaktifkan", description: errorMessage(err), variant: "error" });
      },
    });

  return (
    <>
      <Button
        type="button"
        disabled={questionCount === 0}
        title={questionCount === 0 ? NO_QUESTIONS_TITLE : undefined}
        onClick={async () => {
          if (beforeOpen && !(await beforeOpen())) return;
          setOpen(true);
        }}
      >
        <Play aria-hidden="true" />
        Aktifkan room
      </Button>
      <ActivateRoomDialog
        open={open}
        onOpenChange={setOpen}
        room={room}
        questionCount={questionCount}
        allKeyed={allKeyed}
        processing={activate.isPending}
        onConfirm={confirm}
      />
    </>
  );
}
