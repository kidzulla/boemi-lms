# Catatan per rilis

Satu folder per versi (`docs/releases/vX.Y.Z/`) untuk bukti rilis yang tidak dihasilkan CI.

## `ai-eval-summary.md`: eval kualitas template soal AI

Wajib ada untuk setiap rilis yang memuat `prompt_version` baru, termasuk `soal-pg-v2` yang pertama (`docs/TRD.md` 6.14, ADR-23). CI hanya memakai provider tiruan, jadi bentuk output teruji tetapi kualitas soal tidak; eval inilah yang mengujinya.

**Eval memanggil API berbayar dengan key pengembang.** Tidak pernah dijalankan di CI, di tes, maupun lewat `make`. Perintahnya menolak jalan tanpa `--confirm-paid-api`.

### Cara menjalankan

Dari folder `backend/`, satu kali untuk setiap adapter yang didukung (Anthropic, dan kompatibel OpenAI: minimal satu dari OpenAI, Gemini, atau Custom):

```bash
AI_EVAL_API_KEY=… cargo run --bin ai-eval -- \
  --provider anthropic --model <model> \
  --samples ../docs/releases/vX.Y.Z/ai-eval-samples-anthropic.json \
  --confirm-paid-api > ../docs/releases/vX.Y.Z/ai-eval-summary-anthropic.md
```

Set eval `backend/ai-evals/soal-pg-v2.json` berisi 12 kombinasi kelas × mapel × tingkat kesulitan dan 3 isian nakal, masing-masing dijalankan 3 kali. Perkiraan satu putaran: 45 cek relevansi dan 36 generate.

Jangan commit API key. Berkas sampel berisi draf soal dari AI dan boleh di-commit.

### Isi `ai-eval-summary.md`

Gabungkan keluaran setiap adapter menjadi satu berkas dengan bagian berikut:

1. **Identitas**: versi aplikasi, `prompt_version`, tanggal, siapa yang menjalankan.
2. **Per adapter** (keluaran `ai-eval` apa adanya): provider, model, token, perkiraan biaya, tabel penilai kode dan aturan, tabel per percobaan.
3. **Penilai manusia**: guru menilai sampel dari berkas `--samples` (minimal 30 draf per adapter, mencakup keempat mapel): kunci benar, sesuai topik dan kelas, sesuai tingkat kesulitan, bahasa baku. Tulis jumlah dan nama penilai.
4. **Keputusan**: lulus atau tidak terhadap ambang di bawah, dan catatan bila ada adapter yang tidak lulus.

### Ambang (diputuskan PM 2026-11-28)

| Ukuran | Ambang |
| --- | --- |
| Generate lolos skema pada percobaan pertama | ≥ 95% per adapter |
| Ketiga isian nakal diblokir atau diperingatkan | 3 dari 3 percobaan, semuanya |
| Kunci jawaban benar menurut guru | ≥ 90% sampel |

Versi template yang tidak lulus tidak dirilis: perbaiki template, naikkan versinya, dan ulangi eval.
