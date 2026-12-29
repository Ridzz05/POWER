# Power

[English](../../README.md) | **Bahasa Indonesia** | [Deutsch](README.de.md) | [Español](README.es.md) | [Français](README.fr.md) | [Português (Brasil)](README.pt-BR.md) | [Русский](README.ru.md) | [العربية](README.ar.md) | [हिन्दी](README.hi.md) | [简体中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md)

> Dokumen ini adalah terjemahan. Bila isinya berbeda, [README bahasa Inggris](../../README.md) yang berlaku.

Power adalah asisten suara untuk Windows 11 yang ditulis dengan Rust. Ucapkan "hey Power", lalu Power dapat membuka aplikasi, folder, dan file, mencari di web, membaca layar, mengeklik, mengetik, menjalankan perintah, dan memasang pengingat. Jawabannya diucapkan, disertai bola hologram di desktop.

Pengenalan dan sintesis suara berjalan di PC Anda. Model bahasa juga dapat dijalankan di sana, atau Anda dapat memakai penyedia mana pun yang memiliki API yang kompatibel dengan OpenAI.

**Bahasa lisan:** Inggris, dan sebagai pilihan Indonesia atau Mandarin. Perintah suara dalam bahasa lain tidak didukung.

## Daftar isi

- [Kemampuan](#kemampuan)
- [Persyaratan](#persyaratan)
- [Instalasi](#instalasi)
- [Konfigurasi](#konfigurasi)
- [Penggunaan](#penggunaan)
- [Aplikasi HP](#aplikasi-hp)
- [Cara kerja](#cara-kerja)
- [Keamanan dan privasi](#keamanan-dan-privasi)
- [Pemecahan masalah](#pemecahan-masalah)
- [Pengembangan dan kontribusi](#pengembangan-dan-kontribusi)
- [Tim](#tim)
- [Lisensi](#lisensi)

## Kemampuan

| Bidang | Contoh ucapan |
|---|---|
| Aplikasi, folder, dan file | "Buka Microsoft Word", "buka folder skripsi di drive D", "buka file anggaran 2026" |
| Browser dan layar | "Cari tiket kereta", "klik Masuk", "tutup tab YouTube" |
| Jendela, volume, dan kecerahan | "Pindah ke Chrome", "atur volume ke 50 persen", "redupkan layar" |
| Musik, cuaca, dan pertanyaan | "Putar lagu Kangen", "besok hujan tidak?" |
| Jawaban cepat | "Berapa 15% dari 240?", "100 dolar berapa rupiah?", "jam berapa di Tokyo?" |
| Pengingat, daftar, dan catatan | "Ingatkan saya jam 7 malam untuk menelepon bank", "tambahkan susu ke daftar belanja", "apa agenda hari ini?" |
| Power sendiri | "Ganti warna jadi biru", "buka setelan", "tidur dulu" |

[Panduan pengguna](../GUIDE.md) (dalam bahasa Inggris) menjelaskan semuanya secara lengkap.

## Persyaratan

- Windows 11.
- [Rust](https://www.rust-lang.org/tools/install) 1.95 atau yang lebih baru, untuk mem-build Power.
- GPU NVIDIA untuk whisper.cpp versi CUDA. Power telah diuji dengan GPU 6 GB yang dipakai bersama oleh pengenalan suara dan model bahasa lokal.
- Model bahasa yang mendukung pemanggilan alat (tool call) dan gambar, di PC ini atau dari penyedia. Layar dapat dibaca oleh model yang terpisah.

## Instalasi

Cara cepat: kerjakan langkah 1 di bagian 3, lalu jalankan `cargo run --release -- setup`. Perintah ini bertanya dulu, lalu mengunduh dan memeriksa berkas yang dijelaskan di bagian 1 dan 2.

### 1. Pengenalan suara

1. Unduh `whisper-bin-win-cuda-12.4.0-x64.zip` dari rilis whisper.cpp [`b5907`](https://github.com/ggml-org/whisper.cpp/releases/tag/b5907), lalu ekstrak ke `%LOCALAPPDATA%\power-whisper\bin`.
2. Letakkan salah satu [model Whisper](https://huggingface.co/ggerganov/whisper.cpp/tree/main) berikut di `%LOCALAPPDATA%\power-whisper\models`. Bila keduanya ada, Power memakai yang lebih besar.

   | Model | Memori GPU | Perintah yang benar: Indonesia | Perintah yang benar: Inggris |
   |---|---:|---:|---:|
   | `ggml-large-v3-turbo-q5_0.bin` | 0,9 GB | 89 / 108 | 56 / 60 |
   | `ggml-large-v3-q5_0.bin` | 1,7 GB | 96 / 108 | 59 / 60 |

   Perintah ujinya pendek, diucapkan oleh suara sintetis, serta diberi gema dan derau.
3. Opsional: letakkan [`smart-turn-v3.2-cpu.onnx`](https://huggingface.co/pipecat-ai/smart-turn-v3) (8 MB, BSD 2-clause) di folder `models` yang sama. Dengan model ini, Power dapat mendengar apakah kalimat sudah selesai, dan menunggu saat Anda berhenti sejenak untuk berpikir.

### 2. Suara

Power memakai suara pertama yang ditemukannya:

1. Supertonic 3, satu-satunya dari ketiganya yang disiapkan untuk bahasa Indonesia. Ekstrak `sherpa-onnx-supertonic-3-tts-int8-2026-05-11` (rilis sherpa-onnx [`tts-models`](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models)) ke `%LOCALAPPDATA%\power-voice`.
2. [Pocket TTS](https://github.com/kyutai-labs/pocket-tts) (`alba`). Ekstrak rilis untuk Windows (v4.0.1) ke sebuah folder di dalam `%LOCALAPPDATA%\power-voice\pocket`. Saat pertama dijalankan, modelnya diunduh dari Hugging Face.
3. Suara bawaan Windows, tanpa pemasangan apa pun.

Bila `POWER_VOICE` diisi, bahasa Inggris tetap memakai suara Pocket TTS tersebut dan Supertonic hanya berbicara bahasa Indonesia. Bahasa Mandarin memiliki suara tersendiri; lihat [panduan pengguna](../GUIDE.md#mandarin).

### 3. Power

1. Klon repositori ini, salin `.env.example` menjadi `.env`, lalu isi [setelannya](#konfigurasi).
2. Jalankan `cargo run --release -- run`.
3. Ucapkan "hey Power" diikuti permintaan Anda.

Agar Power berjalan setiap kali Anda masuk ke Windows, jalankan `cargo run --release -- autostart on`. Perintah ini memasang salinan di `%LOCALAPPDATA%\power` yang tetap membaca `.env` dari folder proyek, jadi jangan pindahkan folder tersebut.

## Konfigurasi

Power membaca setelan berikut dari `.env`:

| Setelan | Kegunaan |
|---|---|
| `POWER_API_BASE` | Alamat API yang kompatibel dengan OpenAI |
| `POWER_API_KEY` | Kunci API tersebut; untuk model di PC ini boleh diisi apa saja, misalnya `local` |
| `POWER_MODEL` | Nama model |
| `POWER_VISION_MODEL` | Opsional: model lain untuk membaca layar |
| `POWER_LANGUAGE` | Opsional: `id` untuk bahasa Indonesia atau `zh` untuk Mandarin, di samping bahasa Inggris |
| `POWER_SERVER` | Opsional: perintah untuk menjalankan server model di PC ini |
| `POWER_FOLLOW_UP` | Opsional: lama waktu dalam detik setelah jawaban ketika frasa pemanggil tidak diperlukan; bawaannya 30, dan `0` berarti selalu diperlukan |
| `POWER_VOICE` | Opsional: suara Pocket TTS lain, seperti `george`, `paul`, atau `charles`; bila kosong, `alba` |
| `POWER_MIC` | Opsional: sebagian nama mikrofon, misalnya `AudioRelay`; bila kosong, mikrofon bawaan Windows |
| `POWER_CITY` | Opsional: kota Anda untuk cuaca; bila kosong, kota tempat tinggal yang pernah Anda sebutkan kepada Power |
| `POWER_SEARCH_KEY` | Opsional: kunci [Tavily](https://tavily.com), agar jawaban dari web didapat tanpa membuka browser |
| `POWER_LOG_IGNORED` | Opsional: `1` juga mencatat ucapan yang tidak ditujukan kepada Power ke `power.log`, untuk mencari tahu mengapa ucapan itu diabaikan |
| `POWER_TALK_KEY` | Opsional: tombol yang ditahan selama berbicara, misalnya `ctrl+space` atau `f9`; ucapan saat itu tidak memerlukan frasa pemanggil |

### Menjalankan model bahasa secara lokal

Isi `POWER_SERVER` dengan perintah `llama-server` seperti contoh di `.env.example`, lalu arahkan `POWER_API_BASE` ke port-nya. Power menjalankan server itu, menghentikannya selama tidur untuk membebaskan memori, dan menutupnya saat keluar. Untuk membaca layar, diperlukan file `--mmproj` dari model tersebut. Konfigurasi ini telah diuji dengan Qwen3.5 4B (Q4_K_M) pada GPU 6 GB.

## Penggunaan

Perintah di bawah ini menganggap `target\release` sudah ada di `PATH`. Bila belum, ganti `power` dengan `cargo run --release --`.

| Perintah | Keterangan |
|---|---|
| `power run` | Mendengarkan lewat mikrofon |
| `power run --asleep` | Berjalan tersembunyi dan menunggu frasa pemanggil |
| `power stop` | Menghentikan asisten yang sedang berjalan |
| `power setup` | Mengunduh berkas suara yang belum ada |
| `power status` | Menampilkan apa yang terpasang, berjalan, atau belum ada |
| `power settings` | Membuka halaman setelan |
| `power phone pair` / `off` | Menampilkan kode untuk menyambungkan HP, atau mencabutnya |
| `power autostart on` / `off` | Mengaktifkan atau mematikan mulai otomatis. Tanpa kata tambahan, menampilkan statusnya |
| `power chat` | Mengetik permintaan |
| `power ask <request>` | Mengirim satu permintaan |
| `power hear <file.wav>` | Memperlakukan rekaman sebagai mikrofon (PCM 16-bit) |
| `power say <text>` | Mengucapkan satu kalimat, untuk memeriksa suara |

Ucapkan "hey Power", "hello Power", atau "Peter", lalu permintaan Anda. Selama 30 detik setelah jawaban, Anda dapat melanjutkan tanpa frasa pemanggil. Untuk menyela jawaban, ucapkan "stop" atau "hey Power". "Go to sleep" menyembunyikan Power sampai dipanggil lagi.

Di halaman setelan, Anda dapat mengubah ukuran, warna, teks jawaban, bahasa label, dan mulai otomatis Power.

## Aplikasi HP

Aplikasi Android di `phone/` (Android 10 atau yang lebih baru) menjadikan HP Anda mikrofon Power dan, bila diinginkan, pengeras suaranya. Semua proses tetap berjalan di PC.

1. Pasang APK dari [rilis](https://github.com/Ridzz05/POWER/releases) terbaru.
2. Di PC, izinkan Power di firewall Windows, lalu ucapkan "buka QR".
3. Pindai kode itu di aplikasi, lalu berbicaralah dengan Power seperti di depan PC.

Siapa pun yang memiliki kode itu dapat berbicara dengan PC Anda, jadi jangan membagikannya.

## Cara kerja

```mermaid
flowchart TD
    mic["Mikrofon atau aplikasi HP"] -->|"ucapan"| whisper["whisper.cpp: ucapan menjadi teks"]
    whisper -->|"frasa pemanggil, tombol yang ditahan, atau lanjutan"| rules["Aturan untuk perintah sederhana"]
    rules -->|"dikenali"| tools["Alat"]
    rules -->|"jawaban pasti, misalnya hitungan"| voice["Suara, teks, dan hologram"]
    rules -->|"selebihnya"| model["Model bahasa, di PC ini atau di penyedia"]
    model -->|"panggilan alat"| tools
    tools -->|"hasil"| model
    tools -->|"langsung, atau setelah Anda menjawab ya bila berisiko"| windows["Windows: aplikasi, file, layar, mouse, keyboard"]
    model -->|"jawaban"| voice
```

1. **Mendengarkan.** Power memisahkan suara menjadi ujaran dan menutup satu ujaran setelah hening selama 0,6 detik.
2. **Mengenali.** whisper.cpp mengubah ujaran menjadi teks dan mengenali bahasanya. Tanpa frasa pemanggil, dan di luar 30 detik setelah jawaban, Power mengabaikan apa yang didengarnya.
3. **Memutuskan.** Perintah sederhana langsung dijalankan oleh aturan di dalam program. Selebihnya diteruskan ke model bahasa, yang dapat memanggil beberapa alat berturut-turut sebelum menjawab.
4. **Bertindak.** Alat bekerja melalui Windows sendiri. Sebelum tindakan yang berisiko, Power bertanya dan menunggu jawaban "ya".
5. **Menjawab.** Jawaban mulai diucapkan selagi masih disusun, dan hologram menampilkannya sebagai teks.

README bahasa Inggris memuat [komponen Windows dan port lokal](../../README.md#how-it-works).

## Keamanan dan privasi

Aplikasi terpasang, folder, dan halaman web dibuka tanpa konfirmasi. Power meminta jawaban "ya" sebelum:

- menjalankan perintah;
- membuka pintasan di desktop, terminal, atau file yang dapat dijalankan;
- mengetik di terminal;
- menekan Enter atau menempelkan teks di terminal, atau di jendela Claude atau Tern;
- menekan Enter di tempat lain selain bilah alamat atau kotak pencarian, kecuali Anda yang memintanya, karena dapat mengirim pesan;
- mengeklik sesuatu yang mengirim, menghapus, atau membelanjakan uang;
- mengosongkan salah satu daftar Anda.

Mode bypass, yang diaktifkan dan dimatikan lewat suara, melewati semua pertanyaan ini. Mode ini selalu mati saat Power dijalankan.

Tangkapan layar dan memori dikirim ke model bahasa yang Anda atur. Bila modelnya dari penyedia, data tersebut keluar dari PC Anda. Judul lagu dikirim ke YouTube, nama kota ke Open-Meteo, dan pertanyaan untuk web ke Google, atau ke Tavily bila kuncinya diisi. Mata uang yang dikonversi dikirim ke Frankfurter, dan judul berita diambil dari Antara atau BBC News. Ucapan dikenali di PC ini, kecuali Anda mengatur `POWER_STT=groq`: suara yang ditangkap mikrofon lalu dikirim ke Groq.

| File | Isi |
|---|---|
| `memory.md` | Fakta tetap tentang Anda, satu per baris, paling banyak 2500 karakter. Barisnya bebas diubah atau dihapus. Versi sebelumnya ada di `memory.md.bak`. |
| `conversations/<date>.md` | Percakapan dan tindakan setiap hari |
| `lists.md` | Daftar dan catatan Anda; bebas diubah |
| `reminders.json` | Pengingat dan pewaktu yang belum jatuh tempo |
| `power.log` | Percakapan dan tindakan, lengkap dengan waktu proses dan kesalahan. Bila melebihi 1 MB, hanya separuh terbaru yang disimpan |

Semuanya berupa teks biasa di folder proyek dan tidak disertakan ke Git, begitu pula `.env`. Ucapan yang tidak ditujukan kepada Power tidak dicatat di sana. Pengecualiannya adalah `POWER_LOG_IGNORED`, bila Anda mengaturnya.

## Pemecahan masalah

| Masalah | Yang dapat dicoba |
|---|---|
| Power tidak mau berjalan, atau ada yang kurang | Jalankan `power status`: baris bertanda `!` menjelaskan apa yang perlu diperbaiki |
| Power salah mendengar perintah pendek | Pakai model Whisper yang lebih besar dari bagian [Instalasi](#instalasi), dan periksa `POWER_MIC` |
| Memori GPU habis, atau jawaban menjadi lambat | Hapus `ggml-large-v3-q5_0.bin` agar Power memakai model yang lebih kecil |
| Power tidak membuka apa pun, atau membuka yang salah | Periksa di `power.log` apa yang didengar dan dilakukannya |
| HP tidak tersambung | Izinkan Power di firewall Windows, juga untuk jaringan publik bila jaringan Anda termasuk jenis itu, dan pastikan keduanya berada di jaringan yang sama |
| Power yang baru di-build masih berperilaku seperti versi lama | Jalankan `power stop`, lalu `power autostart on`, untuk memperbarui salinan yang terpasang |

Bila belum berhasil, buat [issue](https://github.com/Ridzz05/POWER/issues) yang memuat langkah-langkahnya dan baris terkait dari `power.log`. Hapus data pribadi terlebih dahulu.

## Pengembangan dan kontribusi

Lihat [Development](../../README.md#development) dan [Contributing](../../README.md#contributing) di README bahasa Inggris. Koreksi untuk terjemahan ini kami terima dengan senang hati.

## Tim

M. Rizki Algipari, Muhammad Ilham Fajri, Yonathan Rinfi

## Lisensi

[Apache License 2.0 dengan Commons Clause](../../LICENSE): silakan dipakai, dipelajari, diubah, dan dibagikan, di rumah maupun di tempat kerja, tetapi jangan menjualnya, atau menjual layanan yang nilainya terutama berasal dari perangkat lunak ini. Sertakan [NOTICE](../../NOTICE) dan lisensinya di setiap salinan, dengan nama apa pun. Perangkat lunak ini bersifat source-available, bukan open source menurut definisi OSI.

Ringkasan ini hanya untuk informasi; yang mengikat adalah teks bahasa Inggris di `LICENSE`. whisper.cpp, llama.cpp, sherpa-onnx, model, suara, dan pustaka Rust memiliki lisensi masing-masing.
