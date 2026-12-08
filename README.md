# AmoyDash

Panel web satu binary untuk mengelola satu maupun banyak VPS Linux beserta container Docker, backup Telegram, monitoring alert, App Store (kompatibel CasaOS), dan File Manager.

## Kenapa Proyek Ini Dibuat

Sewa VPS kecil (1 vCPU, RAM 1 GB) sering kali serba salah waktu mau pasang panel manajemen. Kalau semuanya dikerjakan lewat SSH, urusan cek log beberapa container, edit file `.env`, backup rutin, atau pindah file antar folder lama-lama makan waktu. Di sisi lain, panel penuh seperti CasaOS menjalankan banyak service terpisah yang cukup menguras sisa RAM VPS kecil, sedangkan Portainer hanya fokus di Docker tanpa File Manager, cloud mount, maupun backup host.

AmoyDash merangkum seluruh kebutuhan tersebut ke dalam satu binary Rust tanpa runtime tambahan (tidak ada Node.js, tidak perlu database eksternal, dan panelnya sendiri berjalan langsung sebagai service `systemd`).

## Apa Itu AmoyDash

AmoyDash dibangun dengan Rust menggunakan `axum`, `tokio`, `bollard`, `rusqlite` (SQLite tertanam), dan `argon2`. Seluruh antarmuka web (HTML, CSS, dan Vanilla JavaScript) ikut dikompilasi ke dalam satu file executable statis untuk `x86_64` dan `aarch64`.

Secara bawaan, server hanya mengikat koneksi lokal (`127.0.0.1`) agar socket Docker tidak pernah terbuka mentah ke internet publik. Akses harian diarahkan lewat **Cloudflare Tunnel**, **Tailscale**, reverse proxy ber-TLS (**Caddy/Nginx**), atau **SSH Tunnel**.

## Fitur Utama

### 1. Pemantauan Kondisi VPS & Grafik Interaktif
Membaca metrik langsung dari `/proc` Linux (`/proc/stat`, `/proc/meminfo`, `/proc/net/dev`, `/proc/uptime`, `/proc/loadavg`, `/proc/[pid]/status`) dan `statvfs`. Menampilkan jam server, uptime, beban CPU, RAM, disk, trafik jaringan RX/TX, dan daftar proses teratas. Arahkan kursor (atau sentuh di HP) pada grafik **CPU**, **RAM**, maupun **Net Monitor** untuk melihat garis crosshair, waktu sampel, dan nilai tepat di posisi kursor (termasuk satuan `MB/s` dan `Mbps`).

### 2. Kontrol Container Docker & Stack Image Update
Terhubung langsung ke `/var/run/docker.sock` via `bollard`. Mendukung start, stop, restart, hapus container, buka port web, dan streaming log langsung dari browser. Di bagian **Installed Stacks**, tersedia tombol **Check Updates** (membandingkan digest lokal vs manifest registry tanpa mengunduh layer) dan tombol **Update** 1-klik (`docker compose pull` + `up -d --remove-orphans` + opsi auto-prune image lama) dengan live log progress.

### 3. App Store Bawaan & CasaOS AppStore Sync
Menyediakan 21 template bawaan (Nginx, Nginx Proxy Manager, Caddy, PostgreSQL, Redis, MariaDB, MongoDB, Adminer, Uptime Kuma, Dozzle, Beszel, n8n, Gitea, Code-Server, FileBrowser, Nextcloud, Jellyfin, Vaultwarden, AdGuard Home, WG-Easy, dan Telegram Local Bot API) dengan logo brand asli, plus fitur **Sync CasaOS Store** untuk menarik ratusan aplikasi dari **CasaOS Official**, **BigBearCasaOS**, atau repo GitHub CasaOS custom apa pun. Bind mount khas CasaOS (`/DATA/AppData/$AppID`) otomatis dinormalkan ke `./data` di direktori stack agar langsung jalan di VPS Ubuntu biasa.

### 4. File Manager & Cloud Mount (`rclone`)
Mengelola folder host yang masuk daftar izin (bawaan: `/opt`, `/home`, `/var/lib/docker/volumes`, `/mnt/amoydash`) dengan proteksi path traversal (`canonicalize`), upload hingga 100 MB, download, rename, hapus, dan editor teks bawaan. Mendukung mount Google Drive, OneDrive, Dropbox, S3/R2, WebDAV, dan SFTP lewat `rclone` + FUSE.

