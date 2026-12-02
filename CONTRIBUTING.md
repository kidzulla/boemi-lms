# Berkontribusi ke Boemi LMS

Terima kasih sudah mau membantu.

## Cara repo ini dikelola

Repo publik ini adalah **salinan satu arah** dari repo pengembangan utama. Setiap rilis (`vX.Y.Z`) masuk ke sini sebagai satu commit, jadi riwayat commit di sini adalah riwayat rilis, bukan riwayat pengembangan harian.

Akibatnya:

- **Laporan bug dan usulan fitur:** buka Issue. Sertakan versi Boemi LMS (lihat `/admin/system` atau file `VERSION` di folder instalasi), langkah untuk mengulang masalahnya, dan apa yang Anda harapkan terjadi.
- **Pull request:** boleh dan dibaca, tetapi tidak di-merge langsung di sini. Perubahan yang diterima diterapkan pemelihara ke repo utama, lalu muncul di rilis berikutnya dengan nama Anda dicantumkan di catatan rilis. PR di repo ini kemudian ditutup dengan tautan ke rilis itu.
- **Masalah keamanan:** jangan dibuka sebagai Issue publik. Pakai fitur "Report a vulnerability" di tab Security repo ini.

## Sebelum mengirim perubahan

1. Baca `docs/TRD.md` untuk bagian yang Anda sentuh; aturan yang tidak boleh dilanggar ada di `CLAUDE.md`.
2. Jalankan `make lint` dan `make test` sampai lulus.
3. Jika mengubah API, jalankan `make openapi` dan ikutkan hasilnya.
4. Pesan commit mengikuti Conventional Commits, misalnya `fix(exam): timer tidak berhenti saat tab disembunyikan`.

Jangan menyertakan password, API key, file `.env`, atau data siswa asli di Issue, PR, maupun tangkapan layar.

## Lisensi kontribusi

Boemi LMS berlisensi [AGPL-3.0](LICENSE). Dengan mengirim kontribusi, Anda setuju kontribusi itu dilisensikan dengan lisensi yang sama.
