# AmoyDash — Developer Guide & Agent Rules

## 1. Identitas Proyek
- **Nama:** AmoyDash
- **Tipe:** Self-hosted Linux/Docker management dashboard
- **Target deploy:** VPS / server pribadi (1 vCPU + 1 GB RAM masih nyaman)
- **Filosofi:** Satu binary, minimal dependencies, kencang, aman, gak berantakan.

## 2. Aturan Non-Negotiable
1. **Bahasa core backend = Rust.** Pakai framework **Axum** + runtime **Tokio**.
2. **Frontend di-serve dari backend.** Jangan pisah frontend server. HTML/CSS/JS jadi static assets di dalam binary.
3. **Docker access wajib via `bollard` crate.** Dilarang hard spawn `docker` CLI di core flow, kecuali untuk fallback yang dijelaskan eksplisit.
4. **Auth wajib di semua endpoint mutatif.** Login pakai JWT/secure cookie. Password disimpan pakai Argon2id.
5. **File path wajib disanitasi.** Blokir `..`, null byte, symlink traversal. Root browse terbatas di `/opt`, `/home`, `/var/lib/docker/volumes`, atau whitelist yang dikonfigurasi.
6. **Default bind `127.0.0.1`.** Public exposure wajib pakai reverse proxy (Caddy/Nginx/Cloudflare Tunnel) + TLS.
7. **Jangan menyimpan secret plaintext.** Semua API key/token config di database SQLite yang terenkripsi atau file permission strict (`0600`).
8. **Jangan exfiltrasi data.** Tidak ada telemetry, analytics, atau outbound call tanpa izin.
9. **Container logs streaming dibatasi.** Max `tail=2000` dan auto-close connection setelah 5 menit idle.
10. **UI/UX fokus fungsi, bukan animasi.** Dashboard minimalis, cepat render, gak pakai framework JS berat.

## 3. Stack Detail
| Layer | Teknologi |
|---|---|
| Backend | Rust (Axum, Tokio, Serde) |
| Docker | `bollard` crate via `/var/run/docker.sock` |
| Database | `rusqlite` (config, user, session) |
| Password | `argon2` crate |
| Stats | Manual parser `/proc/stat`, `/proc/meminfo`, `/proc/net/dev`, `/sys/block/*/stat` |
| Frontend | HTML + Tailwind CSS + Vanilla JS (served by Axum) |
| Build | `cargo build --release` |
| Deploy | systemd service |

## 4. API Contract (JSON)
### 4.1 Health
- `GET /api/health`
- Response: `{ "status": "ok", "version": "0.1.0" }`

### 4.2 Auth
- `POST /api/login`
  - Body: `{ "username": "admin", "password": "secret" }`
  - Success: `200` + `Set-Cookie: session=...; HttpOnly; SameSite=Strict; Secure`
  - Fail: `401`
- `POST /api/logout`
  - Response: `200`

### 4.3 System Stats
- `GET /api/stats`
- Response:
```json
{
  "cpu_percent": 12.5,
  "memory": { "total": 4096000, "used": 1234000, "free": 2862000, "percent": 30.1 },
  "disk": { "total": 100000000, "used": 45000000, "free": 55000000, "percent": 45.0 },
  "network": { "rx_bytes": 123456789, "tx_bytes": 98765432 }
}
```

### 4.4 Containers
- `GET /api/containers`
- Response: `[{ "id": "abc123", "name": "nginx", "image": "nginx:latest", "state": "running", "ports": ["80:80"], "created": 1700000000 }]`
- `POST /api/containers/{id}/start`
- `POST /api/containers/{id}/stop`
- `POST /api/containers/{id}/restart`
- `DELETE /api/containers/{id}`
- `GET /api/containers/{id}/logs?tail=200`
  - Response: text/plain stream

### 4.5 App Store (Compose)
- `GET /api/apps`
  - Response: `[{ "id": "nginx", "name": "Nginx", "description": "Web server", "compose_url": "https://.../nginx-compose.yml" }]`
- `POST /api/apps/install`
  - Body: `{ "id": "nginx", "variables": { "PORT": "8080" } }`
  - Response: `{ "success": true, "path": "/opt/amoydash/stacks/nginx" }`

### 4.6 File Manager
- `GET /api/files?path=/home`
  - Response: `[{ "name": "ubuntu", "type": "directory", "size": 4096, "modified": 1700000000 }]`
- `POST /api/files/upload?path=/home/ubuntu`
  - Multipart file upload
- `GET /api/files/download?path=/home/ubuntu/file.txt`
- `DELETE /api/files?path=/home/ubuntu/file.txt`
- `POST /api/files/mkdir?path=/home/ubuntu/newdir`