### 5. Telegram Backup & Health/Crash Alerts
- **Backup Engine:** membuat arsip terkompresi (`.tar.gz`) untuk core AmoyDash, Docker stacks, Docker volumes, folder host, dan CLI hook non-root (misal `hermes backup`), lalu mengirimnya ke Telegram. Mendukung **Telegram Cloud (50 MB)** maupun **Telegram Local Bot API (`tg-bot-api`, hingga 2000 MB)**, jadwal otomatis (harian/interval), serta retensi harian + weekly anchor dengan auto-pruning.
- **Telegram Alerts (cek tiap 60 detik):** mengirim notifikasi otomatis saat CPU, RAM, atau Disk melewati batas (2x berturut-turut), saat container yang sedang berjalan tiba-tiba mati/crash (lengkap dengan 15 baris log terakhir), saat node VPS remote offline, serta notifikasi **Recovered** saat kembali normal dengan cooldown anti-spam.

### 6. Multi-VPS Hub & Node
Kelola beberapa VPS dari satu dashboard utama lewat dropdown **Active VPS** dan halaman **Multi-VPS Nodes**. Komunikasi Hub ke Node menggunakan HTTPS / Tailscale / Cloudflare Tunnel dengan **Node API Token 256-bit** (serta dukungan opsional Cloudflare Access Service Token). Saat memilih VPS remote di dropdown, seluruh tampilan (grafik, container, log, App Store, File Manager, backup) otomatis mengontrol VPS tersebut.

### 7. Tampilan Deep Slate Frost & Keamanan Akun
Antarmuka bergaya **Deep Slate Frost** (gelap/terang) yang ringan di HP Android (navbar bawah responsif di layar mobile, slider **Wallpaper Dim 0% sampai 90%**, upload wallpaper dan avatar kustom). Password disimpan dengan Argon2id, session memakai cookie `HttpOnly` + `SameSite=Strict` + `Secure`, dan login dilindungi rate limiter.

---

## Instalasi Satu Baris (Ubuntu / Debian)

Jalankan perintah berikut sebagai root atau dengan `sudo` (Docker Engine, Docker Compose, `rclone`, dan `fuse3` akan ikut terpasang otomatis bila belum ada):

```bash
curl -fsSL https://raw.githubusercontent.com/mamoy321/amoydash/main/deploy/install.sh | sudo bash
```

Jika ingin memaksa kompilasi langsung dari source di VPS alih-alih mengunduh binary rilis:

```bash
curl -fsSL https://raw.githubusercontent.com/mamoy321/amoydash/main/deploy/install.sh | sudo AMOYDASH_BUILD=source bash
```

### Update ke Versi Terbaru

Untuk memperbarui binary AmoyDash dan konfigurasi service ke rilis terbaru:

```bash
sudo amoydash update
```

---

## Cara Mengakses Dashboard

Karena AmoyDash default berjalan di `127.0.0.1` dengan cookie `Secure`, pilih salah satu cara aman berikut:

**Opsi A: Cloudflare Tunnel (Disarankan, tanpa buka port firewall)**
1. Arahkan subdomain (misal `dash.domainkamu.com`) di Cloudflare Zero Trust Tunnel ke `http://127.0.0.1:2007` (atau port yang kamu pilih saat instalasi).
2. *(Opsional)* Tambahkan Cloudflare Access Policy agar hanya email kamu yang bisa mengakses dashboard.

**Opsi B: Domain + Caddy (HTTPS otomatis)**

```caddyfile
dash.domainkamu.com {
    reverse_proxy 127.0.0.1:2007
}
```

**Opsi C: Tailscale (Akses Privat)**
Akses langsung lewat IP Tailscale VPS bila `AMOYDASH_BIND` diarahkan ke IP Tailscale.

**Opsi D: Tanpa Domain lewat SSH Tunnel**

```bash
ssh -L 2007:127.0.0.1:2007 user@ip-vps-kamu
```

Lalu buka `http://127.0.0.1:2007` di browser laptop.

---

## Panduan Pemakaian Fitur Utama

### 1. Sinkronisasi CasaOS AppStore & Update Stack
1. Buka menu **App Store** lalu klik **Sync CasaOS Store** untuk menarik katalog **CasaOS Official** dan **BigBearCasaOS**.
2. Untuk menambah repo GitHub CasaOS lainnya, klik **Stores**, isi nama dan URL repo, lalu klik **Sync CasaOS Store** lagi.
3. Di bagian **Installed Stacks**, klik **Check Updates** untuk mengecek image container yang punya versi baru, lalu klik **Update** (centang **Prune old images** bila ingin otomatis menghapus image lama).

