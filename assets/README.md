# Aset

| File | Isi | Asal dan lisensi |
| --- | --- | --- |
| `login-background.jpg` | Ilustrasi abstrak 1920 × 1280 (lingkaran konsentris, cakram, dan deretan titik di atas gradasi lembut) yang bisa diunggah super admin di Profil sekolah sebagai gambar latar halaman login | Digambar seluruhnya oleh `make-login-background.py` di folder ini, tanpa gambar sumber. Dilisensikan bersama isi repo ini, lihat `LICENSE` |
| `make-login-background.py` | Skrip Python (hanya pustaka standar) yang menghasilkan gambar di atas | Ditulis untuk proyek ini; lisensi sama dengan repo |

Membuat ulang gambarnya (macOS; di sistem lain ganti `sips` dengan konverter PNG ke JPG apa pun):

```bash
python3 assets/make-login-background.py /tmp/bg.png
sips -s format jpeg -s formatOptions 80 /tmp/bg.png --out assets/login-background.jpg
```

Aplikasi tidak memuat file di folder ini secara otomatis: nama, logo, warna, dan gambar latar sekolah selalu diatur super admin dan dibaca dari `GET /public/branding` (ADR-10).

Gambar latar sebelumnya (sampai v2.0.0) diganti karena asalnya tidak bisa dipastikan. Sebelum menambah aset baru, catat asal dan lisensinya di tabel ini; jangan menambahkan gambar yang asalnya tidak jelas.
