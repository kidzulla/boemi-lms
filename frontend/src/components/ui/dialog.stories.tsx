import type { Meta, StoryObj } from "@storybook/react-vite";

import { Button } from "./button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "./dialog";
import { TextField } from "./text-field";

const meta = {
  title: "UI/Dialog",
  component: Dialog,
} satisfies Meta<typeof Dialog>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Open: Story = {
  render: () => (
    <Dialog open>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Ubah kelas</DialogTitle>
          <DialogDescription>Nama kelas unik per tahun ajaran.</DialogDescription>
        </DialogHeader>
        <TextField id="name" label="Nama kelas" defaultValue="7A" />
        <DialogFooter>
          <DialogClose asChild>
            <Button variant="secondary">Batal</Button>
          </DialogClose>
          <Button>Simpan</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  ),
};

export const WithoutCloseButton: Story = {
  render: () => (
    <Dialog open>
      <DialogContent hideClose size="sm">
        <DialogHeader>
          <DialogTitle>Buat kelas dulu</DialogTitle>
          <DialogDescription>
            Setiap siswa harus masuk satu kelas. Belum ada kelas aktif di sekolah ini.
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="secondary">Nanti</Button>
          <Button>Buat kelas</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  ),
};
