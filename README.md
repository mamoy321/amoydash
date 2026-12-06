# AmoyDash

Panel web satu binary untuk mengelola VPS Linux dan container Docker.

## Kenapa Proyek Ini Dibuat

Sewa VPS kecil (1 vCPU, RAM 1 GB) sering kali serba salah waktu mau pasang panel manajemen. Kalau semuanya dikerjakan lewat SSH, urusan cek log beberapa container, edit file `.env`, atau pindah file antar folder lama-lama makan waktu. Di sisi lain, pasang panel penuh seperti CasaOS rasanya menyenangkan karena ada App Store, File Manager, mount penyimpanan cloud, dan tampilan yang enak dilihat, tapi di balik layar ia menjalankan banyak service terpisah yang lumayan menguras sisa RAM VPS kecil. Panel khusus Docker seperti Portainer lebih ringan, tetapi tidak mengurus file host maupun mount penyimpanan luar.

AmoyDash berangkat dari kebutuhan di tengah-tengah itu: mengambil cara kerja praktis ala CasaOS (pantau server, kelola container, pasang aplikasi lewat template maupun custom compose, buka file host, dan mount Google Drive atau S3), lalu merangkum semuanya ke dalam satu binary Rust tanpa runtime tambahan. Tidak ada proses Node.js di server, tidak perlu database eksternal, dan panelnya sendiri tidak perlu dijalankan di dalam Docker.

## Apa Itu AmoyDash

AmoyDash adalah aplikasi web self-hosted yang berjalan langsung sebagai service `systemd` di Linux (Ubuntu/Debian). Bagian backend dibangun dengan Rust menggunakan `axum`, `tokio`, `bollard`, `rusqlite` (SQLite tertanam), dan `argon2`. Seluruh file antarmuka web (HTML, CSS, dan Vanilla JavaScript) ikut dikompilasi ke dalam binary tersebut, sehingga hasil akhirnya cukup satu file executable berukuran sekitar 5 MB.

Secara bawaan, server hanya mendengarkan koneksi lokal di `127.0.0.1:8080` supaya socket Docker tidak pernah terbuka mentah ke internet. Akses dari luar diarahkan lewat reverse proxy ber-TLS (seperti Caddy atau Nginx) atau lewat SSH tunnel.

## Fungsi Utama

### 1. Pemantauan Kondisi VPS
Membaca data langsung dari filesystem `/proc` di Linux (`/proc/stat`, `/proc/meminfo`, `/proc/net/dev`, `/proc/uptime`, `/proc/loadavg`, dan `/proc/[pid]/status`) serta pemakaian partisi root lewat syscall `statvfs`. Dashboard menampilkan jam server, uptime, beban CPU, pemakaian RAM, kapasitas disk, laju trafik jaringan masuk/keluar (RX/TX), dan daftar proses dengan konsumsi memori tertinggi dalam bentuk grafik.

### 2. Kontrol Container Docker
Terhubung langsung ke `/var/run/docker.sock` memakai `bollard`. Semua container yang ada di VPS akan terbaca otomatis, baik yang dipasang lewat AmoyDash maupun yang sebelumnya sudah kamu jalankan sendiri lewat perintah `docker run` atau `docker compose` di terminal. Dari satu layar kamu bisa menjalankan start, stop, restart, hapus container, membuka port web aplikasinya, atau membaca streaming log secara langsung (dibatasi maksimal 2000 baris awal dan otomatis putus bila 5 menit tanpa aktivitas).

### 3. App Store dan Custom Container
Menyediakan 20 template Docker Compose bawaan yang langsung tertanam di binary (Nginx, Nginx Proxy Manager, Caddy, PostgreSQL, Redis, MariaDB, MongoDB, Adminer, Uptime Kuma, Dozzle, Beszel, n8n, Gitea, Code-Server, FileBrowser, Nextcloud, Jellyfin, Vaultwarden, AdGuard Home, dan WG-Easy). Sebelum memasang aplikasi dari daftar tersebut, kamu bisa mengubah nama stack, port, volume, dan variabel environment terlebih dahulu, atau mengedit isi `docker-compose.yml`-nya. Untuk aplikasi di luar daftar, tersedia menu Custom App yang bisa diisi lewat form maupun tempel YAML sendiri.

### 4. File Manager dan Cloud Mount (`rclone`)
Mengelola isi folder host yang masuk daftar izin (bawaan: `/opt`, `/home`, `/var/lib/docker/volumes`, dan `/mnt/amoydash`). Mendukung navigasi folder, buat direktori baru, ganti nama, hapus, unduh file, unggah file hingga 100 MB, serta editor teks langsung untuk file konfigurasi di bawah 2 MB. Seluruh path diperiksa dengan `canonicalize` untuk menolak percobaan keluar dari folder yang diizinkan (`..` atau symlink luar).