## 5. Langkah Implementasi (Urut!)
### Fase 0: Setup
1. Inisialisasi project Rust: `cargo new amoydash --bin`.
2. Tambah dependencies: `axum`, `tokio`, `tower`, `tower-http`, `serde`, `serde_json`, `bollard`, `rusqlite`, `argon2`, `tracing`, `chrono`.
3. Setup `src/main.rs` dengan `Router` Axum dasar.

### Fase 1: Foundation
4. Implement `/api/health`.
5. Setup SQLite dengan tabel: `users`, `sessions`, `settings`.
6. Implement argon password hashing + `/api/login`, `/api/logout`.
7. Buat middleware auth untuk endpoint sensitif.

### Fase 2: Docker Core
8. Koneksi `bollard` ke Docker socket.
9. Implement `GET /api/containers` (read-only).
10. Implement `POST /api/containers/{id}/start|stop|restart`.
11. Implement `DELETE /api/containers/{id}`.
12. Implement streaming logs `GET /api/containers/{id}/logs`.

### Fase 3: Stats
13. Parser `/proc/stat` untuk CPU usage.
14. Parser `/proc/meminfo` untuk memory.
15. Parser `/proc/net/dev` untuk network RX/TX.
16. Implement `GET /api/stats`.

### Fase 4: App Store
17. Simpan daftar template di `assets/templates.json` atau SQLite.
18. Endpoint `GET /api/apps`.
19. Endpoint `POST /api/apps/install` yang men-download compose file dan jalankan `docker compose up -d` via command spawn (hanya di sini boleh CLI karena `bollard` tidak menjalankan compose otomatis).

### Fase 5: File Manager
20. Implement `GET /api/files` dengan sanitasi path.
21. Implement upload/download/delete/mkdir.
22. Batasi akses ke whitelist direktori.

### Fase 6: Frontend
23. Buat folder `frontend/` dengan HTML/Tailwind/JS.
24. Build script untuk copy `frontend/dist` ke `assets/` Rust saat compile.
25. Serve static file dari Axum (`tower_http::services::ServeDir`).
26. Tampilkan dashboard stat, container list, logs, file manager.

### Fase 7: Polish
27. Validasi semua input (serde + custom validator).
28. Error handling konsisten: `{ "error": "message" }`.
29. Logging request sederhana dengan tracing.
30. Dokumentasi build & run.

### Fase 8: Deploy
31. `cargo build --release`.
32. Buat systemd unit `/etc/systemd/system/amoydash.service`.
33. Bind ke `127.0.0.1:8080`, expose via Caddy/Nginx dengan TLS.
34. Setup firewall (`ufw`/`iptables`).

## 6. Checklist Keamanan
- [ ] Auth di endpoint: `start`, `stop`, `restart`, `remove`, `install`, `upload`, `delete`, `mkdir`.
- [ ] Path sanitasi: reject `..`, null byte, absolute path injection.
- [ ] Session cookie: `HttpOnly`, `Secure`, `SameSite=Strict`, expiry 24 jam.
- [ ] Docker socket tidak di-mount ke frontend/JS.
- [ ] Tidak ada eval/exec user input.
- [ ] Rate limiter pada `/api/login` (5x per menit).
- [ ] File upload dibatasi ukuran (max 100 MB default).
- [ ] Secret disimpan di SQLite dengan enkripsi file atau permission `0600`.

## 7. Aturan untuk AI Agent / Antigravity
- **Wajib ikuti PRD.md dan file ini.** Kalau ada konflik, file ini yang menang.
- **Jangan ganti bahasa core.** Rust + Axum tetap.
- **Jangan tambah fitur di luar scope tanpa persetujuan.** Lewati nice-to-have.
- **Setiap endpoint baru wajib punya:** handler, validasi input, error response, dan test minimal 1.
- **Jangan gunakan `unsafe` tanpa penjelasan.** Jika butuh, dokumentasikan alasannya.
- **Setiap kali pakai `std::process::Command`, catat alasannya.** Core harus tetap `bollard`.
- **Static frontend di-embed ke binary.** Jangan serve dari disk terpisah.
- **Setelah selesai tiap fase, minta review sebelum lanjut fase berikutnya.**

## 8. Kriteria Selesai MVP
- `cargo run` berhasil, binary jalan di `127.0.0.1:8080`.
- Login/logout berfungsi.
- Dashboard menampilkan CPU, RAM, Disk, Network.
- Container bisa dilihat, start, stop, restart, remove.
- File manager bisa browse 1 direktori dan upload/download file kecil.
- Tidak ada error path traversal, session cookie aman.

---
*Dokumen ini adalah single source of truth untuk arsitektur, aturan, dan langkah pengerjaan AmoyDash.*
