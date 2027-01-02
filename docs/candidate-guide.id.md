# Panduan peserta

[English](candidate-guide.md)

Cara Anda mengerjakan ujian di Provatia dan melihat hasil Anda: Anda memerlukan kode di kartu login dan sebuah browser. Bagian terakhir untuk siapa pun yang memeriksa laporan skor. Staf punya [panduan sendiri](staff-guide.id.md).

```mermaid
flowchart LR
  code["Masukkan kode<br/>di kartu login"] --> wait["Tunggu<br/>diterima pengawas"]
  wait --> start["Uji perangkat,<br/>lalu tekan Mulai ujian"]
  start --> answer["Jawab<br/>soal-soalnya"]
  answer --> finish["Akhiri<br/>ujian"]
  finish -. "setelah dirilis" .-> result["Hasil Anda<br/>dengan kode yang sama"]
```

Nama yang dicetak tebal adalah tombol, isian, atau judul, persis seperti di layar Anda. "…" adalah bagian yang diisi layar, misalnya nama Anda atau angka. Halamannya memakai bahasa yang diminta kebutuhan khusus Anda, atau bahasa browser Anda, yaitu bahasa Indonesia atau Inggris. Gantilah lewat **Bahasa** di atas tiap halaman selain halaman soal.

| Tugas | Bagian |
|---|---|
| Bersiap | [Sebelum hari ujian](#sebelum-hari-ujian) |
| Memasukkan kode | [Masuk](#masuk) |
| Menunggu, lalu mulai | [Mulai](#mulai) |
| Menguji suara dan mikrofon, bila diminta | [Uji perangkat](#uji-perangkat) |
| Berpindah soal, menandai, menyorot, dan melihat waktu | [Menjawab](#menjawab) |
| Mengakhiri ujian, dan mempertahankan atau membatalkan hasil | [Mengakhiri](#mengakhiri) |
| Melihat hasil, jawaban, dan laporan skor Anda | [Hasil Anda](#hasil-anda) |
| Memeriksa laporan skor seseorang | [Memeriksa laporan skor](#memeriksa-laporan-skor) |
| Membaca pesan, dan tahu yang harus dilakukan | [Bila ada masalah](#bila-ada-masalah) |

## Sebelum hari ujian

Kartu login Anda memuat nama dan nomor Anda, ujian dan waktunya, ruang Anda, kode Anda, alamat untuk memasukkannya, dan kode QR.

- Simpan kode itu untuk Anda sendiri. Siapa pun yang tahu kode itu bisa masuk sebagai Anda. Bila kode Anda dilihat orang lain, beri tahu pengawas: ia memberi Anda kode baru.
- Bawa headset bila ujiannya memutar suara.
- Di perangkat sendiri, pakai Chrome atau Edge 135, Firefox 136, Safari 16.4, atau versi yang lebih baru. iPhone atau iPad memerlukan iOS 16.4 atau yang lebih baru. Buka alamatnya di perangkat itu sebelum hari ujian: halamannya harus meminta kode Anda.

## Masuk

1. Buka alamat di kartu login, atau pindai kode QR-nya, yang mengisikan kodenya.
2. Ketik kodenya di **Kode di kartu login Anda**: 12 huruf dan angka. Begitu kodenya lengkap, Anda langsung masuk.

Memuat ulang halaman tidak mengubah tempat Anda. Tab atau browser baru meminta kodenya lagi.

## Mulai

1. "Tunggu sampai diterima, …." menampilkan nama, nomor, dan ujian Anda, serta siapa penyelenggaranya. Periksa. Bila itu bukan Anda, jangan tekan apa pun, dan beri tahu pengawas.
2. Tunggu. Waktu Anda belum berjalan. Saat pengawas menerima Anda, halamannya berganti sendiri: "Anda boleh mulai, …."
3. Bila halaman meminta **Token**, ketik token yang diumumkan pengawas di ruangan.
4. Bila diminta, lakukan [uji perangkat](#uji-perangkat).
5. Baca yang ditulis halamannya: waktu Anda, jumlah soal, batas lulus tiap skor, di mana jawaban salah bisa mengurangi poin, sampai kapan Anda boleh mulai, dan, bila ada, kapan semua berhenti. Setiap jam disertai zona waktunya, misalnya WIB, yaitu zona waktu perangkat Anda.
6. Tekan **Mulai ujian**. Waktu yang tertulis di halamannya berjalan sejak itu, kecuali tertulis bahwa setiap bagian menurut jam.

Bila ujiannya menerima Anda hanya dengan kode, Anda langsung ke langkah 3, dan beri tahu pemberi kode bila ada masalah.

### Uji perangkat

**Uji perangkat: suara**, atau **Uji perangkat: suara dan mikrofon**, muncul sebelum **Mulai ujian**.

1. Pasang headset, atau besarkan pengeras suara. Tekan **Putar suara**.
2. "Apakah Anda mendengar suaranya?" Tekan **Ya, terdengar**, atau **Tidak**.
3. Bila mikrofon diuji, tekan **Rekam**, bicaralah setelah nada pendek, lalu tekan **Berhenti**. Izinkan mikrofon saat browser meminta. Rekaman Anda diputar kembali, dan tetap di perangkat Anda.
4. "Apakah Anda mendengar suara Anda?" Tekan **Ya, terdengar**, atau **Tidak**.

Bila berhasil, **Mulai ujian** muncul. Bila tidak, halaman menyebut yang perlu diperiksa, dan meminta Anda memberi tahu pengawas. Tekan **Uji lagi**, atau **Lanjutkan tanpa uji perangkat**.

## Menjawab

```mermaid
flowchart TB
  top["Atas: yang tersimpan, Sisa waktu, Sembunyikan waktu"]
  middle["Soal, dengan Tandai, dan Alat bantu seperti Sorot"]
  foot["Bawah: Kembali, nomor soal, Lanjut"]
  top --- middle --- foot
```

| Untuk | Lakukan |
|---|---|
| Memastikan jawaban tersimpan | Lihat bagian atas: **Menyimpan**, lalu **Tersimpan**. **Di perangkat ini** berarti jawabannya disimpan di sini sampai jaringan kembali. **Tidak tersimpan** berarti jawab sekali lagi |
| Berpindah soal | Tekan **Lanjut** atau **Kembali** |
| Melihat semua soal | Tekan nomor soal. **Daftar soal** menampilkan tiap soal sudah dijawab, belum dijawab, atau ditandai. Pilih satu untuk membukanya |
| Mengetik jawaban | Ketik yang diminta soal saja, tanpa tambahan di belakangnya seperti satuan atau koma |
| Menandai soal untuk dilihat lagi | Tekan **Tandai**. Tandanya tersimpan di perangkat ini |
| Menyembunyikan waktu | Tekan **Sembunyikan waktu**. Waktu tampil lagi sendiri saat tinggal beberapa menit |
| Menyorot kata | Blok kata-katanya, lalu tekan **Sorot**. Dengan papan ketik, tekan itu dulu, lalu pilih kata-katanya dengan tombol panah dan Enter. Tekan sorotan untuk menambah **Catatan**, bila catatan disediakan, atau untuk **Hapus sorotan**. Sorotan dan catatan tersimpan di perangkat ini |
| Bekerja dengan papan ketik saja | Berpindah dengan Tab, di Safari di Mac dengan Option dan Tab. Di dalam daftar, sederet opsi, atau sederet alat, berpindah dengan tombol panah. Tekan Enter untuk memilih. Untuk mengisi bagian kosong dengan sebuah kata tanpa menyeretnya, tekan Enter pada katanya, lalu pada bagian kosongnya |
| Mendengar rekaman yang tidak mulai sendiri | Tekan **Putar** di sampingnya. Waktu soal tetap berjalan |
| Mencegah rekaman mulai saat pembaca layar Anda berbicara | Sebelum ujian, minta penyelenggara mencatat bahwa Anda memakai pembaca layar. Setiap rekaman lalu menunggu sampai Anda menekan **Putar**. Bila halamannya menyediakan **Putar rekaman sendiri**, menyalakannya berlaku sama mulai soal berikutnya. Sebelum menjawab lisan, persiapan yang singkat lalu menunggu sampai Anda menekan **Mulai persiapan**, supaya pembaca layar selesai membaca. Yang diberitahukan selagi rekaman diputar, seperti sisa waktu, dibacakan pembaca layar Anda sesudahnya |
| Menjawab lisan | Halamannya menyebut berapa lama Anda boleh bersiap, lalu berbicara. Bicaralah setelah terdengar nada pendek dan muncul "Merekam. Bicaralah sekarang": pembaca layar tidak membacakannya, supaya suaranya tidak masuk ke jawaban Anda. Anda menjawab sekali saja. Hanya bila jawaban Anda terpotong oleh jeda atau mikrofon yang terputus, **Jawab lagi** memberi Anda kesempatan menjawab dari awal |
| Menjawab lisan saat halaman menyebut "Belum ada suara yang terdengar" | Bicaralah lebih keras, atau periksa apakah mikrofon tersambung dan menyala. Perekaman tetap berjalan |
| Mengecek jawaban, bila disediakan | Tekan **Cek jawaban saya** di bawah soal, lalu baca pembahasannya. "Sisa kesempatan: …" menyebut berapa kali Anda masih boleh mengubah jawaban dan mengeceknya lagi. Jawaban yang tidak Anda cek tetap dihitung |
| Beristirahat, bila Anda boleh | Tekan **Istirahat**. Soalnya ditutup, waktu Anda berhenti, dan halamannya menampilkan sisa waktu istirahat. Tekan **Lanjutkan tes** saat Anda kembali. Setelah waktu istirahat habis, waktu tes berjalan lagi sendiri. Istirahat mengakhiri rekaman yang sedang berjalan |
| Memakai teks lebih besar atau warna lain, bila disediakan | Tekan **Tampilan**, lalu pilih **Ukuran** dan **Warna**. Soalnya langsung berubah. **Standar** dan ukuran 100% mengembalikannya seperti semula. Pilihan Anda tersimpan di perangkat ini |

Di sebagian ujian Anda tidak bisa kembali. Soal pertama menyebutnya: "Setelah lanjut dari sebuah soal, Anda tidak bisa kembali ke soal itu." **Lanjut** pada soal yang belum dijawab bertanya sekali lagi, dengan **Lanjut tanpa menjawab**.

Bila jaringan terputus, teruskan menjawab. Jawaban Anda disimpan di perangkat ini dan dikirim begitu jaringan kembali. Jangan tutup halamannya, juga saat halamannya menulis bahwa menurut jamnya waktu habis: bila layanan ujiannya yang terputus, waktu itu dikembalikan begitu layanannya menjawab, dan halamannya menampilkannya.

Bila pengawas menjeda ujian, waktu Anda berhenti: "Sedang dijeda. Jawaban Anda aman, dan Anda bisa melanjutkan di sini begitu jeda selesai." Selama tertulis "Perubahan terakhir Anda belum tersimpan.", biarkan halamannya terbuka dan jangan pindah ke komputer lain. Waktu penutupan tes untuk semua peserta tidak ikut berhenti. Bila ada, halamannya menulis: "Tes ditutup untuk semua peserta 10 menit lagi." Tanyakan kepada pengawas bila jedanya belum juga selesai.

Bila Anda diberi tambahan waktu, atau waktu semua berhenti diubah, halamannya menulis "Waktu Anda bertambah." atau "Waktu Anda berkurang.", dan berapa sisanya.

Bila komputer Anda rusak, pindah ke komputer lain dan masukkan kode Anda di sana. Segera beri tahu pengawas: waktu Anda terus berjalan kecuali pengawas menjedanya. Pengawas menerima Anda lagi, dan Anda melanjutkan dari tempat Anda berhenti, dengan semua jawaban yang sudah tersimpan.

## Mengakhiri

1. Setelah soal terakhir, tekan **Periksa**. Halamannya mencantumkan soal yang belum dijawab atau ditandai. **Buka** menuju satu soal; **Kembali ke soal** kembali.
2. Tekan **Akhiri ujian**. Setelah diakhiri, jawaban tidak bisa diubah lagi.
3. "Selesai. Semua jawaban Anda tersimpan." Halamannya menampilkan hasil Anda, atau menulis kapan dan bagaimana Anda mengetahuinya, dan apakah masih ada kesempatan. Setelah itu tutup halamannya.

Bila Anda tidak bisa kembali, **Akhiri ujian** muncul setelah soal terakhir. Bila ujiannya menunggu semua soal dijawab, ujian belum bisa diakhiri sebelum semuanya dijawab. Ujian berakhir sendiri saat waktu habis. Bila tidak ada batas waktu dan Anda tidak tahu jawabannya, berikan yang menurut Anda paling tepat.

Saat waktu habis, Anda tidak perlu menekan apa pun: "Waktu Anda habis." Semua jawaban yang tersimpan sebelumnya tetap ada. Di Safe Exam Browser, tekan **Keluar dari Safe Exam Browser** di akhir.

Pada sebagian tes, jawaban Anda menentukan soal berikutnya. Selama tertulis "Soal berikutnya sedang dipilih", jangan tutup halamannya: "Waktu tes Anda tidak berkurang." Bila lebih lama dari biasanya, beri tahu pemberi tes. Bila pemilihan soalnya gagal seterusnya, halamannya menulis bahwa ujian Anda, atau sebagiannya, berakhir lebih awal karena gangguan: tanyakan kelanjutannya kepada pemberi kode Anda.

### Mempertahankan atau membatalkan hasil

Sebagian ujian menampilkan hasil Anda begitu Anda selesai, dan membiarkan Anda memilih.

| Pilihan | Akibatnya |
|---|---|
| **Pertahankan hasil** | Hasilnya tetap, dan dirilis untuk Anda |
| **Batalkan hasil**, lalu **Ya, batalkan hasil** | Hasilnya tidak dirilis dan tidak diberi peringkat. **Kembali** membiarkannya belum dipilih |

Anda bisa memilih sampai ujian ditutup, yang waktunya tertulis di halaman itu. Bila Anda tidak memilih, hasilnya dipertahankan. Bila halamannya tertutup lebih dulu, masukkan kode yang sama lagi. Selama skor ujian dihitung ulang, halaman menyebutnya, dan menawarkan pilihannya setelah skor Anda ada. Bila skor Anda berubah setelah Anda membacanya, atau dihitung ulang saat Anda memilih, halaman menyebutkan bahwa pilihan Anda tidak disimpan, dan menampilkan skor itu untuk dipilih lagi.

Hasil yang dibatalkan tetap batal, dengan satu pengecualian: bila skor kelak dihitung ulang dan skor Anda berubah, kode yang sama menampilkannya, dan Anda masih bisa mempertahankannya, sampai skor Anda berubah lagi.

## Hasil Anda

Masukkan kode yang sama lagi setelah hasil Anda dirilis. Sebelum itu: "Hasilnya belum dirilis. Masukkan kode yang sama lagi nanti." Bila hasil tidak ditampilkan di sini, pemberi kode memberitahukannya kepada Anda.

**Hasil Anda** menampilkan skor Anda sebagai "… dari …", dan, bila ujiannya menampilkannya, "Peringkat … dari …". Sebelum ujian ditutup ini peringkat sejauh ini, yang bisa baru muncul setelah setengah menit. Setelah ujian ditutup pun ini masih peringkat sejauh ini sampai hasil peserta lain masuk semua: halaman menyebut berapa hasil yang masih ditunggu, dan belum menyebut batas peringkat. Peringkat final masih bisa berubah bila sebuah skor dikoreksi, atau ada peserta yang dikeluarkan atau dimasukkan kembali. Halaman lalu menyebut kapan posisi Anda, atau apakah Anda masuk dalam batasnya, berubah. Bila Anda boleh mengerjakannya beberapa kali, halaman menyebut kesempatan pertama atau terakhir tiap orang yang menentukan peringkat, dan berapa kali lagi Anda bisa mengerjakannya. Bila sebagian jawaban masih menunggu penilai, atau ada skor yang menyusul, halaman menyebut bahwa hasil ini bisa berubah. Selama skor ujian dihitung ulang, halaman menyebutnya, dan kode yang sama menampilkan skor Anda nanti. Bila ujiannya menampilkannya, **Komentar penilai** menyebut alasan penilai memberi skor itu; bila dua penilai memberikannya bersama, Anda membaca keduanya. Bila Anda masih punya kesempatan, halaman dengan **Mulai ujian** menampilkan hasil sebelumnya, beserta jawaban dan laporannya.

| Tulisannya | Artinya |
|---|---|
| Skor "… dari …", atau "… pada skala … sampai …" | Skor Anda, dan yang paling tinggi; atau juga yang paling rendah, bila itu bukan 0 |
| "(batas lulus …)" di belakang skor | Skor terendah yang lulus. Untuk lulus, Anda harus mencapainya di setiap skor yang punya batas |
| "di antara 25 peserta" setelah skor, misalnya "612,4 di antara 25 peserta" | Seberapa jauh Anda di atas atau di bawah para peserta itu: di tryout, 500 adalah titik tengahnya. Skor ini bergantung pada siapa saja yang ikut, jadi tidak bisa dibandingkan dengan ujian lain, dan di antara sedikit peserta tidak banyak berarti: satu jawaban benar lagi bisa mengubahnya jauh |
| "Tidak ada skor" | Skor dari jawaban Anda tidak bisa dihitung. Tanyakan kelanjutannya kepada pemberi kode Anda |
| "Lulus", dengan Ya atau Tidak | Apakah skor Anda cukup untuk lulus, secara keseluruhan dan di tiap bagian yang meminta skor sendiri |
| "Anda masuk dalam batas peringkat", atau "di luar" | Apakah peringkat Anda termasuk yang diterima oleh aturan di sampingnya. Sebagian aturan hanya menghitung yang lulus: bila Anda tidak lulus, halaman menyebutnya |
| "Skor: … dari …", di atas jawaban Anda | Poin Anda untuk soal ini, dan poin tertingginya. Skor seluruh ujian dari 100 adalah bagian Anda dari semua poin: 26 dari 35 poin menjadi 74,29. Ada tes yang memberi soal tertentu bobot lebih, atau menghitung skornya dengan cara lain; tanyakan kepada pemberi kode Anda |
| "Soal ini dianulir: semua peserta mendapat poinnya.", di atas jawaban Anda | Soal itu ternyata bermasalah. Anda mendapat seluruh poinnya, apa pun jawaban Anda, dan tidak ada jawaban yang ditampilkan sebagai jawaban benar. Begitu juga semua peserta lain: peringkat atau skor yang membandingkan Anda dengan mereka bisa turun karenanya, juga bila jawaban Anda benar |

Tes lain yang sejenis akan memberi Anda skor yang sedikit lebih tinggi atau lebih rendah. Bagi orang di tengah, kemampuannya biasanya terpaut sejauh ini dari skornya:

| Banyak soal | Skor dengan 1 poin per soal | Skor dengan nilai tengah 500 |
|---|---|---|
| 20 | 2 poin | 40 sampai 65 poin |
| 40 | 3 poin | 30 sampai 50 poin |
| 60 | 4 poin | 25 sampai 45 poin |

Bagi satu dari tiga orang jaraknya lebih besar, dan pada skala kedua juga bila skornya jauh dari 500. Soal yang sering benar karena ditebak, atau yang kurang membedakan siapa yang mampu, membuat jaraknya mendekati angka yang besar. Bila tiap soal bernilai 5 poin, angka pertama menjadi 5 kali lipat. Kebetulan menggeser skor kedua peserta, sehingga dua orang yang sama mampunya bisa terpaut sampai tiga kali jarak ini.

| Untuk | Tekan |
|---|---|
| Melihat tiap soal dengan jawaban Anda | **Lihat jawaban saya**, atau **Lihat jawaban dan pembahasan**, lalu **Kembali ke hasil** |
| Mendapat laporan skor, PDF untuk dicetak atau dikirim | **Unduh laporan skor**. Di komputer ujian mungkin tertulis agar Anda mengunduhnya di browser sendiri |
| Melihat papan skor | **Buka papan skor**. Papan ini menampilkan nomor ujian dan skor Anda, tidak pernah nama Anda |

"Hasil ini dikoreksi pada …" berarti ada skor atau batas lulus yang berubah setelah Anda pertama kali bisa membacanya. Tanyakan alasannya kepada pemberi kode Anda.

Bila ujiannya menerbitkan laporan skor, laporan Anda terbit setelah hasil Anda final. Bila halamannya mengatakan bahwa laporan itu menggantikan yang sebelumnya, unduhlah lagi: laporan sebelumnya tidak berlaku lagi. Ujian yang dihentikan tidak mendapat laporan skor. Orang lain bisa memeriksa laporan Anda di halamannya selama organisasi menyimpan ujian dan data Anda. Bila Anda akan memerlukannya bertahun-tahun, tanyakan kepada organisasi berapa lama.

## Memeriksa laporan skor

Untuk siapa pun yang diberi laporan skor, misalnya sekolah atau pemberi kerja.

1. Pindai kode QR laporan itu, atau buka alamat yang tercetak di sampingnya sebagai "Halaman laporan". Atau buka halaman **Periksa laporan skor** milik organisasi penerbitnya, lalu ketik **Nomor laporan**: 16 huruf dan angka. Tekan **Periksa**.
2. "Laporan ini berlaku, dan memuat yang berikut." Cocokkan nama, skor, dan nomornya dengan kertasnya: kertas yang memakai nomor laporan lain berbeda isinya dengan halaman itu. Dua orang bisa bernama sama: halaman itu tidak membenarkan "Nomor pendaftaran" di kertas, jadi mintalah bukti identitas. Skor yang berubah bisa baru tampak di sini setelah satu menit.

"Laporan ini ditarik pada …" berarti laporan itu tidak berlaku lagi. Bila halamannya menyebutkan bahwa laporan yang lebih baru telah menggantikannya, mintalah nomornya. "Tidak ada laporan dengan nomor ini." bisa berarti dua hal. Mungkin nomornya salah ketik, jadi cocokkan dengan kertasnya. Mungkin juga organisasinya tidak lagi menyimpan ujian atau data peserta itu, dan laporannya tetap asli. Tanyakan kepada organisasi yang tercetak di samping "Diterbitkan oleh".

Laporan seperti itu masih bisa diperiksa lewat kode QR-nya, yang memuat isi laporan dan ditandatangani organisasi. Pindai kodenya, jangan ketik nomornya:

| Halaman berkata | Artinya |
|---|---|
| "… organisasi di bawah ini pernah menandatanganinya, dengan isi berikut" | Cocokkan isinya dengan kertasnya. Bila sama, organisasi itu memang menerbitkan laporan ini. Hanya organisasi itu yang tahu apakah laporannya ditarik kemudian. Organisasi yang sudah berganti nama tertulis di sana dengan nama barunya |
| "… isi kode QR-nya tidak ditandatangani oleh …" | Kodenya diubah atau dibuat-buat. Jangan percayai kertasnya |
| "… kode itu tidak menunjukkan bahwa laporannya asli ataupun palsu" | Organisasi itu sudah mencabut kunci yang menandatangani laporan ini, atau tidak pernah memilikinya. Tanyakan kepadanya |

Untuk ini diperlukan Chrome atau Edge 137, Firefox 136, Safari 17, atau versi yang lebih baru. Versi yang lebih lama hanya mengatakan bahwa tidak ada laporan dengan nomor itu.

## Bila ada masalah

| Halaman berkata | Lakukan |
|---|---|
| "Kodenya terdiri dari 12 huruf dan angka. Kurang … lagi." | Ketik sisa kodenya |
| "Kode ini tidak dikenal. Periksa lagi, atau tanya pemberi kode ini." | Cocokkan tiap huruf dan angka dengan kartu login |
| "Giliran Anda mulai …. Masukkan kodenya lagi saat itu." | Kembali pada waktu itu |
| "Kode ini tidak dipakai lagi, karena Anda dipindahkan ke ujian lain. … Giliran Anda mulai …:" | Minta kode barunya kepada pemberi kode, lalu masukkan saat ujian yang disebut di situ dibuka |
| "Anda tidak lagi terdaftar di ujian ini. Jika Anda tidak tahu alasannya, tanya pemberi kode Anda." | Tanyakan. Bila Anda dimasukkan lagi, kode yang sama berlaku lagi, dan menampilkan hasil Anda seperti semula |
| "Anda sudah mengerjakan ujian ini, dan jawaban Anda tersimpan." | Tidak perlu apa-apa: Anda sudah selesai. Kode yang sama menampilkan hasil Anda setelah dirilis |
| "Ujian Anda dihentikan, dan jawaban Anda tersimpan. Anda tidak punya kesempatan lagi." | Tanyakan alasannya kepada pemberi kode. Bila keliru, Anda diberi ujian lain, dengan kode baru |
| "Ujian ini dikerjakan di Safe Exam Browser." | Tekan **Buka Safe Exam Browser**, lalu masukkan kode Anda di sana |
| "Safe Exam Browser ini tidak dibuka untuk ujian ini. Beri tahu pemberi kode Anda." | Beri tahu pemberi kode itu, agar Safe Exam Browser dibuka untuk ujian Anda |
| "Ujian ini tidak menerima versi Safe Exam Browser ini. Beri tahu pemberi kode Anda." | Beri tahu pemberi kode itu. Anda mengerjakannya di komputer lain, atau diberi tahu kapan menekan **Coba lagi** |
| "Kode yang dimasukkan di sini berlaku paling lama 12 jam. Masukkan lagi untuk melanjutkan. Jika kode Anda tidak dikenal lagi, tanya pemberi kode Anda." | Masukkan kodenya lagi. Ujian yang Anda tinggalkan berlanjut dari tempat terakhir, dan waktunya terus berjalan. Bila halaman lalu berkata bahwa kode itu tidak dikenal, tanya pemberi kode |
| **Anda tidak diterima masuk** | Tanya pemberi kode. **Masukkan kode lagi** mencoba sekali lagi |
| **Anda tidak lagi menunggu di sini** | Kode Anda sudah diganti, atau dimasukkan di tempat lain. Bila Anda punya kode baru, tekan **Masukkan kode lagi**. Bila bukan Anda yang memasukkannya, beri tahu pemberi kode |
| **… sedang memakai halaman ini** | Anda membuka kode di tab yang sedang dipakai dengan kode lain. Bila nama itu nama Anda, tekan **Lanjutkan sebagai …**. Bila bukan, tutup tabnya, lalu buka lagi kode Anda |
| **Ujian Anda berlanjut di tempat lain** | Kode Anda sudah diganti, atau dimasukkan di tempat lain. Bila Anda punya kode baru, tekan **Masukkan kode lagi**. Bila bukan Anda yang memasukkannya, segera beri tahu pemberi kode |
| "Token belum dirilis. Tunggu sampai pengawas mengumumkannya." | Tunggu pengumumannya |
| "Token ini bukan yang diumumkan. Periksa lagi, atau tanya pengawas." | Ketik tokennya lagi: mungkin sudah berganti |
| **Mohon tunggu, ….** | Ujian sedang dijeda. Biarkan halamannya terbuka: saat ujian dilanjutkan, tertulis **Anda boleh mulai, ….** Setelah itu tekan **Mulai ujian** |
| "Ujian belum bisa dimulai. …" | Beri tahu pengawas, atau pemberi kode, lalu tekan **Mulai ujian** lagi |
| **Layanan dihentikan sementara** | Tanyakan kepada pemberi kode apa yang harus dilakukan. Semua jawaban yang sudah tersimpan tetap ada |
| "Belum ada yang mengerjakannya dengan kode ini, jadi tidak ada hasilnya. …" | Tanyakan kepada pemberi kode apa yang bisa dilakukan sekarang |
| **Ujian ini sudah tidak dibuka** | Bila Anda sudah mengerjakannya, jawaban Anda tersimpan. Bila belum, hubungi pemberi kode |
| **Ujian Anda dihentikan.** | Tanyakan alasannya kepada pemberi kode |
| "Jika halaman ini tidak terbuka, muat ulang. …" | Muat ulang halamannya. Bila pesannya muncul lagi, perbarui browser Anda, atau pakai perangkat lain |
| Halaman tidak termuat, atau "Coba lagi sebentar lagi. Jika tetap begitu, periksa jaringan Anda." | Tunggu sebentar: halaman ujian Anda berlanjut sendiri begitu bisa. Jika tidak, tekan **Coba lagi**, dan periksa jaringan. Semua jawaban yang sudah tersimpan tetap ada |