### 2. Setup Telegram Backup & Alerts
1. Buat bot di `@BotFather` untuk mendapatkan **Bot Token**, lalu masukkan bot ke grup/supergroup Telegram dan jadikan admin (izin *Delete Messages* diperlukan untuk auto-pruning > 48 jam).
2. *(Opsional untuk arsip > 50 MB)* Install **Telegram Local Bot API** langsung dari **App Store** (`tg-bot-api` di `http://127.0.0.1:8081`) agar batas upload naik dari 50 MB menjadi **2000 MB**.
3. Buka menu **Telegram Backup & Alerts**, isi endpoint, Bot Token, dan Chat ID -> klik **Test Connection** -> **Save Settings**.
4. Klik **Auto-Detect** untuk mendeteksi target backup otomatis, lalu klik **Backup Now** untuk uji coba.
5. Scroll ke kartu **Telegram Health & Crash Alerts**, aktifkan monitoring, atur batas CPU/RAM/Disk dan cooldown, klik **Save Alert Settings**, lalu uji dengan **Send Test Alert**.

### 3. Setup Multi-VPS (Hub & Node via Tailscale)

**Langkah A: Di VPS Node (VPS ke-2, dst.)**
1. Pastikan Tailscale aktif (`tailscale ip -4`) dan AmoyDash sudah ter-install.
2. Jalankan perintah berikut agar AmoyDash hanya mendengarkan di IP Tailscale sekaligus membuat **Node API Token 256-bit**:

```bash
TS_IP=$(tailscale ip -4)
NODE_TOKEN=$(openssl rand -hex 32)

sudo sed -i '/^AMOYDASH_BIND=/d' /etc/amoydash/amoydash.env
sudo sed -i '/^AMOYDASH_NODE_TOKEN=/d' /etc/amoydash/amoydash.env
echo "AMOYDASH_BIND=${TS_IP}:2007" | sudo tee -a /etc/amoydash/amoydash.env
echo "AMOYDASH_NODE_TOKEN=${NODE_TOKEN}" | sudo tee -a /etc/amoydash/amoydash.env

sudo systemctl restart amoydash

echo "URL   : http://${TS_IP}:2007"
echo "TOKEN : ${NODE_TOKEN}"
```

*(Jika `ufw` aktif di VPS Node, izinkan khusus dari interface Tailscale)*:
```bash
sudo ufw allow in on tailscale0 to any port 2007 proto tcp
```

**Langkah B: Di VPS Hub (Dashboard Utama)**
1. Buka **Multi-VPS Nodes** di bar atas -> klik **+ Add VPS Node**.
2. Masukkan **Node Name**, **Node URL** (`http://<TS_IP>:2007` atau URL Cloudflare Tunnel), dan **Node API Token** yang disalin dari VPS Node. *(Isi `CF-Access-Client-Id` & `CF-Access-Client-Secret` hanya jika Node juga dilindungi Cloudflare Access)*.
3. Klik **Save Node** lalu klik **Test**. Setelah status hijau **Online**, pilih VPS tersebut dari dropdown **Active VPS** di bagian atas layar.

---

## Variabel Konfigurasi

Pengaturan dibaca dari environment variable (pada instalasi `systemd` tersimpan di `/etc/amoydash/amoydash.env`):

| Variabel | Nilai Bawaan | Keterangan |
|---|---|---|
| `AMOYDASH_BIND` | `127.0.0.1:8080` | Alamat dan port server (misal `127.0.0.1:2007` atau `<tailscale-ip>:2007`) |
| `AMOYDASH_DB_PATH` | `~/.config/amoydash/amoydash.db` | Lokasi file database SQLite |
| `AMOYDASH_ADMIN_USER` | `admin` | Username admin saat inisialisasi pertama |
| `AMOYDASH_ADMIN_PASSWORD` | `admin` | Password awal saat database baru dibuat (wajib diganti di VPS) |
| `AMOYDASH_STACKS_DIR` | `/opt/amoydash/stacks` | Direktori penyimpanan folder `docker-compose.yml` dari App Store |
| `AMOYDASH_MOUNTS_DIR` | `/mnt/amoydash` | Direktori titik mount cloud `rclone` |
| `AMOYDASH_FILE_ROOTS` | `/opt,/home,/var/lib/docker/volumes,/mnt/amoydash` | Daftar folder yang boleh dibuka lewat File Manager (dipisah koma) |
| `AMOYDASH_BACKUP_DIR` | `/var/backups/amoydash` | Direktori penyimpanan sementara dan arsip lokal backup |
| `AMOYDASH_OPERATOR_USER` | `ubuntu` | User non-root untuk menjalankan CLI hook backup |
| `AMOYDASH_NODE_TOKEN` | *(kosong)* | Token API 256-bit untuk mengaktifkan Node Mode via env var (override UI) |

---

## Build Manual dari Source

Jika ingin mengompilasi sendiri tanpa binary rilis:

```bash
git clone https://github.com/mamoy321/amoydash.git
cd amoydash
cargo test
cargo build --release
```

File binary hasil kompilasi akan berada di `target/release/amoydash`.