Lewat integrasi `rclone` dan FUSE di Linux, kamu juga bisa memasang penyimpanan luar seperti Google Drive, OneDrive, Dropbox, S3 / Cloudflare R2, WebDAV, dan SFTP langsung ke `/mnt/amoydash/<nama>`. Begitu terpasang, isinya langsung muncul di File Manager dan path-nya bisa dipakai sebagai volume oleh container Docker mana pun.

### 5. Kustomisasi Tampilan dan Keamanan Akun
Antarmuka menggunakan gaya kaca transparan (Liquid Glass) yang responsif di layar monitor maupun ponsel. Lewat menu pengaturan di pojok kiri bawah, kamu bisa mengganti tema kaca gelap/terang, mengatur ketebalan blur, memilih wallpaper bawaan, mengunggah gambar wallpaper dan foto profil layar login sendiri, serta mengganti password admin kapan saja. Password disimpan menggunakan hash Argon2id, session dikunci dengan cookie `HttpOnly` + `SameSite=Strict` + `Secure`, dan percobaan login dibatasi maksimal 5 kali per menit.

## Instalasi Satu Baris (Ubuntu / Debian)

Jalankan perintah berikut sebagai root atau dengan `sudo` (Docker Engine, Docker Compose, `rclone`, dan `fuse3` akan ikut terpasang otomatis bila belum ada):

```bash
curl -fsSL https://raw.githubusercontent.com/mamoy321/amoydash/main/deploy/install.sh | sudo bash
```

Jika ingin memaksa kompilasi langsung dari source di VPS alih-alih mengunduh binary rilis:

```bash
curl -fsSL https://raw.githubusercontent.com/mamoy321/amoydash/main/deploy/install.sh | sudo AMOYDASH_BUILD=source bash
```

Script di atas akan mengunduh binary sesuai arsitektur mesin (`x86_64` atau `aarch64`, atau otomatis build dari source bila rilis belum tersedia), mencocokkan checksum SHA256, memasang Docker + Compose + `rclone` + `fuse3`, membuat user sistem `amoydash`, menanyakan port/username/password awal, lalu menyalakan service `systemd`.

Untuk memperbarui AmoyDash ke versi terbaru langsung dari terminal VPS (mulai v0.1.3 ke atas):

```bash
sudo amoydash update
```

## Cara Mengakses Dashboard

Karena AmoyDash mengaktifkan cookie `Secure` dan hanya mengikat port ke `127.0.0.1:8080`, ada dua cara aman untuk membukanya dari laptop atau HP:

**Opsi A: Pakai Domain + Caddy (HTTPS otomatis, disarankan untuk harian)**

```caddyfile
dash.domainkamu.com {
    reverse_proxy 127.0.0.1:8080
}
```

**Opsi B: Tanpa Domain lewat SSH Tunnel**

Jalankan dari terminal laptop kamu:

```bash
ssh -L 8080:127.0.0.1:8080 user@ip-vps-kamu
```

Lalu buka `http://127.0.0.1:8080` di browser laptop.

## Variabel Konfigurasi

Pengaturan dibaca dari environment variable (pada instalasi systemd tersimpan di `/etc/amoydash/amoydash.env`):

| Variabel | Nilai Bawaan | Keterangan |
|---|---|---|
| `AMOYDASH_BIND` | `127.0.0.1:8080` | Alamat dan port tempat server berjalan |
| `AMOYDASH_DB_PATH` | `~/.config/amoydash/amoydash.db` | Lokasi file database SQLite |
| `AMOYDASH_ADMIN_USER` | `admin` | Username admin saat inisialisasi pertama |
| `AMOYDASH_ADMIN_PASSWORD` | `admin` | Password awal saat database baru dibuat (wajib diganti di VPS) |
| `AMOYDASH_STACKS_DIR` | `/opt/amoydash/stacks` | Direktori penyimpanan folder `docker-compose.yml` dari App Store |
| `AMOYDASH_MOUNTS_DIR` | `/mnt/amoydash` | Direktori titik mount cloud `rclone` |
| `AMOYDASH_FILE_ROOTS` | `/opt,/home,/var/lib/docker/volumes,/mnt/amoydash` | Daftar folder yang boleh dibuka lewat File Manager (dipisah koma) |

## Build Manual dari Source

Jika ingin mengompilasi sendiri tanpa binary rilis:

```bash
git clone https://github.com/mamoy321/amoydash.git
cd amoydash
cargo test
cargo build --release
```

File binary hasil kompilasi akan berada di `target/release/amoydash`.
