# Panduan staf

[English](staff-guide.md)

Cara staf menyelenggarakan ujian di antarmuka staf, dari masuk pertama kali sampai hasil dirilis. Peserta punya [panduan sendiri](candidate-guide.id.md), dan operator yang memasang platform asesmen punya [panduannya](platform.md), dalam bahasa Inggris.

```mermaid
flowchart LR
  bank["Soal<br/>penyusun soal menulis<br/>atau mengimpor,<br/>dan menyusun tes"] --> draft["Belum terbit<br/>tambahkan peserta,<br/>lalu terbitkan"]
  draft --> published["Sudah terbit<br/>bagikan<br/>kode akses"]
  published --> open["Dibuka<br/>terima peserta,<br/>rilis token"]
  open --> closed["Ditutup<br/>nilai jawaban,<br/>tandatangani berita acara"]
  closed --> released["Dirilis<br/>peserta melihat<br/>hasilnya"]
```

Nama yang dicetak tebal adalah tombol, isian, atau judul, persis seperti di layar. "…" adalah bagian yang diisi layar, misalnya angka atau nama. Semua waktu memakai zona waktu browser Anda, yang disebut di kaki setiap layar: "Semua waktu dalam …".

## Peran

Administrator memberi setiap anggota staf satu peran atau lebih di **Tugasnya**:

| Peran | Keterangannya di layar | Halaman pertama |
|---|---|---|
| **Administrator** | Semua yang dikerjakan orang lain, mengoreksi skor, dan pengaturan ini. | **Ujian** |
| **Penyusun soal** | Menulis, mengimpor, dan mencoba soal, dan menyusun tes. | **Soal** |
| **Pengawas** | Mendaftarkan peserta, menyiapkan ujian, dan mengawasinya. | **Ujian** |
| **Koordinator** | Melakukan yang dilakukan pengawas, dan merilis token yang diumumkan pengawas. | **Ujian** |
| **Penilai** | Menilai jawaban, tanpa tahu milik siapa. | **Penilaian**, yaitu ujian yang punya jawaban untuk dinilai atau nilai untuk diubah |
| **Hasil** | Membaca hasil dan nilainya, merilisnya, mengeluarkan peserta setelah ujian ditutup, dan menyatakan peserta tidak melanggar, tanpa mengubah skor. | **Ujian** |

Anggota staf hanya melihat bagian yang diberikan perannya: **Ujian**, **Soal**, **Peserta**, dan **Pengaturan**. Semua hal tentang satu ujian dibuka dari halaman ujian itu.

## Tugas

| Tugas | Siapa | Bagian |
|---|---|---|
| Menyiapkan akun, lalu masuk | Semua | [Masuk](#masuk) |
| Mengganti bahasa atau kata sandi, atau keluar | Semua | [Akun Anda](#akun-anda) |
| Menambah staf, satu per satu atau dari berkas, memberi peran dan ruang | Administrator | [Staf](#staf) |
| Mengizinkan sistem lain, menghapus ujian lama secara otomatis, menyimpan foto, membaca jejak audit | Administrator | [Pengaturan lain](#pengaturan-lain) |
| Menulis soal, mengimpor paket, mencobanya, membuat tes | Penyusun soal, administrator | [Soal](#soal) |
| Merahasiakan soal sampai hari ujian | Penyusun soal, administrator | [Merahasiakan soal sampai hari ujian](#merahasiakan-soal-sampai-hari-ujian) |
| Mendaftarkan peserta, dengan kebutuhan khusus dan fotonya | Pengawas, koordinator, administrator | [Peserta](#peserta) |
| Membuat ujian, memasukkan pesertanya, menerbitkannya | Pengawas, koordinator, administrator | [Menyiapkan ujian](#menyiapkan-ujian) |
| Menyelenggarakan ujian di beberapa ruang, tempat, atau sesi | Pengawas, koordinator, administrator | [Menyelenggarakannya di beberapa ruang](#menyelenggarakannya-di-beberapa-ruang) |
| Menyelenggarakan ujian di Safe Exam Browser | Pengawas, koordinator, administrator | [Mengerjakannya di Safe Exam Browser](#mengerjakannya-di-safe-exam-browser) |
| Membagikan kode akses | Pengawas, koordinator, administrator | [Kode akses](#kode-akses) |
| Menerima peserta, menjeda, menambah waktu, mengakhiri ujian seorang peserta | Pengawas, koordinator, administrator | [Pengawasan](#pengawasan) |
| Merilis token | Koordinator, administrator | [Token](#token) |
| Menutup ujian, dan menandatangani berita acaranya | Pengawas, koordinator, administrator | [Penutupan dan berita acara](#penutupan-dan-berita-acara) |
| Memasukkan yang tidak ikut ke ujian susulan | Pengawas, koordinator, administrator | [Masukkan peserta ke ujian lain](#memasukkan-peserta-ke-ujian-lain) |
| Menilai jawaban | Penilai | [Penilaian](#penilaian) |
| Memilih penilai sebuah ujian | Administrator | [Memilih penilai sebuah ujian](#memilih-penilai-sebuah-ujian) |
| Membaca, mengunduh, dan merilis hasil, dan mengeluarkan peserta darinya | Hasil, administrator | [Hasil](#hasil) |
| Mengoreksi skor, menghitung ulang | Administrator | [Hasil](#hasil) |

## Masuk

### Masuk pertama kali

Operator memberi administrator pertama tautan undangan ([The first organisation](installing.md#the-first-organisation)). Administrator memberi tautan undangan kepada yang lain.

1. Buka tautannya. Halaman **Siapkan akun Anda** terbuka.
2. Di **Pilih kata sandi**, isi **Kata sandi** dengan 15 sampai 128 karakter, lalu tekan **Lanjut**.
3. Di **Tambahkan aplikasi autentikator**, pindai **Kode QR kunci Anda** dengan aplikasi autentikator di ponsel, misalnya Google Authenticator, atau ketik **Kunci** di aplikasi itu. Di ponsel itu sendiri, tekan **Buka aplikasinya**, atau **Salin kuncinya** lalu tempel di sana. Kunci hanya ditampilkan di halaman ini.
4. Isi **Kode** dengan 6 angka yang muncul di aplikasi. Anda langsung masuk. Halaman itu menyebut organisasi Anda dan alamat tempat Anda masuk seterusnya.

Tautan hanya berlaku satu kali: tautan undangan selama 72 jam, tautan atur ulang selama 24 jam. Bila halaman berkata "Tautan ini sudah dipakai atau sudah lewat waktunya. Minta yang baru kepada administrator.", minta administrator [mengatur ulang akun Anda](#mengatur-ulang-akun).

### Setiap hari

1. Buka alamat antarmuka staf.
2. Isi **Alamat email** dan **Kata sandi**, lalu tekan **Lanjut**.
3. Isi **Kode** dengan 6 angka dari aplikasi. Kode terkirim begitu angka keenam diketik; **Masuk** juga mengirimnya.

Bila layar berkata isiannya tidak diterima, periksa ketiganya. Setelah sepuluh kali gagal berturut-turut, Anda harus menunggu 15 menit, dan setelah seratus kali, sampai akun Anda [diatur ulang](#mengatur-ulang-akun). Bila Anda dikeluarkan saat bekerja, masuk lagi: Anda kembali ke layar tadi, dengan isian Anda.

Anggota staf yang lupa kata sandi atau kehilangan ponsel meminta administrator [mengatur ulang akunnya](#mengatur-ulang-akun). Bila tidak ada administrator yang bisa masuk, operator mengatur ulang akun salah satunya ([Recovering a staff member's sign-in](operating.md#recovering-a-staff-members-sign-in)).

## Akun Anda

Tekan nama Anda di bagian atas layar mana pun.

| Untuk | Lakukan |
|---|---|
| Mengganti bahasa | Pilih di **Bahasa**, atau **Bahasa browser Anda** |
| Mencegah tombol papan ketik bekerja, misalnya saat Anda berbicara kepada komputer | Hilangkan centang **Tombol papan ketik mengerjakan tugas tombol di layar** |
| Mengganti kata sandi | Di **Ganti kata sandi**, isi **Kata sandi sekarang**, **Kata sandi baru**, dan **Kode**, lalu tekan tombol **Ganti kata sandi**. Semua browser lain keluar |
| Melihat di mana Anda masuk | Lihat **Tempat Anda masuk**. **Keluarkan** mengakhiri satu, dan **Keluarkan semua yang lain** mengakhiri semua selain yang ini |
| Keluar | Tekan **Keluar** di samping nama Anda |

## Staf

Hanya administrator. **Pengaturan** › **Staf** mencantumkan semua orang dengan keadaan akunnya, misalnya **Siap**, "Diundang. Tautannya berlaku sampai …", **Nonaktif**, atau **Nama dan alamat dihapus**. **Cari awal nama atau alamat** menampilkan yang cocok saja.

Bila Anda masuk lebih dari 10 menit yang lalu, Anda diminta mengisi **Kata sandi** dan **Kode** baru sebelum orang ditambahkan, akunnya diatur ulang atau diaktifkan lagi, berkas staf diimpor, alamat atau perannya diubah, atau kredensial platform diterbitkan. Isi keduanya, lalu pekerjaan itu berlanjut sendiri. Selama 10 menit berikutnya Anda tidak ditanya lagi. Hal yang sama diminta sebelum Anda mengeluarkan browser Anda yang lain.

### Menambah anggota staf

1. Tekan **Tambah orang**.
2. Isi **Nama** dan **Alamat email**, centang perannya di **Tugasnya**, lalu tekan **Tambahkan**.
3. "… sudah ditambahkan" muncul bersama **Tautan undangan**. Tekan **Salin tautan**, lalu kirimkan sendiri kepadanya. Tautan ini tidak ditampilkan lagi setelah Anda meninggalkan halaman.

Bila tautannya tidak muncul, buka halaman orangnya dan [atur ulang akunnya](#mengatur-ulang-akun) untuk mendapat yang baru.

### Memasukkan daftar staf

Untuk banyak orang sekaligus, misalnya pengawas semua ruang.

1. Tekan **Masukkan daftar**, lalu **Unduh daftar kosong**. Tulis satu baris untuk setiap orang, atau untuk setiap ruang bagi yang punya beberapa ruang:

   | Kolom | Yang ditulis |
   |---|---|
   | Nama | Namanya |
   | Alamat email | Alamat yang dipakainya untuk masuk |
   | Tugas | [Perannya](#peran), dengan `;` di antara dua peran |
   | Ujian | Judul ujian yang belum ditutup, atau kosong. Bila ada beberapa yang berjudul sama, bagian terakhir alamat halamannya |
   | Ruang | Ruangnya, atau kosong untuk semua ruang |

2. Tekan **Masukkan daftar** dan pilih berkas Anda, buku kerja Excel atau CSV. Halamannya menyebut berapa baris yang dibaca; tombol di bawahnya memasukkannya.
3. Tautan undangannya disimpan ke berkas `tautan-undangan.xlsx`, berisi baris-baris Anda dan, di setiap baris, tautannya serta batas berlakunya. Kirimkan kepada setiap orang tautannya sendiri saja, karena siapa pun yang memegangnya bisa masuk sebagai orang itu, lalu hapus berkasnya. **Simpan tautannya lagi** memberikannya sekali lagi, selama Anda belum meninggalkan halaman.

Bila satu baris tidak diterima, seluruh daftar tidak diambil, dan halamannya menampilkan tiap baris yang perlu diperbaiki, isinya, dan yang bisa dimasukkan. Orang yang sudah ada tetap dengan nama dan perannya, jadi baris yang isinya lain tidak diterima, begitu juga baris orang yang dinonaktifkan.

Daftar yang sama boleh dimasukkan lagi kapan saja: tidak ada yang ditambahkan dua kali, dan ruang baru ditambahkan ke ruang yang sudah dipegang orangnya. Untuk mencabut ruang, buka halaman orangnya.

Setiap tautan berlaku 72 jam. Bila dibagikan bertahap, masukkan hanya orang untuk tahap berikutnya, atau masukkan lagi daftarnya menjelang tahap itu. Halamannya lalu menyebut berapa orang yang sudah pernah diberi tautan tetapi belum menyiapkan akunnya: **Beri tautan baru** memberi mereka masing-masing tautan baru, dan tautan lamanya tidak berlaku lagi. Lakukan hal yang sama bila berkasnya hilang atau mungkin dilihat orang lain.

### Mengubah nama, alamat, atau peran

Buka halaman orangnya. Di **Nama, alamat, dan tugas**, ubah yang perlu, lalu tekan **Simpan**. **Alamat email** lain mengeluarkan orangnya di semua tempat, dan tautan undangan atau atur ulang yang belum dipakai tidak berlaku lagi: [atur ulang akunnya](#mengatur-ulang-akun) untuk mendapat yang lain. Lakukan juga kalau tautannya terkirim ke alamat yang salah: penerimanya mungkin sudah membuat kata sandi dengan tautan itu, yang berlaku sampai akunnya diatur ulang. Organisasi selalu punya setidaknya satu administrator yang bisa masuk: "Belum ada administrator lain yang bisa masuk. Jadikan orang lain administrator, lalu tunggu sampai orang itu menyiapkan akunnya."

### Menugaskan ke ujian atau ruang

Dalam ujian yang pesertanya punya ruang, pengawas atau koordinator hanya melihat dan menangani peserta dari tugasnya. Orang lain tidak dibatasi, begitu pula administrator yang merangkap pengawas. Hasil dibaca dan dirilis untuk semua ruang. Yang ditugaskan hanya di ruang tertentu tidak menemukan **Pengaturan** di sana, dan tidak bisa menerbitkan atau menutup ujiannya: semua itu menyangkut setiap ruang, dan memerlukan tugas untuk seluruh ujian. Pembuat ujian otomatis ditugaskan ke seluruh ujiannya, sampai administrator menghapus tugas itu.

1. Buka halaman orangnya. Di **Ujian dan ruang**, pilih **Ujian**.
2. Pilih **Ruang** dari ruang ujiannya, **Semua ruang**, atau **Ruang lain** lalu ketik namanya. Bila ujiannya belum punya ruang, ketik namanya, atau kosongkan untuk semua ruang.
3. Tekan **Tugaskan**. **Hapus** mencabut tugas itu.

Di **Ruang** pada halaman ujiannya, administrator melihat siapa yang ditugaskan di tiap ruang, dan bisa menugaskannya di sana juga. Sebelum hari ujian, periksa apakah di sana ada "belum punya pengawas sendiri". Yang ditugaskan ke seluruh ujian disebut sekali, di atas daftar ruangnya.

### Mengatur ulang akun

Untuk yang lupa kata sandi, kehilangan ponsel, atau tautannya sudah lewat waktu.

1. Buka halaman orangnya. Di **Akun**, tekan **Atur ulang akun**, lalu pastikan.
2. Ia keluar di semua tempat. Salin **Tautan baru** dan kirimkan kepadanya. Ia menyiapkan akunnya lagi seperti saat [masuk pertama kali](#masuk-pertama-kali).

### Menonaktifkan

Untuk yang berhenti bekerja. Buka halaman orangnya, tekan **Nonaktifkan** di **Akses**, lalu pastikan. Ia keluar di semua tempat, dan yang pernah dikerjakannya tetap atas namanya. **Aktifkan** membuatnya bisa masuk lagi.

Kredensial platform yang rahasianya ia ketahui tetap berlaku. Di **Pengaturan** › **Kredensial platform**, terbitkan yang baru untuk sistem yang memakainya, lalu cabut yang lama.

### Menghapus nama orang yang sudah berhenti

Bila tidak ada lagi yang perlu tahu siapa anggota staf yang nonaktif itu, buka halaman orangnya, tekan **Hapus nama dan alamat** di **Akses**, lalu pastikan. Namanya tidak bisa dikembalikan, dan ia tidak bisa diaktifkan lagi:

- Yang pernah dikerjakannya ditampilkan atas nama "Mantan staf" dengan 4 karakter terakhir pengenalnya, jadi tetap terlihat bahwa satu orang yang mengerjakannya.
- Berita acara yang ditandatanganinya tetap memuat namanya sampai ujiannya dihapus.
- Alamat emailnya bisa dipakai orang lain.

## Pengaturan lain

Hanya administrator, di **Pengaturan**.

| Pengaturan | Langkah |
|---|---|
| **Kredensial platform**: sistem lain, misalnya layanan pengawasan, bekerja di sini | Tekan **Terbitkan kredensial**. Isi **Nama**, centang **Yang boleh dilakukan**, dan isi **Sampai kapan**, atau kosongkan. Tekan **Terbitkan**, lalu **Salin rahasia**, dan masukkan di sistem itu: rahasianya tidak ditampilkan lagi. Untuk menghentikannya, buka kredensialnya dan tekan **Cabut** |
| **Ujian yang sudah ditutup**, yang disimpan sampai Anda menghapusnya, atau selama jumlah hari yang Anda pilih | [Menghapus ujian lama secara otomatis](#menghapus-ujian-lama-secara-otomatis) |
| **Foto peserta**, yang dicocokkan dengan orang yang datang oleh yang menerima peserta | Isi **Lama setiap foto disimpan, dalam hari**, dari 1 sampai 1.095, lalu tekan **Simpan foto**. Harinya dihitung sejak ujian terakhir peserta itu ditutup, atau sejak fotonya disimpan bila itu lebih akhir, misalnya untuk peserta yang belum dimasukkan ke ujian mana pun; ujian yang tidak pernah Anda terbitkan dianggap ditutup pada waktu tutupnya. **Pilih foto peserta** lalu membawa Anda ke tempat [foto-fotonya disimpan](#peserta). **Berhenti menyimpan foto** langsung menghapus semua foto |
| **Jejak audit**: siapa melakukan apa, dan kapan | Terbuka pada catatan hari ini. **Tampilkan sebagian saja** membatasinya menurut **Siapa**, **Yang dilakukan**, **Dari**, dan **Sampai**. Dari halaman anggota staf, ujian, atau peserta, **Lainnya** › **Siapa yang mengubah ini** menampilkan catatan hal itu saja; yang dilakukan pada hasil seorang peserta tercantum di [halaman hasilnya](#membaca-satu-hasil). Auditor dari luar tidak memerlukan akun: sebuah program dengan kredensial platform yang hanya boleh **Membaca jejak audit** [menuliskannya ke berkas](platform-api/audit.md) |

### Menghapus ujian lama secara otomatis

Di **Pengaturan** › **Ujian yang sudah ditutup**, isi **Lama ujian disimpan setelah ditutup, dalam hari**, dari 30 sampai 3.650, lalu tekan **Hapus setelah sekian hari**. Halaman itu menyebut ujian yang terhapus pertama dan harinya, dan halaman setiap ujian yang sudah ditutup menyebut harinya sendiri.

| Pertanyaan | Jawaban |
|---|---|
| Apa yang terhapus selamanya | Ujian itu dengan semua jawaban, nilai, hasil, dan laporan skornya, yang nomornya tidak bisa diperiksa lagi; juga setiap peserta yang tidak ada di ujian lain dan tidak ada di grup |
| Apa yang tetap ada | Tes dan soal, semua peserta lain, dan siapa melakukan apa, di **Jejak audit** |
| Secepat apa | Tidak pernah dalam 7 hari setelah Anda menyimpan. Tujuh hari itu dimulai lagi setiap kali Anda mengubahnya, juga ketika harinya Anda tambah |
| Berapa hari, bila laporan skor Anda diperiksa orang lain | Paling sedikit selama laporannya berlaku: nomornya hanya bisa diperiksa selama ujiannya disimpan. Bila lebih dari 3.650 hari, simpan semua ujian |
| Cara mengetahui nanti laporan skor mana yang ditarik | Unduh [hasilnya](#hasil) sebelum harinya, dan simpan berkasnya selama laporannya masih mungkin diperiksa. Isinya nomor setiap laporan, juga yang sudah ditarik; setelah ujiannya dihapus, tidak ada tempat lain yang menyebutkannya |
| Cara menyimpan satu ujian lebih lama | Unduh [hasilnya](#hasil) sebelum harinya, atau tambah harinya untuk semua: tidak ada ujian yang bisa dikecualikan |
| Cara menghentikannya | Tekan **Simpan semua ujian** |
| Cara menghapus satu ujian sekarang | Di halamannya, tekan **Lainnya** › **Hapus ujian**, lalu pastikan. Pesertanya tetap ada. Ujian yang masih terbuka [ditutup](#penutupan-dan-berita-acara) dulu |

## Soal

Penyusun soal dan administrator. **Soal** memuat isi organisasi Anda: soal, bacaan yang ditanyakannya, kumpulan soal, dan tes.

### Menulis soal

1. Di **Soal**, tekan **Soal baru**, atau **Tulis soal** bila belum ada isinya.
2. Tulis **Soal**, dengan baris baru untuk setiap paragraf, dan **Pilihan jawaban**, lalu tandai yang benar. Pilihan yang kosong tidak ikut. **Lainnya** di samping sebuah pilihan memindahkan atau menghapusnya, dan **Tambah pilihan** menambah satu, sampai 20.
3. Soal bernilai 1 poin bila pilihan yang benar dipilih, dan jawaban salah tidak mengurangi nilai. Cara mengubahnya ada di [Di bawah jawaban](#di-bawah-jawaban).
4. Tekan **Pratinjau** untuk menjawabnya seperti peserta, dan **Kembali ke soal** untuk melanjutkan menulis.
5. Tekan **Simpan soal**. Bila ada yang kurang, halamannya menyebutkannya, dan setiap barisnya membawa Anda ke sana.
6. Di halaman soal yang tersimpan, tekan **Masukkan ke tes baru**, isi **Judul tes**, lalu tekan **Buat tes**. Administrator kemudian menekan **Pakai untuk ujian**, atau pengawas memilih tes itu di **Ujian baru**, dan melanjutkan seperti di [Menyiapkan ujian](#menyiapkan-ujian).

Tombol di atas teks membuat kata-katanya **Tebal**, **Miring**, **Garis bawah**, **Superskrip**, atau **Subskrip**. Peserta yang mendengarkan lewat pembaca layar tidak mendengar kata mana yang tebal, miring, atau bergaris bawah, kecuali pembaca layarnya diatur untuk menyebutkannya. Bila soalnya bergantung pada tanda itu, tulis juga katanya, misalnya: Kata yang digarisbawahi, "rapid", berarti …

Sebelum disimpan, soal itu tersimpan di browser ini, juga setelah browsernya ditutup. Soal itu dihapus dari browser saat Anda keluar, atau saat orang lain masuk.

### Jenis soal

Pilih **Jenis soal** lebih dulu. **Jenis lainnya** memuat jenis mulai dari **Menjodohkan**. Yang sudah Anda tulis tetap ada ketika Anda memilih jenis lain.

| Jenis | Yang Anda tulis |
|---|---|
| **Pilihan ganda, satu jawaban** | Pilihannya, satu ditandai |
| **Pilihan ganda, beberapa jawaban** | Pilihannya, semua yang benar ditandai. Peserta bisa diberi tahu berapa yang harus dipilih |
| **Pernyataan** | Pernyataannya, dan yang tepat untuk masing-masing. **Peserta memilih dari** mengganti "Benar" dan "Salah" |
| **Isian singkat** | **Angka**, atau **Satu atau beberapa kata**, dengan setiap ejaan yang Anda terima. [Sebagian dianggap sama](#jawaban-ketikan-yang-dianggap-sama) tanpa ditambahkan |
| **Esai** | Soalnya, dan **Pedoman penilai** |
| **Jawaban lisan** | **Detik untuk bersiap** dan **Detik untuk berbicara**, dan **Pedoman penilai** |
| **Menjodohkan** | Setiap butir dengan jodohnya. **Tambah pengecoh** membuatnya lebih sulit. Peserta menemukan jodohnya teracak, dalam urutan di **Urutan yang dilihat peserta** |
| **Rumpang dalam teks** | Teksnya. Pilih sebuah kata dan tekan **Jadikan rumpang**, lalu tentukan apakah peserta mengisinya dari daftar, dari satu kumpulan kata, atau dengan mengetik. Peserta menemukan pilihan dan katanya teracak, dalam urutan yang Anda lihat dan bisa ubah. Untuk kata yang sebagian hurufnya hilang, pilih hanya huruf itu, lalu centang **Tampilkan satu garis untuk setiap karakter yang hilang**; baris setiap rumpang menyebut berapa yang dilihat peserta |
| **Menandai kata** | Teksnya. Pilih setiap kata yang boleh ditandai peserta, tekan **Tandai kata**, dan centang yang benar |
| **Memilih tempat pada gambar** | Gambarnya, tempat-tempatnya, dan yang benar |
| **Memberi label pada gambar** | Gambarnya, tempat-tempatnya, kata-katanya, dan kata untuk setiap tempat |
| **Soal berbagian** | **Teks sebelum bagian-bagiannya**, dan 2 sampai 20 bagian, masing-masing dengan jenisnya sendiri, kecuali esai dan jawaban lisan. **Poin diberikan untuk** memberi poin untuk **Setiap bagian**, atau untuk **Semua bagian benar sekaligus** |

Tempat ditambahkan dengan **Tambah persegi panjang** atau **Tambah lingkaran**. Geser dengan menyeretnya atau dengan tombol panah, ubah ukurannya dengan Shift dan tombol panah, atau isi letaknya dalam persen. Namanya dibacakan kepada peserta yang tidak bisa melihat gambarnya, jadi jangan sampai membocorkan jawaban.

Di daftar soal, menjodohkan ada di **Pernyataan atau menjodohkan**, kedua jenis yang memakai gambar di **Pada gambar**, rumpang yang diisi dengan mengetik di **Isian singkat**, dan soal berbagian di jenis setiap bagiannya.

Esai dan jawaban lisan dinilai oleh penilai; jenis lain dinilai otomatis.

### Jawaban ketikan yang dianggap sama

Yang diketik peserta benar bila merupakan jawaban yang Anda terima, atau dianggap sama dengannya. Tambahkan yang lain dengan **Terima jawaban lain**. Bila yang Anda terima adalah angka, halamannya tidak menyimpan yang lain. Bila semuanya bilangan bulat, yang tersimpan hanya digit, dan untuk `1.500`, `1,500`, atau `15 cm` halamannya menulis: "Belum tersimpan: tulis bilangan bulat dengan angkanya saja, seperti 1500."

| Peserta mengetik | Dianggap | Yang ditulis halamannya |
|---|---|---|
| `jakarta`, `JAKARTA`, atau `Jakarta.` | `Jakarta` | "Tersimpan" |
| `Jakarta,` atau `Jakarta!` | Bukan `Jakarta`: salah | "Tersimpan" |
| `Dr` | Bukan `Dr.`: salah | "Tersimpan" |
| `Kuala Lumpur` dengan dua spasi di tengahnya, atau satu di belakangnya | `Kuala Lumpur` | "Tersimpan" |
| `Al-Qur'an`, atau tanda pisah lain sebagai tanda hubung | `Al-Qur’an` | "Tersimpan" |
| `cafe`, atau `istanbul` | Bukan `café`, dan bukan `İstanbul`: salah | "Tersimpan" |
| `2,5`, `2.5`, atau `2,50` | 2,5 | "Tersimpan" |
| `1.234,5`, `1,234.5`, atau `1 234,5` | 1234,5 | "Tersimpan" |
| `1.500` atau `1,500` | Belum ada jawaban | "Belum tersimpan: ini bisa berarti 1500 atau 1.5. Tulis salah satunya." |
| `2,5 cm`, `50%`, `Rp 2,5`, `½`, atau `1/2` | Belum ada jawaban | "Belum tersimpan: tulis angkanya saja, seperti 1500 atau 3.7, tanpa satuan dan tanpa pemisah ribuan." |

Soal yang diimpor bisa membandingkan angka sebagai teks tanpa menyebutnya di berkasnya. Halamannya lalu menyimpan `2,5 cm` seperti kata.

### Gambar, suara, dan bantuan

Letakkan kursor di tempatnya di dalam teks, lalu tekan **Sisipkan**.

| Sisipkan | Lalu |
|---|---|
| **Rumus**, **Tabel** | Tulis langsung di tempatnya |
| **Gambar** | Jelaskan isinya bagi yang tidak bisa melihatnya, atau centang **Hanya hiasan** |
| **Suara** | Tulis **Isi suaranya**, atau centang **Soal ini menguji kemampuan mendengar**, yang lalu disebut di halaman soal bagi staf yang mengatur [kebutuhan khusus](#peserta). **Peserta boleh memutarnya** membatasi berapa kali |
| **Video** | Tekan **Pilih takarir** dan ambil berkas WebVTT, atau centang **Tidak ada yang diucapkan di dalamnya** |
| **Bantuan kata** | Pilih dulu kata-katanya. Isi **Artinya**, terjemahan, atau **Video bahasa isyarat**. Yang membacanya adalah peserta yang [kebutuhan khususnya](#peserta) meminta bantuan itu. Ujian bisa menawarkan penjelasannya kepada setiap peserta, di [**Setiap peserta boleh menyalakan**](#pengaturan-ujian) |
| **Bahasa kata yang dipilih** | Pilih dulu kata-katanya, misalnya kata Inggris di soal Indonesia, lalu pilih bahasanya: kata itu dibacakan dalam bahasa tersebut, dan arah tulisannya mengikutinya. Bila tidak ada kata yang dipilih, isian ini menjadi **Bahasa paragraf ini**. Kata dalam huruf Arab ditandai sendiri sebagai bahasa Arab; pilih bahasa lain untuk kata Persia atau Urdu. **Sama dengan seluruh teks** menghapus tandanya. Nama bahasa di belakang kata hanya terlihat oleh Anda |

Gambar, rumus, dan bahasa kata dalam sebuah pilihan jawaban ada di **Lainnya** di sampingnya.

Suara dan video menyimpan keterangan lain di dalam berkasnya, misalnya nama atau tempat. Hapus dulu keterangan itu sebelum memilih berkasnya, bila peserta tidak boleh mengetahuinya. Dari gambar, yang disimpan hanya apa yang terlihat.

Suara berupa MP3, M4A, atau WAV paling besar 50 MiB, dan video berupa MP4 paling besar 95 MiB. Utamakan MP3 atau M4A, yang besarnya kira-kira sepersepuluh WAV: tes yang berkas-berkasnya lebih dari 128 MiB seluruhnya [tidak bisa diekspor utuh](#mengekspor-atau-menghapus).

### Di bawah jawaban

Biarkan apa adanya yang tidak diperlukan soal itu:

| Isian atau baris | Yang diaturnya |
|---|---|
| **Poin** | Nilai jawaban yang benar, atau nilai tertinggi yang diberikan penilai |
| **Topik** | Kata untuk mencari soal ini, misalnya Aljabar. Tes bisa menampilkan skor peserta di tiap topik |
| **Pembahasan** | Mengapa jawabannya benar. Tes dan ujian menentukan kapan peserta membacanya |
| **Jawaban salah** | Untuk satu jawaban benar: pengurangan nilai untuk jawaban salah, atau poin sendiri untuk setiap pilihan. Sebelum mulai, peserta membaca di bagian mana jawaban salah bisa mengurangi poin |
| **Poin diberikan untuk** | Untuk beberapa pilihan, kata, atau tempat yang benar: **Seluruh jawaban**; **Setiap yang benar**, dan setiap yang salah mengurangi sebanyak itu juga; atau **Setiap yang benar, yang salah tidak mengurangi**, dan peserta memilih paling banyak sejumlah yang benar |
| **Dihitung sebagai** | Muncul bila soal punya beberapa jawaban. Teks dengan sepuluh rumpang adalah satu soal, kecuali Anda mencentang **Setiap jawaban adalah satu soal**: peserta lalu membaca Soal 11–20, dan soal itu dihitung sepuluh. Soal yang diimpor bisa menyebut jumlah lain, yang ditampilkan baris ini dan tetap berlaku sampai Anda mencentangnya |
| **Tampilan** | Misalnya huruf di depan pilihan, atau di sisi mana kata-kata diletakkan |
| **Petunjuk** | Yang dibaca peserta sebelum soalnya |
| **Bahasa** | Bahasa soal, bila bukan bahasa Anda. Bahasa sebagian katanya ada di [**Sisipkan**](#gambar-suara-dan-bantuan) |

### Soal tentang bacaan

1. Di **Soal**, tekan **Lainnya** › **Tulis bacaan**. Isi **Judul**, yang tidak dilihat peserta, dan **Bacaan**, lalu tekan **Simpan bacaan**.
2. Di halamannya, tekan **Tambah soal** untuk setiap soal tentang bacaan itu, atau **Tempel soal** untuk soal yang sudah ada di dokumen atau spreadsheet, seperti [di bawah](#menempel-soal). Peserta melihat bacaannya bersama setiap soal.

### Memperbaiki soal

Buka soalnya, tekan **Ubah**, lalu **Simpan perubahan**. Soal itu punya versi baru, dan halamannya menyebutkan apa saja yang masih memakai versi sebelumnya:

| Di halamannya | Yang dilakukan |
|---|---|
| **Pakai soal yang sudah dibetulkan** menyebutkan setiap ujian yang sudah terbit dengan versi sebelumnya, yang sudah berlangsung maupun yang akan datang | Administrator menekan **Hitung ulang**, atau **Pakai versi …** bila belum ada yang mulai. Jawaban semua yang sudah mulai [dihitung ulang](#menghitung-ulang), dan yang belum mulai mendapat soal yang sudah dibetulkan |
| **Untuk ujian berikutnya** menyebutkan tes dan kumpulan soal dengan versi sebelumnya | Tekan **Ubah tes**, lalu simpan. Tes yang mengambil soal ini dari kumpulan mengikuti kumpulannya: tekan **Ubah kumpulan** lebih dulu |

Halaman pertama administrator tidak menyebutkan ujian terbit yang masih menunggu ini: bila Anda bukan administrator, beri tahu salah satunya soal mana yang Anda perbaiki.

Ujian yang belum terbit menyebut soal itu di halamannya sendiri. Di sana, **Pakai perbaikannya** mengubah tesnya untuk Anda. Bacaan dan kumpulan soal yang diubah juga disebut di sana, dan tombolnya sama. Soal yang diambil tes dari kumpulan mengikuti kumpulannya: tombol itu membuka halaman soalnya, dan di sana Anda menekan **Ubah kumpulan** lebih dulu. Tes yang diimpor atau dibuat dari templat tetap memakai poinnya: soal atau kumpulan yang poinnya sudah berbeda tidak dipakai, dan halaman itu menyebutnya. Soal yang poinnya tidak bisa dibandingkan juga disebut: pastikan poinnya sama dengan yang sebelumnya. Bila tesnya memakai berkas dari paketnya, misalnya gambar di petunjuknya, halaman itu mengatakannya: perbaiki soalnya di program asalnya, lalu impor lagi.

Bila seseorang mengimpor paket lama, soal bisa kembali ke versi lamanya, dengan kunci yang dulu. Halaman ujian menyebutnya di bawah **Sudah kembali ke versi lama**, dengan kedua versinya, dan **Pakai perbaikannya** membiarkannya seperti di tes ini. Tekan **Pakai lagi versi lamanya** hanya bila versi lama itu yang benar. Bila **Pakai versi … tesnya** ikut membawanya, halaman itu menyebutnya di samping soalnya: pastikan dulu versi mana yang benar.

Bacaan yang sudah diperbaiki tampil di tes yang dibuat atau diubah mulai sekarang. Ujian yang sudah terbit tetap memakai versi sebelumnya, sampai administrator memakainya di sana:

1. Di halaman bacaannya, **Pakai bacaan yang sudah diperbaiki** menyebutkan setiap ujian itu. Tekan **Pakai versi …**.
2. Tekan **Pakai bacaan yang sudah diperbaiki**, lalu isi alasannya.

Yang mulai dari sekarang membaca bacaan yang sudah diperbaiki. Yang sudah mulai atau sudah selesai tetap memakai versi saat mereka mulai, juga di pembahasannya, dan tidak ada skor yang berubah. Langkah kedua menyimpan versi baru tesnya, jadi peran **Penyusun soal** juga diperlukan: tanpa peran itu, penyusun soal lebih dulu menekan **Ubah tes** dan menyimpannya. Bila soal tentang bacaan itu juga diperbaiki, pakai keduanya, supaya yang baru mulai tidak membaca soal baru di samping bacaan lama.

Soal yang dikeluarkan dari kumpulan soal, urutan lain, atau batas waktu lain tidak sampai ke ujian yang sudah terbit. Halaman ujiannya menyebutkannya: tekan **Buat ujian lain seperti ini** untuk ujian yang memakai perubahannya.

Yang sudah mulai tetap mendapat soalnya seperti yang mereka lihat: teks, pilihan, dan gambarnya. Setelah ujian dihitung ulang, jawaban yang benar, pembahasan, dan pedoman penilai adalah yang sudah diperbaiki, juga di hasil yang sudah pernah dibaca peserta. Hanya yang sedang mengerjakan ujian dengan pembahasan setelah tiap soal masih membaca pembahasan lama di sana, sampai mereka selesai.

Soal yang tidak punya jawaban benar tidak diperbaiki: [semua peserta mendapat poinnya](#menghitung-ulang).

### Menulis soal lain seperti ini

Di halaman soal, **Lainnya** › **Buat soal lain seperti ini** membuka soal baru yang isinya disalin dari soal itu, misalnya untuk varian dengan angka lain atau terjemahannya. Ubah yang berbeda, lalu tekan **Simpan soal**. Keduanya berdiri sendiri: mengubah yang satu tidak mengubah yang lain.

### Menempel soal

1. Di **Soal**, tekan **Tempel soal**.
2. Salin soal dari dokumen atau spreadsheet, paling banyak 200 sekaligus, lalu tempel di **Soal Anda**. Kebanyakan naskah soal tidak perlu diubah: yang terbaca tercantum di bawah. Dari pesan yang disalin dari WhatsApp Web, nama pengirim dan waktu di depan setiap pesan tidak ikut.
3. Periksa hasilnya. Tekan baris sebuah soal, **Soal …**, untuk melihatnya seperti yang dilihat peserta: dengan huruf pilihannya, jawaban yang benar terpilih, dan pembahasannya. Soal pertama sudah terbuka, begitu juga setiap soal yang masih kurang sesuatu. Bila tertulis **Tidak ada baris jawaban** atau **Jawaban tidak jelas**, pilih **Pilihan yang benar** atau, bila beberapa pilihan benar, sebutkan semuanya di **Soal Anda**. Di tabel, pilih kolom setiap pernyataan yang jawabannya belum jelas. Bila tertulis **Belum ada poin untuk** sebuah pilihan, isi poinnya. Bila **Jawaban tidak jelas** tertulis di samping poin, perbaiki baris jawabannya di **Soal Anda**. Bila sebuah pilihan atau pernyataan **sama bunyinya dengan** yang lain, ubah salah satunya di **Soal Anda**. Bila huruf beberapa pilihan **tertulis dua kali**, karena pilihan lain di barisnya tidak berhuruf, hapus huruf itu di **Soal Anda**, kecuali bila itu inisial nama. Bila tertulis **Penskorannya lain dari subbagiannya**, ubah baris jawabannya di sana, atau keluarkan soalnya. Yang ada di bawah **Tidak terbaca sebagai soal** tidak disimpan: perbaiki di teks di atasnya.
4. Isi **Poin per soal**, dan **Topik** untuk semua soal itu bila perlu. **Poin** di baris sebuah soal mengubah poin soal itu saja.
5. Cocokkan jawaban yang benar, yang tertulis di atas tombolnya, dengan kunci Anda, lalu tekan **Simpan … soal**. Bila koneksi terputus, tekan **Simpan … lainnya** setelah tersambung lagi: tidak ada yang tersimpan dua kali.
6. Soal yang kehilangan sesuatu tercantum di **Tersimpan tanpa sebagian isinya**, juga saat Anda kembali ke halaman ini di browser yang sama. Buka soalnya untuk melihat apakah tetap bisa dijawab, atau tekan **Kesampingkan**. Daftar ini terhapus saat Anda keluar.
7. **Masukkan ke tes baru** membuka tes baru yang berisi soal-soal itu menurut urutannya: isi judulnya, lalu lanjutkan seperti [di bawah](#menyusun-tes).

| Bagian soal | Cara menulisnya di dokumen Anda |
|---|---|
| Teks soal | Dengan nomornya, jika ada |
| Pilihan | 2 sampai 20, masing-masing sesudah hurufnya, misalnya "A.", "a)", atau "(A)": satu baris satu pilihan, bersebelahan, dalam kolom, atau langsung di belakang soalnya. Soal tidak terbaca bila huruf di dalam pilihannya bisa jadi awal pilihan lain, misalnya "C. bakteri E. coli" sebelum pilihan D: hapus dulu titik itu, lalu tulis kembali setelah soalnya disimpan. Soal juga tidak terbaca bila ada tanda centang di samping pilihannya, atau nomor halaman di antara dua pilihan: hapus dulu |
| Kalimat yang ditanyakan bagian salahnya | Dengan huruf dalam kurung sebelum, sesudah, atau di bawah setiap bagian yang bergaris bawah, paling sedikit tiga: "He [u]go[/u] (A) to [u]school[/u] (B) [u]by[/u] (C) bus." Bagian yang bergaris bawah menjadi pilihannya, dan kalimatnya tetap utuh. Bila tidak terlihat kata mana yang ditandai, misalnya pada teks dari chat atau PDF, pilihannya hanya huruf-huruf itu, yang tetap cocok dengan kuncinya, dan soalnya menyebutkannya: beri garis bawah pada bagian-bagiannya agar katanya menjadi pilihan |
| Jawaban yang benar | Di baris seperti "Jawaban: B", "Jawab: B", atau "Jawaban yang benar adalah B". Sebagai ganti hurufnya boleh isi pilihannya, misalnya "Jawaban: Mars". "Jawaban: A, C" menjadikannya pilihan ganda dengan beberapa jawaban. Dengan kata lain di sampingnya, misalnya "Jawaban siswa: B", jawabannya tidak jelas. Jawaban ditulis di bawah soalnya: bila semuanya di atas soal, tidak ada yang terbaca. Kuncinya boleh juga ditulis bersama setelah semua soal, masing-masing dengan nomor soalnya: "Kunci: 1. B 2. A", atau satu baris atau satu baris tabel untuk setiap soal, atau tabel dengan kunci di baris bawah nomornya. Bila setiap bagian bernomor mulai dari 1, tulis judulnya, misalnya "A. Pilihan Ganda", di atas bagian itu dan di atas kuncinya: kunci yang cocok dengan dua bagian tidak terbaca |
| Bagian menjodohkan, misalnya "B. Menjodohkan" | Tidak terbaca: tulis sebagai **Menjodohkan** di editor soal. |
| Poin setiap pilihan | Sebagai ganti huruf itu, misalnya "Jawaban: A5 B4 C3" |
| Pernyataan yang masing-masing dinilai, misalnya benar atau salah | Dalam tabel: satu baris judul kolom, misalnya "Pernyataan", "Benar", dan "Salah", lalu satu baris untuk setiap pernyataan, paling banyak 20, didahului nomornya jika ada. Di sampingnya ada 2 sampai 5 kolom berisi kotak atau huruf untuk dilingkari, atau satu kolom yang di setiap barisnya berisi "Benar / Salah". Beri tanda centang di kolom yang benar, atau akhiri dengan baris jawaban menurut urutannya atau nomornya: "Jawaban: Benar, Salah, Benar", "Jawaban: B, S, B", atau "Jawaban: 1. B 2. S 3. B". Jawaban boleh juga punya kolom sendiri dengan judul "Kunci". Tanda silang dianggap centang hanya bila di tabel itu tidak ada centang |
| Pembahasan | Di baris sebelum atau sesudah jawabannya yang diawali "Pembahasan:", "Penjelasan:", atau "Explanation:". Boleh beberapa baris, dan berakhir di nomor berikutnya, atau di baris kosong bila soalnya tidak bernomor |
| Esai | Tanpa pilihan. Contoh jawabannya ditulis di tempat huruf itu, misalnya "Jawaban: Debunya mengandung oksida besi.", sebanyak baris yang diperlukan. Contoh itu menjadi **Pedoman penilai**, yang tidak dibaca peserta. Soal tanpa pilihan yang hanya punya pembahasan juga menjadi esai |
| Gambar | Dari Word dan LibreOffice Writer, gambar ikut bersama teksnya di Chrome, Edge, dan Firefox. Di browser apa pun, gambar yang disalin sendiri masuk di tempat kursor. Teksnya menunjukkan tempatnya, misalnya "[gambar 1]", yang bisa dipindahkan seperti kata. Di baris soalnya, isi **Keterangan gambar** bagi yang tidak bisa melihatnya, atau centang **Hanya hiasan** |
| Kata dan tanda baca yang tebal, miring, atau bergaris bawah | Tampilannya tetap ada. Di **Soal Anda** kata itu berada di antara dua tanda, misalnya "kata [u]rapid[/u]": [b] untuk tebal, [i] untuk miring, dan [u] untuk garis bawah. Anda juga bisa menulis tanda itu sendiri. Tampilan yang dimiliki seluruh soal atau seluruh pilihan tidak ikut, sehingga pilihan benar yang dicetak tebal tidak ketahuan: soal yang pilihannya hanya berbeda tampilan ditulis di editor. Spasi bergaris bawah sebagai tempat isian menjadi "____" |
| Kata yang dicoret, berwarna, atau distabilo | Tampilannya tidak ikut, dan soalnya menyebutkannya. Kata itu berada di antara [coret] atau [warna] dan tanda penutupnya: ganti dengan [u] dan [/u] agar bergaris bawah |
| Pangkat dan indeks | Ditulis seperti "m²" dan "H₂O", atau di antara [sup] dan [/sup], atau [sub] dan [/sub], bila tidak ada karakternya |

Di spreadsheet, atau di tabel dalam dokumen, setiap soal satu baris. Salin juga judul kolom di atasnya: tabel dibaca menurut judul kolomnya, dan tidak terbaca tanpa judul. Untuk soal esai cukup "Soal" dan "Kunci".

| No | Soal | A | B | C | Kunci | Pembahasan |
|---|---|---|---|---|---|---|
| 1 | Planet apa yang merah? | Venus | Mars | Jupiter | B | Debunya mengandung oksida besi. |

Kolom dengan judul lain, misalnya "Level", tidak ikut diambil, dan disebut di bawah **Tidak terbaca sebagai soal**. Kuncinya huruf kolom opsi, atau nomornya jika judulnya "Opsi 1", "Opsi 2", dan seterusnya. Kunci yang bisa juga huruf pertama sebuah opsi ditandai **Jawaban tidak jelas**: "B" dan "S" untuk opsi "Benar" dan "Salah", serta "B" dan "C" untuk opsi "Baik", "Cukup", dan "Kurang" di beberapa baris, kecuali ada soal lain dengan opsi yang sama yang kuncinya bukan huruf pertama opsi mana pun, misalnya "A". Begitu juga kunci yang sama persis dengan isi opsi lain, misalnya "A" untuk golongan darah O, A, B, dan AB, bila tidak ada kunci lain di tabel itu yang jelas berupa huruf kolom. Di dokumen, yang hurufnya tertulis di samping setiap opsi, hanya yang pertama ditandai begitu.

Tabel pernyataan tidak terbaca bila ada kolom untuk hal lain, misalnya alasan, atau bila di bawah "Benar" atau "Salah" tertulis hal lain: hapus dulu bagian itu. Poin soalnya hanya diberikan bila semua pernyataan dijawab benar, kecuali Anda memilih **Setiap pernyataan** di **Poin diberikan untuk** pada editornya.

Rumus menjadi teks satu baris, misalnya "1/3", dengan "[rumus]" di belakangnya, dan soalnya menyebutkannya: setelah soal itu disimpan, tulis rumusnya di editor soal. Bila ada gambar atau tabel yang tidak ikut, teksnya menyebutkannya tanpa nomor, misalnya "[gambar]", dan soalnya juga. Salin gambar itu saja, lalu tempel menggantikan "[gambar]". Yang dihapus saat dokumen Anda ditinjau, yang disembunyikan, dan komentarnya tidak ikut.

### Mengimpor paket

1. Di **Soal**, tekan **Lainnya** › **Impor paket**, atau **Impor paket** bila belum ada isinya.
2. Tekan **Pilih berkas**, lalu pilih paket QTI 3: berkas ZIP, paling besar 128 MiB. Paket QTI 1.2 atau 2 ditolak: ubah dulu menjadi QTI 3.
3. Tekan **Impor**. Paket besar perlu beberapa menit: biarkan halamannya terbuka.
4. "… isi sudah diimpor." mencantumkan **Isi paketnya**. Atau tidak ada yang disimpan, dan **Yang perlu diperbaiki di paketnya** menyebut **Berkas**, **Baris**, **Kolom**, dan **Yang salah** dari setiap kesalahan. Perbaiki paketnya di tempat paket itu dibuat, lalu impor lagi.

**… perlu diperiksa**, di atas isi lainnya, mencantumkan yang tersimpan tetapi tidak akan berfungsi: soal yang tidak bisa memberi poin kepada siapa pun, yang kuncinya memuat jawaban yang tidak bisa diberikan siapa pun, atau yang membawa kalkulator atau dokumen, yang tidak ditampilkan Provatia kepada peserta. Buka soalnya untuk membaca apa yang salah.

Yang dikatakan tes yang diimpor di akhirnya, misalnya siapa yang lulus, dibaca peserta di atas jawaban mereka, dan hanya bila ujiannya mengizinkan mereka membaca jawaban itu.

Bila tes yang diimpor mengurangi poin dengan aturannya sendiri, halaman sebelum mulai mungkin tidak menyebut apakah soal yang tidak dijawab mengurangi poin, atau, untuk aturan yang tidak lazim, bahwa ada yang mengurangi poin: beri tahu peserta sendiri.

**Apakah ini soal yang sama?** ditanyakan bila paketnya memuat nama, misalnya `q1`, yang di sini sudah dipakai untuk isi lain, sebab banyak penyusun menomori soalnya mulai dari 1. Belum ada yang diimpor. Bandingkan **Di paket** dan **Di sini**, lalu pilih:

- **Soal yang sama, dalam versi lain**, untuk paket yang sudah diperbaiki.
- **Soal lain, hanya namanya yang sama**, untuk paket dari orang lain, atau untuk mata pelajaran lain. Isi **Nama paket**, yang lalu berdiri di depan setiap nama di dalamnya. Untuk memperbaiki paket itu nanti, isi nama yang sama: Anda ditanya sekali lagi, tentang soal dengan nama itu, dan kali ini pilih bahwa soalnya sama. Untuk menemukan namanya, buka salah satu soal yang diimpor dengan nama itu, lalu baca **Pengenal QTI** di **Dokumen QTI**: `Raja-q1` adalah soal `q1` dari paket bernama "Raja". Spasi di dalam nama menjadi "-", dan nama yang diawali angka mendapat "_" di depannya.

Judul seperti "Soal 1" tidak menentukan: dua paket dengan mata pelajaran berbeda bisa sama-sama memakainya. Buka yang ada **Di sini**, lalu bandingkan dengan soal di paketnya. Yang dibuka tampil di tab baru, sehingga berkasnya tetap terpilih.

Pilihan yang salah mencampur keduanya: ujian lalu menawarkan soal orang lain sebagai perbaikan soalnya sendiri. Bila sebuah paket tidak bisa diberi nama, **Yang perlu diperbaiki di paketnya** menyebutkan di mana tesnya memanggil sebuah bagian dengan pengenal bagian itu sendiri.

Satu jawaban berlaku untuk seluruh paket. Dua tes dengan nama yang sama, misalnya `assessmentTest`, yang memakai satu soal bersama, tidak punya jawaban yang tepat: sebagai soal lain, soal itu tersimpan dua kali, dan perbaikan pada yang satu tidak sampai ke yang lain; sebagai soal yang sama, tes kedua menjadi versi baru dari tes pertama. Beri tes kedua nama sendiri di tempat paketnya dibuat, lalu impor paket itu: soal bersamanya tetap satu.

Paket yang diimpor lagi memberi versi baru kepada setiap soal yang berubah, juga bila hanya bacaan atau gambarnya yang berubah; soal lainnya tetap. Paket dengan bacaan yang berubah harus memuat semua soal tentang bacaan itu; soal yang tidak dimuat tetap memakai bacaan yang lama. Ujian [tetap memakai versi yang sudah diberikan kepadanya](#mengubah-tes).

**… kembali ke versi lama** muncul paling atas bila paketnya lebih lama daripada yang ada di sini: impornya membatalkan perubahan sesudahnya, misalnya kunci atau bacaan yang sudah dibetulkan. Tekan **Lihat versi …** untuk melihat versi yang digantikan, lalu ubah lagi bila perubahan itu benar.

### Menukar soal

Tes yang diimpor atau dibuat dari templat tetap memakai bagian, waktu, dan cara menilainya, dan menerima soal lain di tempat yang sudah ada.

1. Buka tesnya, lalu tekan **Tukar soal**.
2. Tekan **Tukar** di samping sebuah soal, cari soal lain, lalu tekan **Pakai**. Poinnya harus sama, juga untuk jawaban salah. Untuk soal yang sudah diperbaiki, di sana ada **Pakai versi …**.
3. **Kembalikan** memasang lagi soal yang tadinya ada di tempat itu.
4. Tekan **Simpan versi …**. Ujian yang sudah dibuat [tetap memakai versinya](#mengubah-tes).

Bacaan yang sudah diperbaiki disebut di atas tombol itu, dan versi yang Anda simpan memakainya, juga bila tidak ada soal yang ditukar. Kumpulan soal di tes itu tetap apa adanya. Bila tesnya memakai berkas dari paketnya, seperti gambar, atau terlalu besar, halamannya menyebutkan bahwa soalnya tidak bisa ditukar: ubah tesnya di tempat paketnya dibuat, lalu impor lagi.

### Pratinjau

1. Buka tes atau soal, lalu tekan **Pratinjau**. Inilah yang dilihat peserta; jawaban Anda tidak disimpan.
2. Jawab seperti peserta. Di akhir, "Anda sudah sampai di akhir." muncul.
3. **Mulai lagi** mengulang dari awal. Bila soalnya membaca nilai yang diberikan ujian, **Atur konteks**, lalu **Mulai**, mencoba nilai itu.

### Membuat tes dari templat

Templat berisi bagian, waktu, dan cara penskoran sebuah tes yang sudah dikenal, tanpa soalnya: soalnya dari Anda.

1. Di **Soal**, tekan **Tes baru**, lalu **Dari templat**. Cari menurut kelompoknya, atau isi satu kata seperti "Fisika", lalu buka templatnya. Templat dinamai menurut kegunaan tesnya, bukan menurut nama tesnya. **Skor perkiraan** menyebutkan skor yang tidak dihitung seperti di tes aslinya.
2. Isi **Judul tes**.
3. Tekan **Pilih soal** di samping sebuah subbagian. **Halaman petunjuk, sudah tersedia** tidak perlu Anda isi. Tambahkan **Soal** satu per satu, atau **Tambah semua … yang tampil**, tambahkan satu kumpulan utuh dari **Kumpulan soal**, atau tekan **Tempel soal**, yang memasukkannya ke subbagian ini setelah disimpan.
4. Baris di atasnya menyebutkan berapa poin yang sudah ada dari yang diminta, dan apa yang kurang. Bila subbagian punya **Tempat kosong**, tiap tempat diisi satu soal dengan poin yang disebutkan. Penilaian soalnya juga harus sama dengan subbagiannya: bila di subbagian tertulis "jawaban salah mengurangi 1 poin" atau "tiap pilihan bernilai 1 sampai 5 poin", soalnya harus begitu juga. Soal yang lain menyebutkan berapa yang harus diberikannya, di tempat tombol **Tambah**: buka soal itu di **Soal**, ubah poinnya, lalu kembali. Esai, atau soal dengan beberapa pilihan benar, tidak bisa dinilai seperti di sebagian subbagian: tambahkan soal lain. Tekan **Selesai**.
5. Tekan **Buat tes**. Bila ada yang kurang, halamannya membawa Anda ke sana.
6. Tes siap dipakai untuk [ujian](#menyiapkan-ujian), yang sudah punya skor kohort templatnya tanpa Anda isi. Soalnya masih bisa [ditukar](#menukar-soal).

Pilihan Anda tersimpan di browser ini, juga setelah ditutup, sampai Anda keluar. Untuk mengerjakan satu subbagian bersama rekan, atau di beberapa perangkat, [buat kumpulan soal](#memakai-soal-yang-sama-di-beberapa-tes) lalu tambahkan ke subbagian itu.

### Menyusun tes

1. Di **Soal**, tekan **Tes baru**, lalu **Dari nol**.
2. Isi **Judul tes**, dan **Batas waktu** bila ada, misalnya 100 atau 42:30.
3. Cari tiap soal menurut judulnya dan tekan **Tambah**, atau **Tambah semua … yang tampil**.
4. Urutkan dengan panah di samping tiap soal, atau dengan **Ke nomor tertentu**.
5. Tekan **Buat tes**.

Peserta lalu mendapat semua soal sesuai urutan ini, bebas berpindah soal, mendapat skor dari 100, dan hanya membaca skor itu di hasilnya. Dua baris di bawah soal menyebutkannya, dan bisa dibuka untuk mengubahnya:

| Di **Pengaturan soal** | Yang diatur |
|---|---|
| **Acak urutannya untuk tiap peserta**, **Sajikan sebagian saja: berapa** | Soal mana yang didapat tiap peserta, dan urutannya |
| **Peserta boleh menulis komentar** | Mereka bisa meninggalkannya di setiap soal |
| **Berapa kali tiap soal boleh dijawab**, **Setiap soal wajib dijawab lengkap** | Ditanyakan bila peserta membaca pembahasan setelah tiap soal: berapa kali mereka boleh menekan **Cek jawaban saya**, dan apakah itu, dan **Lanjut** bila soalnya berurutan, menunggu jawaban yang lengkap |

| Di **Pengaturan tes** | Yang diatur |
|---|---|
| **Cara peserta berpindah soal** | **Bebas**, atau **Berurutan** tanpa bisa kembali |
| **Skor tes** | **Dari 100**: 26 dari 35 poin menjadi 74,29. **Poin** menjumlahkan poinnya saja, yang diperlukan bila ada soal impor yang tidak menyebutkan poin tertingginya. Bila sebuah bagian lalu mengundi soal yang poinnya tidak sama, layar menyebutkan seberapa jauh nilai penuh para peserta berbeda |
| **Skor minimal untuk lulus, dari 100**, atau **Poin minimal untuk lulus** | Nilai ambang batas atau passing grade, misalnya 75. Peserta lalu membaca apakah mereka lulus |
| **Skor yang dilihat peserta** | **Totalnya**, **Total dan skor tiap bagian**, atau **Total dan skor tiap topik** soalnya. Tes dengan batas lulus juga bisa menampilkan **Hanya lulus atau tidaknya** |
| **Kapan peserta membaca pembahasan** | **Setelah tes** menyerahkannya pada ujian. **Setelah tiap soal** menampilkannya selama tes, saat peserta menekan **Cek jawaban saya**, yang tidak ada pada soal tanpa pembahasan |
| **Waktu paling cepat** | Sebelum itu peserta tidak bisa menyelesaikan tes |
| **Petunjuk** | Yang dibaca peserta bersama setiap soal |

**Tambah bagian** membagi tesnya. Tiap bagian punya judul, yang dilihat peserta, dan soalnya sendiri; **Ke bagian lain** di samping soal memindahkannya. **Pengaturan bagian** lalu menggantikan **Pengaturan soal**, dan memuat lebih banyak:

| Di **Pengaturan bagian** | Yang diatur |
|---|---|
| **Peserta tidak bisa kembali ke bagian sebelumnya** | Bagian ini baru terbuka setelah bagian sebelumnya selesai |
| **Batas waktu bagian** | Berapa lama peserta mengerjakannya |
| **Poin minimal untuk lulus bagian ini** | Yang poinnya kurang tidak lulus tes. Sebelum mulai, peserta membaca batas lulus tiap skor, dan bersama totalnya mereka membaca skor bagian ini |
| **Petunjuk** | Yang dibaca peserta bersama setiap soal di bagian itu |

### Mengubah tes

Buka tes yang disusun di sini dan tekan **Ubah**, lalu **Simpan versi …**. Pada tes yang diimpor atau dibuat dari templat, hanya [soalnya yang bisa ditukar](#menukar-soal).

Ujian yang sudah diterbitkan tetap memakai versinya, dengan batas waktu, urutan, dan petunjuknya, juga selama belum ada yang mulai. Halaman tesnya menyebut setiap ujian itu di **Ujian yang tetap memakai versi sebelumnya**:

| Yang Anda ubah | Yang perlu dilakukan |
|---|---|
| Penilaian, soal, atau bacaan | Administrator mengambilnya, seperti setelah [soal diperbaiki](#memperbaiki-soal) |
| Yang lain, misalnya batas waktu | Tekan **Buat ujian lain seperti ini**, dan terbitkan ujian baru itu. Tutup ujian yang pertama: halamannya lalu [memasukkan semua yang belum mengerjakannya ke ujian baru](#memasukkan-peserta-ke-ujian-lain) sekaligus, dengan kode baru |

### Memakai soal yang sama di beberapa tes

1. Di **Soal**, tekan **Lainnya** › **Buat kumpulan soal**. Isi **Judul kumpulan soal**, tambahkan soalnya, lalu tekan **Simpan kumpulan soal**.
2. Di sebuah tes, tekan **Tambah kumpulan soal**, lalu tambahkan.

Tes tetap memakai versi kumpulan soal saat tes itu dibuat. Setelah kumpulan soalnya diperbaiki, ubah dan simpan tesnya.

### Mengekspor atau menghapus

Pada tes atau soal, **Lainnya** › **Ekspor** mengunduhnya. **Lainnya** › **Hapus** menghapus yang sedang dibuka beserta semua versinya, setelah dipastikan; yang dipakai ujian, tes, kumpulan soal, atau soal tidak dihapus, dan halamannya menyebutkan apa yang memakainya. **Lainnya** › **Ekspor beberapa soal** di **Soal** mengekspor paling banyak 1.000 soal sekaligus. Satu ekspor paling besar 128 MiB: dari tes yang lebih besar, ekspor soal-soalnya dalam beberapa bagian.

### Merahasiakan soal sampai hari ujian

Penyusun soal dan administrator bisa membuka semua soal organisasinya, beserta jawaban yang benar. Bila hanya sedikit orang yang boleh tahu soalnya sebelum hari ujian, satu organisasi menulisnya, dan organisasi lain menyelenggarakan ujiannya. [Operator](operating.md#organisations) membuat keduanya; yang bekerja di keduanya punya satu alamat email untuk masing-masing.

1. Para penyusun soal menulis di organisasi pertama, dan menyusun tesnya di sana. Bila mereka tidak boleh tahu soal satu sama lain, setiap kelompok punya organisasi sendiri, dan tesnya disusun di organisasi tempat paket mereka diimpor.
2. Di organisasi kedua, yang tidak punya penyusun soal, daftarkan peserta dalam satu [grup](#peserta) jauh hari sebelumnya.
3. Menjelang hari ujian, buka tesnya di organisasi pertama, lalu tekan **Lainnya** › **Ekspor**. Berkasnya memuat semua soal beserta jawaban yang benar: serahkan seperti menyerahkan naskah soal cetak, dan hapus sesudahnya.
4. Di organisasi kedua, administrator [mengimpor paketnya](#mengimpor-paket), mencoba tesnya dalam [pratinjau](#pratinjau), lalu membuat ujiannya.

Bila sebuah soal bocor, **Pengaturan** › **Jejak audit** menyebutkan siapa yang pernah memegangnya, di setiap organisasi. Di **Yang dilakukan**, pilih **Membaca soal atau bacaan**, **Memulai pratinjau**, **Mengekspor konten**, atau **Mengimpor paket**. Orang yang membaca soal yang sama lagi dalam satu jam disebutkan sekali.

## Peserta

Pengawas, koordinator, dan administrator. Peserta didaftarkan satu kali, lalu bisa dimasukkan ke ujian mana saja.

| Untuk | Lakukan |
|---|---|
| Mendaftarkan banyak peserta | **Peserta** › **Masukkan daftar** menerima [daftar yang sudah ada di sekolah](#memasukkan-daftar-peserta) |
| Mengganti nama peserta yang nomornya sudah milik orang lain di sini | Halamannya menyebut mereka satu per satu sebelum dimasukkan, misalnya "Budi Santoso menjadi Siti Aminah". Centang **Ganti nama … peserta ini** hanya bila orangnya memang sama: semua hasil mereka lalu memakai nama baru. Bila bukan, beri mereka nomor lain, misalnya dengan tahun di depannya |
| Mendaftarkan satu peserta | **Tambah peserta**: isi **Nama** dan **Nomor**, misalnya nomor induk siswa, lalu tekan **Tambahkan** |
| Membedakan peserta dari beberapa sekolah | Awali setiap nomor dengan sekolahnya, misalnya `SMA1-0001`. Lalu ketik `SMA1-` di kolom pencarian **Peserta**, atau **Hasil** sebuah ujian, untuk melihat sekolah itu saja |
| Mengumpulkan satu kelas | **Grup** › **Grup baru**: isi **Nama**, tekan **Buat grup**, lalu **Tambah peserta** |
| Mengganti nama atau menghapus grup | Buka halaman grupnya. **Nama grup** mengganti namanya. **Lainnya** › **Hapus grup** menghapusnya, sedangkan peserta dan ujian mereka tetap ada |
| Memperbaiki nama atau nomor | Buka halaman pesertanya. Di **Nama dan nomor**, ubah, lalu tekan **Simpan**. Laporan skor yang memuat yang lama ditarik, lalu diterbitkan lagi |
| Memberi kebutuhan khusus, misalnya waktu tambahan atau teks lebih besar | Buka halaman pesertanya. Di **Kebutuhan khusus**, buka **Ubah kebutuhan khusus**, pilih yang dibutuhkan, lalu tekan **Simpan kebutuhan khusus**. Halaman itu lalu menyebutnya dalam satu baris, misalnya "Waktu tambah setengah, teks lebih besar". Bila salah peserta, tekan **Batalkan**. Setiap ujian yang dimulainya sejak itu mengikutinya, tetapi bila sebuah ujian memberinya **Waktu tambahan sendiri** untuk sebuah batas waktu, waktu itu yang berlaku, bukan waktu tambahan dari sini. Halaman itu menyebut setiap ujian seperti itu, dan setiap ujian yang mungkin menghentikan semua peserta sebelum waktunya habis: yang boleh mengubah pengaturannya bisa mengundurkan **Semua berhenti** |
| Menyiapkan ujian untuk peserta yang memakai pembaca layar | Pilih **Memakai pembaca layar** seperti di atas, menyala sejak awal: setiap rekaman yang biasanya mulai sendiri lalu menunggu sampai peserta menekan **Putar**. Waktu soal tetap berjalan, jadi beri juga waktu tambahan: berupa bagian dari waktunya, misalnya tambah setengah, karena tambahan menit saja tidak memperpanjang waktu bersiap dan berbicara untuk jawaban lisan, padahal detik-detik pertama waktu bersiap terpakai untuk ucapan pembaca layar. **Pembacaan nyaring** adalah dukungan lain, dengan suara dari browser, dan peserta hanya memakai salah satunya |
| Mengambil kebutuhan khusus dari sistem lain | Di **Kebutuhan khusus**, buka **Dokumen PNP**, lalu tambahkan berkas XML dari sistem itu, paling besar 64 KiB. Isinya menggantikan kebutuhan yang ada, dan halaman itu menyebut isi yang tidak ada di formulir. Isi itu tetap ada saat kebutuhannya Anda ubah |
| Menyiapkan ujian bagi peserta yang tidak bisa melihat gambar | Pilih tes tanpa soal yang meminta titik pada gambar, benda yang diletakkan di atasnya, atau coretan, yang bisa ada dalam tes hasil impor. Soal seperti itu bergantung pada penglihatan: pembaca layar menyebut letak kursor, bukan isi gambar di situ. Jenis soal di **Pada gambar** di editor ini punya nama untuk setiap tempatnya |
| Menyimpan foto satu kelas, bila foto disimpan | Beri nama setiap berkas dengan nomor pesertanya, misalnya `2027-0042.jpg`. **Peserta** › **Foto** › **Pilih foto** menerima paling banyak 500 sekaligus. Halaman itu menampilkan setiap wajah di atas sebuah nama, dan menyebut setiap berkas yang tidak ikut disimpan, dengan alasannya. Cocokkan, lalu tekan **Simpan … foto**. Di halaman pertama, **Belum punya foto** lalu menyebut peserta yang ujiannya belum ditutup dan belum punya foto |
| Menyimpan satu foto, atau menghapusnya | Buka halaman pesertanya. Di **Foto**, tekan **Pilih foto**, lalu **Simpan foto**, atau **Hapus foto** |
| Memberi seseorang salinan data tentang dirinya, sebagai administrator | Buka halaman pesertanya, lalu tekan **Lainnya** › **Unduh semua tentang orang ini**. Berkas ZIP itu memuat nama, foto, kebutuhan, apa yang terjadi di setiap ujian, serta jawaban, nilai, hasil, dan berkas yang diunggahnya. Hasil suatu ujian ikut termuat setelah dirilis. Baca isinya sebelum diserahkan: komentar penilai dan alasan yang ditulis staf ada di dalamnya |
| Menghapus peserta, sebagai administrator | Buka halaman pesertanya, tekan **Lainnya** › **Hapus semua tentang orang ini**, lalu pastikan. Foto, kode akses, catatan tentang orang itu, jawaban, nilai, hasil, dan laporan skornya ikut terhapus, dan ujian yang sedang dikerjakannya berakhir tanpa hasil. Skor dan peringkat peserta lain tidak berubah, begitu pula siapa yang termasuk dalam batas peringkat: peringkat tetap menghitung orang itu, tanpa nama, sehingga ada peringkat yang kosong di daftar hasil. [Skor kohort yang dihitung ulang](#mengeluarkan-peserta-dari-hasilnya), hitungan jawaban setiap soal sesudahnya, dan daftar hadir di berita acara tidak lagi menghitungnya |

### Memasukkan daftar peserta

1. Di **Peserta**, tekan **Masukkan daftar**, lalu **Masukkan daftar** sekali lagi, dan pilih berkas Anda, buku kerja Excel atau CSV. Setiap peserta perlu nomor dan nama, di kolom **Nomor** dan **Nama**, atau dengan sebutan yang biasa dipakai sekolah, misalnya "NIS", "NISN", "Nomor Peserta", dan "Nama Siswa". Kolom seperti "Kelas" atau "Rombel" memberi grupnya, dengan `;` di antara dua grup. Di atas kolom-kolom itu boleh ada judul, dan di sebelahnya boleh ada kolom lain. Bila belum punya daftar, **Unduh daftar kosong** memberi daftar untuk diisi. Nomor yang lebih dari 15 digit harus tersimpan sebagai teks: Excel hanya menyimpan 15 digit dari sebuah angka, dan menampilkannya sebagai "3,27301E+15". Baris seperti itu ditolak. Atur format kolomnya sebagai teks, lalu ketik atau tempel lagi nomornya. Lakukan hal yang sama untuk kelas seperti "7-1", yang dianggap tanggal oleh Excel. Periksa juga apakah nomor 16 digit atau lebih di berkas CSV berakhir dengan 0: angka itu bisa jadi pengganti digit yang hilang, dan halaman ini tidak bisa mengetahuinya.
2. Halamannya menampilkan beberapa baris pertama dan baris terakhir seperti yang terbaca, sehingga baris jumlah di bawah nama-namanya terlihat, beserta judul setiap kolom di berkas Anda, dan menyebut kolom yang tidak dibaca. Halaman itu juga menyebut berapa baris yang disembunyikan di berkas, misalnya oleh filter: baris itu ikut dimasukkan. Dari beberapa nomor, nomor dari sekolah dibaca lebih dulu daripada NISN. Bila yang dimaksud nomor lain, tulis "Nomor" di atasnya di berkas itu, lalu pilih berkasnya lagi. Dari buku kerja dengan satu lembar untuk setiap kelas, lembar pertama yang dibaca. Untuk memasukkan kelas berikutnya, pindahkan lembarnya ke urutan pertama, simpan, lalu pilih berkasnya lagi.
3. Halaman itu juga menyebut berapa peserta yang baru. Tombol di bawahnya memasukkan mereka.

Nomor yang sudah ada mendapat grup di barisnya dan keluar dari grup lain, juga yang Anda susun sendiri, dan tetap di grupnya bila daftarnya tidak memuat grup. Satu baris yang tidak diterima menahan seluruh daftar, seperti [pada staf](#memasukkan-daftar-staf).

## Menyiapkan ujian

Pengawas, koordinator, dan administrator. **Ujian** mencantumkannya di **Sekarang**, **Berikutnya**, dan **Selesai**, masing-masing dengan satu hal yang perlu dikerjakan berikutnya, misalnya **Selesaikan**, **Bagikan kode**, **Awasi ujiannya**, **Nilai**, atau **Rilis**. Ujian terbuka yang pesertanya masuk cukup dengan kodenya berada paling bawah di **Sekarang**, dengan **Bagikan kode** sampai peserta pertama masuk, lalu dengan **Hasil**-nya, kecuali bila sebuah kunci mungkin salah.

### Membuat ujian

1. Di **Ujian**, tekan **Ujian baru**, atau tombol N.
2. Lengkapi kalimat "Ujikan … kepada …, … pukul …, selama … . Yang dilihat peserta setelah dirilis: … ." Tekan **tes apa** lalu pilih tesnya; di bawah judulnya tertulis siapa yang membuatnya dan kapan, yang membedakan dua tes berjudul sama. Tekan **siapa** lalu centang satu grup atau lebih, atau tekan **Pilih semua … grup**. Bila grupnya sepuluh atau lebih, **Cari nama grup** menampilkan yang Anda maksud, misalnya "XII-". Bila belum ada grup, di sana ada tautan untuk memasukkan daftar peserta, yang membuat grupnya. Atau tekan **Pilih nanti**. Hari, jam, lama, dan yang dilihat peserta sudah terisi; tekan salah satunya untuk mengubah. Untuk ujian yang langsung dibuka, pilih hari ini sebagai harinya, dan **Sekarang** sebagai jamnya. Sebagai ganti lama, **Sampai akhir tanggal** menerima hari terakhir, misalnya untuk tes latihan yang dibuka berbulan-bulan. Di bawahnya tertulis sampai kapan peserta bisa mulai, dan apa yang mengakhiri tesnya bagi mereka. Bila tesnya tanpa batas waktu, centang "Hentikan semua …" di sana. Tanpa itu, ujian tetap terbuka sampai peserta terakhir selesai.
3. **Pengaturan lain** memuat sisanya, kecuali skor kohort; kebanyakan ujian tidak memerlukannya. Lihat [Pengaturan ujian](#pengaturan-ujian).
4. Tekan **Buat ujian**. Halaman ujiannya terbuka, "Belum terbit, jadi belum ada yang bisa masuk."

Isian Anda tetap ada selama halaman terbuka, dan muncul lagi bila Anda kembali. Selama belum terbit, ujian yang tidak jadi dipakai dihapus dengan **Lainnya** › **Hapus ujian** di halamannya.

### Memasukkan peserta

1. Di halaman ujian, tekan **Tambah peserta**, atau buka **Peserta**.
2. Untuk memasukkan banyak orang sekaligus, tekan **Unduh daftar kosong**, atau **Unduh daftar** bila sudah ada yang dimasukkan, tulis satu baris untuk setiap peserta, lalu tekan **Masukkan daftar** dan pilih berkas Anda, buku kerja Excel atau CSV. Kolomnya nomor, nama, ruang, dan yang diperlukan tesnya, misalnya "Nilai SKD", dengan `-` untuk peserta yang memang tidak punya. Daftar yang sudah ada di sekolah juga bisa dipakai, seperti [untuk mendaftarkan peserta](#memasukkan-daftar-peserta). Siapa yang belum terdaftar ikut didaftarkan. Kelas tidak dibaca di sini: agar bisa memilih satu kelas atau membagikan kodenya, masukkan juga berkas yang sama di **Peserta**. Bila ada baris yang perlu diperbaiki, belum ada yang dimasukkan, dan halamannya menyebut tiap baris. Bila ujiannya sudah punya ruang, halaman itu menyebut ruang baru di berkas Anda. Periksa apakah ada nama yang salah tulis: nama itu akan menjadi ruang tersendiri, yang dibuka pada jam ujiannya. Nama ruang yang hanya berbeda huruf besar atau spasi, misalnya "Lab 06" dan "lab 06", juga disebut, termasuk di berkas pertama Anda.
3. Untuk menambah orang yang sudah terdaftar, ketik awal nama atau nomor di kotak pencarian. Di **Belum terdaftar di ujian ini**, tekan **Tambah**, atau **Tambah semua … yang tampil**. **Tambah satu grup** memasukkan satu grup sekaligus.
4. Untuk memasukkan grup atau peserta ke suatu ruang, pilih **Ruang** di tempat Anda memilihnya, atau **Ruang lain** lalu ketik namanya. Ruang pertama sebuah ujian diketik, atau ditambahkan di [**Ruang**](#menyelenggarakannya-di-beberapa-ruang), oleh pembuatnya, oleh yang [ditugaskan](#menugaskan-ke-ujian-atau-ruang) di sana, atau oleh administrator. Di sana juga peserta yang belum punya ruang dibagi. Bila Anda hanya ditugaskan di satu ruang, ruang itu sudah terpilih, dan peserta di daftar Anda yang tidak diberi ruang juga masuk ke sana.
5. Tekan nama peserta untuk membuka halamannya di ujian ini, lalu **Simpan** yang Anda ubah:
   - **Ruang**;
   - **Bagian pilihan**, bila tesnya punya bagian yang dipilih tiap peserta. Bisa diubah sampai ia mulai;
   - skor dari luar yang ikut dihitung tes, misalnya "Nilai SKD". Administrator mengisinya, sebelum atau sesudah tes, dan hasilnya dihitung ulang. Untuk peserta yang memang tidak punya, misalnya yang tidak diwawancarai, centang **Tanpa …**, dengan nama skornya, di **Tidak punya skornya**: hasilnya tidak menunggu skor itu lagi. Daftar peserta menampilkannya di ujung baris, atau **Belum ada**. Setelah hasilnya dirilis, halaman itu meminta **Alasan perubahan**;
   - **Waktu tambahan sendiri**, dalam menit yang ditambahkan pada tesnya, atau pada bagian atau subbagian yang punya batas waktu sendiri. Menit ini menggantikan tambahan dari kebutuhan khususnya, juga bila tambahan itu lebih banyak, dan halamannya menyebutkan tambahan itu: waktu seorang peserta bisa ditetapkan aturan, misalnya SKD CPNS memberi peserta tunanetra 130 menit, bukan 100, sedangkan tambahan setengah akan memberinya 150. Bila semua mungkin sudah harus berhenti sebelum waktu itu habis, halamannya menyebutkannya setelah disimpan. Bila pengerjaannya sudah dimulai, tekan **Tambah waktu**, seperti di [Membantu satu peserta](#membantu-satu-peserta).

Bila masih ada yang belum punya skor yang diperlukan, daftarnya menyebut berapa, dan **Tampilkan mereka saja** menampilkan mereka. **Unduh daftar** memberi buku kerja berisi peserta yang sedang tampil. Isi atau betulkan skornya di sana, lalu **Masukkan daftar** lagi: halamannya menunjukkan yang berubah, dari berapa menjadi berapa, sebelum tombol di bawahnya mengubahnya. Bila sementara itu rekan mengubah salah satu peserta ini, tombolnya tidak mengubah apa pun, atau, bila pesertanya lebih dari 1.000, hanya yang ada sebelum seribu itu: halamannya menyebut berapa, dan menunjukkan apa yang kini akan diubah daftar itu. Sel yang kosong tidak mengubah apa pun.

Di halaman seorang peserta, **Keluarkan dari ujian ini** mengeluarkannya dari ujian yang belum terbit, dan menghentikan kodenya bila sudah terbit. **Masukkan kembali** memasukkannya lagi. Setelah ujian ditutup, peserta [dikeluarkan dari hasilnya](#mengeluarkan-peserta-dari-hasilnya).

### Pengaturan ujian

**Pengaturan** di halaman ujian mengubahnya. Yang tidak bisa diubah lagi ada di bawah yang lain, masing-masing dengan isinya: di "Yang tetap seperti saat diterbitkan" atau, setelah ujian ditutup, "Yang tetap seperti saat ditutup".

| Kelompok | Pengaturan | Gunanya |
|---|---|---|
| Paling atas | **Berapa kali tiap peserta boleh mengikuti** | Dari 1 sampai 10 kali |
| | **Dibuka**, **Tidak ada yang mulai setelah** | Yang sudah mulai mengerjakan sampai waktunya sendiri habis, sampai selesai bila tesnya tanpa batas waktu, atau sampai semua berhenti. Bila diubah setelah ujian terbit, kartu yang sudah dicetak masih menulis waktu yang lama: halaman ujiannya lalu menawarkan **Cetak lagi … kartu**. Bila akhirnya dimajukan, yang masih punya kesempatan mengerjakan lagi, atau belum memilih untuk mempertahankan atau membatalkan hasilnya, kehilangan itu: pengaturannya menulis berapa orang. Beri tahu mereka |
| | **Semua berhenti** | Mengakhiri semua pengerjaan pada satu waktu, berapa pun sisanya, termasuk waktu tambahan dan istirahat. Bila milik seseorang mungkin tidak cukup, halaman ujian menulisnya sampai ujian ditutup, beserta akhir yang cukup, juga bila waktu itu diberikan atau akhirnya dimajukan sesudah ujian terbit. Tanpa ini, ujian dengan tes tanpa batas waktu tetap terbuka sampai peserta terakhir selesai |
| | **Paling lama istirahat setiap peserta, dalam menit** | Untuk peserta yang [kebutuhan khususnya](#peserta) membolehkan istirahat. Tes berjalan lagi sendiri setelah menit itu habis. Kosongkan bila tidak dibatasi |
| **Safe Exam Browser** | **Dikerjakan di Safe Exam Browser** | [Kunci dan konfigurasinya](#mengerjakannya-di-safe-exam-browser), serta [kata sandi keluar](#kata-sandi-keluar) |
| **Penerimaan peserta** | **Siapa yang menerima peserta** | **Pengawas, yang memeriksa tiap peserta**, atau **Kodenya sendiri, saat dimasukkan** |
| | **Menit sampai token berganti** | Dari 5 sampai 120. Peserta hanya bisa mulai dengan [token](#token). Kosongkan bila tanpa token |
| | **Uji perangkat sebelum Mulai ujian** | **Tidak ada**; **Suara: peserta mendengar bunyi contoh**; atau **Suara dan mikrofon: peserta juga merekam suaranya dan mendengarnya diputar kembali**. Ujian baru dimulai dengan uji yang sesuai dengan tesnya |
| **Layar soal** | **Ujian baru bisa diakhiri setelah semua soal dijawab** | Sebelum itu, ujian berakhir pada batas waktu atau saat semua berhenti, bila ada |
| | **Sisa menit saat peserta diingatkan** | Waktu lalu tampil sendiri |
| | **Setiap peserta boleh menyalakan** | Dukungan dari [kebutuhan khusus](#peserta), dengan sebutan yang sama: **Teks lebih besar**, **Kontras tinggi**, **Pembacaan nyaring** atau **Memakai pembaca layar**, dan sisanya di **Dukungan lainnya**. Peserta baru bisa menyalakannya setelah soal pertama tampil, terlambat untuk rekaman yang mulai bersama soal itu |
| | **Setiap bagian dibuka dan ditutup pada waktunya sendiri** | Waktu untuk tiap bagian tes |
| **Penilaian** | **Siapa yang menilai tiap jawaban** | **Satu penilai** atau **Dua penilai**, dengan **Selisih terbesar kedua nilai** dan **Skor dari kedua nilai**. Bila selisihnya lebih besar, perlu orang ketiga dengan peran Penilai, yang memutuskan |
| | **Pilih penilainya** | Semua penilai menilainya, sampai administrator [memilih beberapa di antaranya](#memilih-penilai-sebuah-ujian) |
| **Hasil** | **Peserta melihat hasilnya** | **Setelah Anda merilisnya, sesudah ujian ditutup**, atau **Begitu mereka selesai**. Pengawas hanya bisa memilih yang kedua untuk latihan: **Kodenya sendiri, saat dimasukkan**, dan dengan pembahasan hanya bila ia juga penyusun soal |
| | **Peserta boleh membatalkan hasilnya** | Peserta mempertahankan atau membatalkannya begitu selesai, sampai ujian ditutup |
| | **Yang dilihat peserta setelah dirilis** | **tidak ada**, **skornya saja**, **skor dan jawabannya**, atau **skor, jawaban, dan pembahasannya**. Tes impor bisa saja tidak mengizinkan kunci jawabannya ditampilkan: layar lalu menyebutkannya |
| | **Peserta melihat kunci jawaban dan pembahasan** | Ditanyakan bila peserta melihat hasilnya begitu selesai: **Sesudah ujian ditutup**, atau **Bersama hasilnya**, hanya untuk latihan: yang sudah selesai bisa memberi tahu jawabannya kepada yang belum |
| | **Peserta membaca komentar penilai** | Bersama hasilnya, komentar dari setiap nilai yang menjadi dasar skornya. Dari dua nilai, itu yang lebih tinggi, atau keduanya bila sama atau bila rata-ratanya yang dipakai; setelah nilai ketiga, hanya komentar nilai itu. Komentar yang ditulis sebelum pilihan ini dicentang tidak pernah menyertainya |
| | **Peringkat**, **Peserta dalam batas peringkat lolos ke tahap berikutnya** | Memeringkat peserta dari semua ruang bersama, menurut paling banyak 5 skor, dan menandai batas peringkat. Daftar hasil menampilkan skor pertama di antaranya di samping setiap peringkat. Peringkat mengikuti setiap hasil baru dalam 30 detik, dan peserta yang skornya baru berubah tidak punya peringkat sampai saat itu. Ini peringkat sejauh ini, bagi staf dan peserta, sampai ujian ditutup dan semua hasil yang akan diperingkat sudah masuk, dan baru setelah itu terlihat siapa yang masuk batas peringkat. Peserta yang melihat hasilnya begitu selesai melihat peringkatnya sejauh ini bersamanya. Dari beberapa percobaan, yang terakhir menentukan peringkat, atau yang pertama bila peserta melihat pembahasan bersama hasilnya. Bila tesnya punya batas lulus, pilih **Lulus** di **Hanya hasil yang skor ini benar**: dengan **Hasil apa pun**, peserta yang tidak lulus pun bisa masuk dalam batas peringkat. Untuk peringkat di setiap formasi, buat satu ujian untuk setiap formasi |
| | **Terbitkan setiap hasil final sebagai laporan skor** | Laporan bertanda tangan yang diunduh peserta dan Anda [cetak](#mencetak-laporan-skor), yang dapat diperiksa siapa pun lewat nomornya. Jika judul ujian diubah, laporan yang sudah terbit ditarik, lalu diterbitkan lagi. Jika pilihan ini dimatikan, laporan itu tetap berlaku sampai ada isinya yang berubah |
| **Skor kohort** | **Ubah skor kohort** | Skor yang dihitung dari semua peserta setelah ujian ditutup, untuk administrator, atau pengawas yang juga penyusun soal. Tes dari templat sudah membawanya. Skor terstandar, misalnya di tryout UTBK, hanya membandingkan peserta satu ujian, tidak banyak berarti bila pesertanya kurang dari 30, dan jawaban yang sama mendapat skor lain di ujian lain: selenggarakan sesi yang ingin Anda bandingkan [dalam satu ujian](#menyelenggarakannya-di-beberapa-ruang). Kemampuan (theta), misalnya di TKA, hanya bergantung pada jawaban peserta itu sendiri, serta daya beda dan tingkat kesulitan yang dinyatakan setiap soal, tanpa tetapan 1,702: nilainya yang paling mungkin dari -4 sampai 4 menurut model logistik dua parameter, dengan sebaran awal normal di sekitar 0. Soalnya harus benar atau salah, tanpa poin sebagian. Untuk tes impor, pilih berkas JSON yang datang bersama tesnya: layar menampilkan skornya dan apa yang berubah sebelum Anda menekan **Pakai skor ini**. Contoh isi berkasnya: `[{"method": "standardised", "source": "PU_RAW", "mean": 500.0, "standard_deviation": 100.0, "target": "PU_STD"}]` |
| **Papan skor** | **Tampilkan papan skor** | Halaman umum berisi hasil yang sudah dirilis menurut nomor ujian, tanpa nama. Papan ini memerlukan hasil yang dilihat peserta **Begitu mereka selesai** |

Hanya administrator, atau pengawas yang juga berperan **Hasil**, yang mengizinkan peserta membatalkan hasil, menerbitkan laporan skor, dan menampilkan papan skor. Bagi yang lain, layar hanya menunjukkan keadaannya.

### Mengerjakannya di Safe Exam Browser

Safe Exam Browser, yang dipasang di setiap komputer, hanya menampilkan ujian kepada peserta, dan tidak ada yang lain.

1. Sebelum menerbitkan, centang **Dikerjakan di Safe Exam Browser** di pengaturan, lalu tekan **Simpan konfigurasi**.
2. Di satu komputer dari tiap jenis yang dipakai peserta, baca kunci berkas itu di "Exam": di Windows lewat SEB Configuration Tool, yang terpasang bersama browser itu, dan di Mac lewat pengaturan browser itu sendiri. Jangan simpan apa pun di sana, karena berkas yang disimpan ulang punya kunci lain.
3. Isi setiap kunci di **Browser Exam Key**, satu per baris. Tiap versi punya kunci sendiri, begitu juga browser untuk Mac, untuk Windows 32-bit, dan untuk Windows 64-bit. Kunci masih bisa ditambah sampai ujian ditutup. Jangan hapus kunci selagi ada yang mengerjakan di versinya: ujian mereka langsung dijeda, dan mereka hanya bisa lanjut di versi yang kuncinya tercantum, setelah Anda lanjutkan. Setelah tes atau uji perangkatnya diubah, simpan konfigurasi lagi dan baca kuncinya dari awal.
4. Pada hari ujian, buka berkas itu di setiap komputer sebelum peserta datang, lalu jawab yang ditanyakan saat pertama kali dibuka. Windows bisa menanyakan lokasi, yang boleh Anda tolak. Mac dua kali meminta mikrofon bila ujian merekam suara: izinkan dua-duanya.

Browser itu tidak terbuka di mesin virtual, dan di Windows juga tidak lewat Remote Desktop atau dengan layar kedua. Bila peserta membaca "Safe Exam Browser ini tidak dibuka untuk ujian ini.", buka berkas itu di komputernya. "Ujian ini tidak menerima versi Safe Exam Browser ini." berarti kuncinya belum diisi.

### Menerbitkan ujian

Penerbitan memberi setiap peserta kode akses. Setelah itu, sebagian pengaturannya tidak bisa diubah lagi.

1. Di halaman ujian, baca yang tertulis di bawah "Setelah terbit, ini tidak bisa diubah lagi". **Ubah pengaturan** memperbaikinya.
2. Tekan **Terbitkan untuk … peserta**.
3. Bila ujian ini memakai soal yang sama dengan ujian lain, layar menyebut ujian itu dan kapan dibuka, lalu bertanya sekali lagi. Soal yang dianulir di sana bermasalah: [perbaiki](#memperbaiki-soal) atau tukar dulu. Layar juga menyebut soal, bacaan, dan kumpulan soal yang sudah diperbaiki sementara tes ini masih memakai versi sebelumnya: tekan **Batal**, lalu **Pakai perbaikannya** di halaman ujian. Ujian ini lalu memakai versi baru tesnya. Bila tesnya diubah dengan cara lain sesudahnya, halaman itu menyebutnya juga: tekan **Pakai versi … tesnya**.
4. "Sudah terbit. Tiap peserta punya kodenya sendiri." muncul.

Bila sebuah bagian mengundi sebagian soalnya, dan poin soal-soal itu tidak sama, halaman itu lebih dulu menyebutkan misalnya "Nilai penuh tiap peserta berbeda, dari 18 sampai 23 poin." Peserta yang mendapat soal berpoin kecil tidak bisa mencapai nilai setinggi yang lain. Tekan **Hitung skor dari 100**, dan nilai penuh semua orang menjadi sama. Untuk ini Anda juga perlu peran Penyusun soal. Tingkat kesulitan soalnya tidak ikut disamakan: pisahkan soal mudah dan soal sulit di bagian masing-masing, lalu undi dari tiap bagian. Bila dicampur, undian menentukan siapa yang mendapat soal mudah, dan dengan begitu siapa yang lulus atau peringkatnya lebih tinggi. Halaman itu mengatakannya bila ada bagian yang mengundi soalnya dan ujiannya punya peringkat atau batas lulus, juga bila poin semua soal sama.

Soal yang ternyata salah masih bisa [diperbaiki](#memperbaiki-soal), sebelum harinya maupun sesudahnya.

Bila pesertanya belum ada, tekan **Terbitkan tanpa peserta**, misalnya untuk tes yang dijual [satu per satu](#menjual-tes-satu-per-satu).

Bila tesnya tidak bisa ditampilkan kepada peserta, layar menyebut sebabnya. Bila soal tesnya dipilih layanan lain, isi data layanan itu di **Mesin CAT**, lalu terbitkan lagi. Layanan itu tidak diberi tahu siapa yang pernah mengerjakan tesnya, jadi bisa saja memilih soal yang sama untuknya: untuk percobaan kedua, pakai tes dengan soal lain.

### Membuat ujian lain seperti ini

Di halaman ujian, **Lainnya** › **Buat ujian lain seperti ini** membuka ujian baru dengan pengaturan yang sama, misalnya untuk ujian susulan, ujian berikutnya dalam satu seri, atau pengganti ujian yang terbit dengan pengaturan keliru. Peserta, ruang, kode, dan jadwalnya tidak ikut disalin, begitu pula pilihan [penilainya](#memilih-penilai-sebuah-ujian). Yang dipakai adalah versi terbaru tesnya, dengan semua yang sudah [diperbaiki](#memperbaiki-soal) di dalamnya. Bila versi itu lain dari versi ujian pertama, formulirnya menyebutnya, dan **Pakai versi … tesnya** mengambil versi sebelumnya. [Skor terstandar](#pengaturan-ujian) kedua ujian itu tidak bisa dibandingkan. Bila soalnya lain, poinnya juga tidak: satu tes bisa lebih sulit, dan ambang lulus yang sama lebih sulit dicapai. Agar peserta susulan diperingkat bersama yang lain, beri mereka [ruang dengan jam yang lebih akhir](#menyelenggarakannya-di-beberapa-ruang) di ujian pertama, sebelum ujian itu ditutup.

### Menjual tes satu per satu

Tes latihan yang dijual dibuka sebelum ada pembelinya:

1. Buat ujian dengan **Sampai akhir tanggal** hari terakhir penjualan, dan di **Pengaturan** pilih agar peserta masuk dengan **Kodenya sendiri, saat dimasukkan**, lalu isi **Berapa kali tiap peserta boleh mengikuti**.
2. Agar pembeli langsung belajar darinya, pilih **Begitu mereka selesai**, **skor, jawaban, dan pembahasannya**, dan **Bersama hasilnya**, lalu centang **Peserta melihat peringkatnya**. Bila esainya dikoreksi penilai, centang juga **Peserta membaca komentar penilai**.
3. Di halaman ujian, tekan **Terbitkan tanpa peserta**.
4. Setiap ada pembelian, tambahkan pembelinya di **Peserta**, lalu kirim tautannya dari **Kode akses**. Ini bisa dilakukan sampai waktu di **Tidak ada yang mulai setelah**.

### Menyelenggarakannya di beberapa ruang

Satu ujian memuat semua ruang, tempat, dan sesi, dengan satu peringkat, satu papan skor, dan skor terstandar yang membandingkan semua pesertanya. Buka **Ruang** di halaman ujiannya:

1. Ketik **Nama ruang**, misalnya "Lab 1", atau "Bandung, sesi 1" bila perlu keduanya, lalu tekan **Tambah ruang**. Lanjutkan dengan yang berikutnya. Ruang yang disebut di daftar peserta Anda sudah ada di sana.
2. Tekan **Bagi … peserta**. Setiap ruang punya angka yang sudah terisi merata, dan mendapat peserta sebanyak itu menurut urutan di daftarnya. Bila kursi sebuah ruang lebih sedikit, ketik jumlahnya: sisanya terbagi ke ruang yang lain. Di bawahnya tertulis berapa yang tetap tanpa ruang, atau berapa kelebihannya. **Bagi … peserta** di sana memberi semuanya ruang sekaligus.
3. Tekan **Atur jam beberapa ruang**, isi kapan **Dibuka** dan **Tidak ada yang mulai setelah** pukul berapa, di dalam waktu ujiannya, lalu centang ruangnya, misalnya semua ruang satu sesi. Bila ruangnya sepuluh atau lebih, ketik bagian nama yang sama, misalnya "sesi 1", lalu tekan **Pilih semua … ruang**. Lanjutkan dengan sesi berikutnya. Untuk satu ruang, buka ruangnya dan isi jamnya di sana. Ruang tanpa jam memakai jam ujiannya, di setiap harinya: begitu ada ruang yang punya jam sendiri, daftarnya menyebut ruang mana yang belum. Bila kebutuhan khusus seorang peserta memberinya waktu lebih lama, daftar ruang menulis sampai kapan: mulai sesi berikutnya di sana setelah itu. Bila semua berhenti sebelum itu, majukan **Tidak ada yang mulai setelah** ruang itu, atau undurkan **Semua berhenti** di **Pengaturan**.
4. Centang **Pengawas**-nya. Mereka menangani setiap ruang tempat mereka dicentang, dan tidak menangani ruang lain. Ruang berisi peserta yang belum punya pengawas sendiri menonjol di daftar.
5. Cetak kartunya di [Kode akses](#kode-akses). Setiap kartu menulis kapan pesertanya datang, dan paling lambat mulai pukul berapa.

Bila ada peserta yang ditambahkan belakangan, halaman ujian dan daftar pesertanya menyebut berapa yang belum punya ruang, beserta jalan untuk membaginya.

| Bila | Lakukan |
|---|---|
| Nama sebuah ruang salah | Buka ruangnya, perbaiki **Nama ruang**, lalu tekan **Simpan**. Peserta dan pengawasnya ikut |
| Sebuah sesi dipindah | Tekan **Atur jam beberapa ruang**, lalu centang ruang-ruangnya. Untuk satu ruang, buka ruangnya, lalu ubah jamnya |
| Sebuah sesi batal | Buka ruangnya, lalu tekan **Bagi … pesertanya ke ruang yang lain**. Kodenya tetap berlaku, dan yang sudah mulai tetap di sana |
| Sebuah ruang tidak diperlukan | Tekan **Hapus** di barisnya |

Bila ujiannya sudah terbit, halamannya lalu menawarkan **Cetak lagi … kartu**. Semua ruang mendapat tes yang sama, jadi yang sudah selesai bisa memberi tahu yang datang belakangan.

## Kode akses

Pada ujian yang sudah terbit, tekan **Bagikan kode**, atau buka **Kode akses**. Layar menyebut alamat tempat setiap peserta memasukkan kodenya.

Peserta yang memakai perangkat sendiri memerlukan Chrome atau Edge 135, Firefox 136, Safari 16.4, atau versi yang lebih baru, dan di iPhone atau iPad iOS 16.4 atau yang lebih baru. Beri tahu mereka sebelum hari ujian, dan minta mereka membuka alamatnya di perangkat itu: halamannya harus meminta kode.

**Pembacaan nyaring** memakai suara dari perangkatnya, yang harus punya suara untuk bahasa tesnya. Bila tidak ada, peserta diberi tahu, dan tidak ada yang dibacakan. Suara yang diambil Chrome atau Edge dari jaringan tidak dihitung, karena soalnya akan terkirim ke pembuatnya. Di Windows, tekan tombol logo Windows, Ctrl, dan N, pilih untuk menambahkan suara, tekan "Tambahkan suara" di bawah "Kelola suara", lalu pilih bahasanya. Lakukan sebelum hari ujian di setiap komputer yang akan dipakai peserta tersebut.

| Untuk | Lakukan |
|---|---|
| Membagikan kartu login | Tekan **Cetak kartu**. Setiap kartu memuat nama dan nomor peserta, ujian dan waktunya, ruang, grupnya, kode, alamat, dan kode QR yang memasukkan kodenya sendiri; serta fotonya, bila foto disimpan. Bila ada foto atau kode QR yang gagal dimuat, halaman itu menyebut berapa kartu yang kekurangan sebelum mencetak: **Coba lagi**, atau **Tetap cetak** |
| Mengirim tautan kepada satu peserta, yang memasukkan kodenya sendiri | Tekan **Salin tautan** di barisnya |
| Menyimpannya dalam buku kerja Excel, masing-masing dengan grup peserta dan tautannya | Tekan **Unduh** |
| Membagikan kode satu kelas | Pilih kelasnya di **Grup**, dan **Tanpa grup** untuk peserta di luar semua grup. Halaman itu lalu hanya menampilkan, mencetak, dan mengunduh kode mereka |
| Memberi peserta kode baru, misalnya karena kodenya dilihat orang lain | Tekan **Ganti** di barisnya, lalu pastikan. Kode lama tidak berlaku lagi. Bila seseorang sudah mengerjakan dengan kode itu, layar memberi tahu: kalau itu bukan pesertanya, centang **Hentikan: itu bukan …**. Peserta melanjutkan dari sana dengan kode yang baru, jadi minta ia memeriksa jawaban orang itu, dan kembalikan menit yang hilang dengan **Tambah waktu**. Bila orang itu sudah mengumpulkan, daftarkan peserta di [ujian lain yang seperti ini](#membuat-ujian-lain-seperti-ini), dan [keluarkan](#mengeluarkan-peserta-dari-hasilnya) ia dari hasil yang ini |

## Pengawasan

Pengawas, koordinator, dan administrator, setelah ujian terbit. Di halaman ujian, tekan **Awasi ujiannya**, atau buka **Pengawasan**. Layar ini mengikuti ujian dengan sendirinya.

Judulnya menyebut siapa yang memerlukan Anda: "… orang menunggu Anda", atau, bila tidak ada, "… orang menunggu token". Setelah itu judulnya menyebut berapa yang belum datang, atau belum mulai, lalu **Semua berjalan baik**, dan terakhir **Semua sudah selesai**. Bila Anda melihat beberapa ruang, pilih ruang Anda di **Ruang**.

### Menerima peserta

Peserta yang memasukkan kodenya menunggu di bagian atas layar, yang paling lama di atas, dengan fotonya bila foto disimpan. Selama ada peserta lain yang perlu dilihat, yang menunggu ada di bawah mereka, di **Menunggu mulai**.

1. Cocokkan orangnya dengan nama, nomor, dan fotonya. "Tidak ada foto" berarti datanya memang belum berfoto. Bila tertulis "Foto gagal dimuat", tekan **Coba lagi**.
2. Tekan **Terima**, atau **Tolak**. Peserta yang ditolak bisa memasukkan kodenya lagi.
3. **Terima semua … orang** menerima semua yang tampil sekaligus.

Peserta lalu menekan Mulai ujian di layarnya sendiri, dan baru saat itu waktunya berjalan. Peserta yang pindah ke komputer lain memasukkan kodenya di sana, lalu muncul di **Periksa satu per satu** dengan "Sekarang di komputer lain. Jawabannya ikut pindah." Terima ia di sana. Bila Anda menjeda satu ruang dan pesertanya kembali di komputer lain, **Terima … orang yang dijeda** menerima mereka semua sekaligus.

Bagian atas halaman menyebutkan sampai kapan peserta bisa mulai. Yang belum Anda terima sampai saat itu tidak bisa masuk lagi, begitu juga yang sudah diterima tetapi belum menekan Mulai ujian. Ujian yang saat itu tidak dikerjakan siapa pun langsung ditutup, dan tidak bisa dibuka lagi. Bila perlu waktu lebih, mundurkan **Tidak ada yang mulai setelah** di **Pengaturan** sebelum saat itu.

### Membantu satu peserta

Tekan namanya, dari **Periksa satu per satu** atau dari **Semua peserta**, yang mencari siapa pun menurut nama, nomor, atau keadaannya.

| Untuk | Tekan | Lalu |
|---|---|---|
| Menghentikan waktunya sebentar | **Jeda** | **Batalkan** mengurungkannya selama beberapa detik. **Lanjutkan** membuatnya melanjutkan. Bila ia dijeda bersama yang lain, **Tetap jeda** membuatnya tetap dijeda saat yang lain lanjut |
| Menambah waktu | **Tambah waktu** | **Beri … menit**, atau **Menit lain** dan **Beri**. Bila waktu seluruh tes dan waktu satu bagiannya sama-sama berjalan, **Ditambahkan ke** memilih salah satunya. Tambahan waktu tidak bisa ditarik kembali |
| Memanggilnya kembali dari istirahat | **Akhiri istirahat** | Selama istirahat waktunya berhenti, dan peserta mengakhirinya sendiri. Tombol ini mengakhirinya untuk dia. **Lanjutkan** juga mengakhirinya, bila ia dijeda saat istirahat: istirahatnya hanya kembali bila seluruh ruang dilanjutkan |
| Mengakhiri ujiannya karena pelanggaran | **Akhiri ujiannya**, tulis apa yang dilakukannya, lalu pastikan | Berita acara, catatannya, dan hasilnya memuat alasan itu. Jawabannya sejauh ini tersimpan, tetapi yang ditulisnya selama tidak terhubung hilang: pertanyaan konfirmasinya menyebutkan sejak kapan ia tidak terhubung. Ia tidak mendapat laporan skor maupun peringkat, dan kodenya tidak memberi kesempatan lagi. Daftar hasil menampilkan "dihentikan karena pelanggaran" pada namanya. Bila penghentiannya keliru, pindahkan ia ke ujian lain dengan **Pindahkan ke ujian lain** di halamannya, sampai ujian ditutup, atau [nyatakan ia tidak melanggar](#menyatakan-peserta-tidak-melanggar), juga sesudahnya |
| Memindahkannya ke ujian susulan, misalnya karena sakit | **Pindahkan ke ujian lain** | Pilih **Ujian**, dan **Ruang** bila ujian itu punya beberapa, isi **Alasan**, lalu tekan **Pindahkan …**. Jawaban yang sudah tersimpan tetap ada, tetapi yang ditulisnya selama tidak terhubung hilang. Kode barunya ditampilkan: **Salin tautan**, atau cetak sebagai kartu. Bila ia selesai mengerjakan sesudah halaman itu Anda buka, halamannya mengatakannya dan belum memindahkannya, karena hasilnya akan ikut keluar dari ujian ini: tekan lagi bila ia tetap dipindahkan. Buat ujian susulan lebih dulu, atau minta administrator [menugaskan](#menugaskan-ke-ujian-atau-ruang) Anda di ujian susulan buatan orang lain |
| Mencatat kejadian | Di **Catat kejadian**, isi **Apa yang terjadi**, dan jamnya di bawah **Bila bukan baru saja** | Tekan **Catat**. Catatan tidak bisa diubah: tulis catatan lain untuk memperbaikinya |

**Semua yang terjadi** mencantumkan setiap langkah peserta, dari memasukkan kode sampai selesai, dan setiap skor dari luar tes yang diisikan untuknya, oleh siapa, dan alasannya, serta dari ujian mana skor itu terbawa, bila dari ujian lain.

Peserta yang muncul di **Periksa satu per satu** sebagai "menunggu mesin CAT selama …" belum mendapat soal berikutnya, karena layanan yang memilihnya gagal. Tidak ada yang perlu ditekan: beri tahu pengelola instalasi ini. Waktunya berhenti, layarnya mengatakan begitu, dan ujiannya berlanjut sendiri begitu layanan itu menjawab. Setelah 10 menit, subbagiannya [berakhir lebih awal](#bila-satu-subbagian-terpotong).

Peserta yang muncul di sana dengan "tidak terhubung sejak pukul …" sudah lebih dari satu setengah menit tidak mengirim apa pun: halamannya tertutup, atau komputernya mati atau terputus dari jaringan. Datangi mereka. Bila halamannya masih terbuka, biarkan terbuka: di sana ada jawaban yang ditulis sejak itu, dan begitu jaringannya kembali, halaman itu menyimpannya dan melanjutkan sendiri. Hanya bila halamannya sudah tidak ada, mereka memasukkan kode aksesnya lagi, di sana atau di komputer lain, lalu Anda menerimanya. Selama itu waktunya terus berjalan: gantilah dengan **Tambah waktu**. Berita acara menyebutkan dari pukul berapa sampai pukul berapa masing-masing tidak terhubung.

### Seluruh ruang

**Seluruh ruang** memuat **Jeda semua … orang**, **Lanjutkan semua … orang yang dijeda**, dan **Tambahan waktu untuk semua**, misalnya saat alarm kebakaran. Peserta yang sedang istirahat ketika semua dijeda kembali beristirahat begitu semua dilanjutkan, dengan sisa menit yang sama. Yang sedang ditulis atau direkam peserta saat Anda menjeda tersimpan dalam beberapa detik, dan ikut pindah ke komputer lain. Peserta yang sedang menjawab lisan boleh menjawab lagi dari awal, menggantikan yang terekam sampai saat itu: bila waktu bagian itu pendek, beri waktu untuk itu lewat **Tambah waktu**. Rekaman yang sedang didengarkannya berhenti, lalu berlanjut dari tempat yang sama setelah jeda, dengan sendirinya atau setelah ia menekan **Putar**. Yang sudah terdengar sampai saat itu tidak diputar ulang. Bila di layarnya masih tertulis "Perubahan terakhir Anda belum tersimpan.", biarkan halaman itu terbuka dan biarkan ia melanjutkan di sana: di komputer lain, perubahan itu tidak ada. Bila ada yang belum berhasil, "Ini belum berhasil untuk:" menyebut pesertanya.

Peserta yang dijeda sendiri tetap dijeda saat semua dilanjutkan, begitu pula ruang yang dijeda tersendiri saat seluruh ujian dilanjutkan. Layar lalu menyebutkan berapa orang yang tetap dijeda, dan setiap baris menyebutkan pukul berapa ia dijeda, oleh siapa, dan apakah sendiri, bersama ruangnya, atau bersama semua. **Lanjutkan** membuat satu orang melanjutkan. Bila tidak ada lagi yang dijeda bersama semua, **Lanjutkan semua … orang yang dijeda** membuat semua yang tampil sebagai dijeda di layar melanjutkan. Bila seorang dari Anda menjeda semua sementara yang lain melanjutkannya, yang menekan terakhir yang berlaku bagi setiap peserta.

**Tambahan waktu untuk semua** diberikan kepada yang sudah mulai. Yang mulai setelahnya mendapat waktu biasa: tambah waktunya satu per satu setelah ia mulai. Tambahan waktu tidak bisa ditarik kembali.

**Catat kejadian**, di sana dan di bawah **Yang dicatat**, menyimpan satu kali apa yang dialami semua orang, misalnya alarm itu: pilih ruangnya, atau **Seluruh ujian**, di **Siapa yang mengalaminya**. Berita acara dan riwayat setiap pesertanya memuatnya. Yang menyangkut satu peserta saja, catat pada peserta itu.

Selama Provatia atau jaringan Anda tidak menjawab, halamannya menulis "Halaman ini sedang tidak bisa diperbarui". Tidak ada yang perlu ditekan: halaman itu terus mencoba sendiri. Biarkan semua peserta melanjutkan, dengan halaman mereka tetap terbuka, yang menyimpan apa yang mereka tulis. Mana dari keduanya yang tidak menjawab, dan karena itu apakah waktu mereka berhenti, baru diketahui halaman itu sesudahnya.

"Provatia tidak dapat dihubungi", dengan jamnya, tampil di sini, di halaman ujian, dan di berita acara sesudah gangguan, atau sesudah jam server dimajukan. Jangan beri tambahan waktu untuk itu: waktu semua peserta yang sedang mengerjakan berhenti selama gangguan, dan akhir ujian yang sudah dekat ikut mundur. Gangguan yang tidak lebih dari 15 detik tidak ditulis di sini, dan detik-detik itu hilang dari waktu semua peserta; dari beberapa gangguan dalam 5 menit, hanya yang pertama begitu, dan yang kurang dari 6 detik. Halaman yang waktunya habis selama gangguan menulis bahwa menurut jamnya waktu habis sampai terhubung lagi dengan Provatia, paling lama sekitar setengah menit sesudah gangguan berakhir: jangan biarkan siapa pun pulang sebelum itu. Jika server dimatikan setiap malam atau jamnya dimajukan, dan akhir ujian tidak boleh mundur, kembalikan jamnya di **Pengaturan**. Jika ada yang tidak bisa mulai selama gangguan, periksa **Tidak ada yang mulai setelah** di **Pengaturan**: waktunya tidak selalu ikut mundur, dan masih bisa Anda mundurkan selama ujian belum ditutup. Sesudah itu mereka mengikuti [ujian lain](#memasukkan-peserta-ke-ujian-lain).

Bila administrator, atau siapa pun yang ditugaskan ke semua ruang, menjeda seluruh ujian, peserta yang belum mulai juga tidak bisa mulai, termasuk setelah peserta dilanjutkan satu per satu: layar menulis "Tidak ada yang bisa mulai sampai ujian dilanjutkan untuk semua." **Lanjutkan untuk semua** mengakhirinya, dan tombol itu ada pada mereka juga. Jeda satu ruang tidak menahan peserta yang sudah diterima dan belum menekan Mulai ujian, juga bila setiap ruang dijeda sendiri-sendiri: layar menyebutkan berapa orang yang masih bisa mulai. Minta mereka menunggu, atau minta administrator menjeda seluruh ujian.

Jeda itu tidak membuat siapa pun kehilangan kesempatan mulai. Waktu di **Tidak ada yang mulai setelah** mundur selama jeda berlangsung, kecuali masih lebih dari sehari lagi, dan tidak pernah melewati **Semua berhenti**. **Lanjutkan untuk semua** memberi tahu sampai kapan peserta bisa mulai. Ujian yang tidak dilanjutkan siapa pun, dan tidak lagi dikerjakan siapa pun, tertutup sendiri sehari setelah waktu itu. Sesudah jeda satu ruang saja, batas waktu mulainya tidak mundur karena ruang lain tetap berjalan. Periksa **Tidak ada yang mulai setelah**: Anda bisa memundurkannya sampai ujian ditutup.

Bila ujian memakai **Semua berhenti**, jeda dan tambahan waktu tidak menggesernya: layar menulis "Semua berhenti pukul …, juga yang dijeda atau diberi tambahan waktu." Bila akhir itu memotong batas waktu atau tambahan yang Anda berikan, layar menyebut untuk berapa peserta, dan di halaman seorang peserta, untuk siapa. Untuk menambah waktu semua orang, siapa pun yang boleh mengubah pengaturan seluruh ujian menekan **Ubah waktu berhentinya** di sampingnya, lalu mengisi waktu yang lebih akhir. Untuk menghentikan semua lebih awal, isi waktu paling cepat dua menit lagi: selama satu menit pertama, layar peserta mungkin masih menghitung mundur ke waktu yang lama.

Bila hanya jaringannya yang putus dan halamannya masih terbuka, tunggu sampai jaringannya kembali: yang ditulis sejak itu hanya ada di halaman itu, dan hilang bila pesertanya dipindahkan. Sebelum memindahkan peserta, mengakhiri ujiannya, atau menutup ujian, layar menyebutkan berapa orang yang tidak terhubung, termasuk yang dijeda.

Ruang yang tidak bisa melanjutkan, misalnya karena listrik padam, bisa mengikuti tes di hari lain:

1. Buat ujian susulannya. Bila orang lain yang membuatnya, minta administrator [menugaskan](#menugaskan-ke-ujian-atau-ruang) Anda di ujian itu, atau di ruang tujuannya: sebelum itu Anda tidak bisa memindahkan siapa pun ke sana. Lalu pilih ruang yang tidak bisa melanjutkan di **Ruang**.
2. Di **Seluruh ruang**, tekan **Jeda semua … orang**, lalu **Pindahkan mereka ke ujian lain**. Yang dijeda sudah tercentang. Hilangkan centang siapa pun yang tetap di sini, atau tekan **Pilih semua … orang**.
3. Isi ujian tujuan dan alasannya, seperti untuk satu peserta, lalu tekan **Pindahkan …**. Percobaan setiap orang berakhir dengan jawaban yang tersimpan sejauh ini, dan tidak bisa dilanjutkan. Waktu tambahan, bagian pilihan, dan skornya [ikut terbawa](#memasukkan-peserta-ke-ujian-lain).
4. Tekan **Cetak … kartu** untuk kode barunya. Siapa yang tidak dipindahkan disebut beserta sebabnya, misalnya karena sudah mengakhiri tesnya sebelum itu.

### Token

Dalam ujian yang memakai token, peserta hanya bisa mulai dengan token yang diumumkan pengawas. Token berganti setiap beberapa menit, sesuai pengaturan.

1. Koordinator membuka **Pengawasan** sejak 30 menit sebelum ujian dibuka, lalu menekan **Rilis token**.
2. Token tampil besar di **Token**, di layar setiap pengawas, dengan "Umumkan token ini. Token berganti pukul …".
3. Pengawas membacakannya. Token baru menggantikannya sendiri saat berganti.

Pengawas yang bukan koordinator membaca "Koordinator merilis token. Token tampil di sini setelahnya, untuk Anda umumkan."

### Kata sandi keluar

Dalam ujian yang dikerjakan di Safe Exam Browser, peserta keluar dari browser lewat tautan di halaman terakhirnya. Sebelum itu, browser meminta kata sandi keluar, yang hanya diketahui staf.

| Bila | Lakukan |
|---|---|
| Peserta harus pergi lebih awal, misalnya karena sakit | Tutup browser di komputernya, lalu ketik kata sandinya |
| Komputer mati di tengah ujian, dan browser terbuka dalam keadaan terkunci | Ketik kata sandinya, minta peserta memasukkan kodenya lagi, lalu terima ia. Di Windows, ini juga bisa terjadi pada ujian berikutnya di komputer itu: ketik kata sandi ujian tersebut |
| Peserta membaca bahwa Safe Exam Browser ini tidak dibuka untuk ujian ini | Browser itu terbuka untuk ujian lain. Tutup dengan kata sandi ujian tersebut, minta peserta memasukkan kodenya di browser biasa di komputer itu, lalu tekan **Buka Safe Exam Browser** di sana |
| Peserta membaca bahwa versi Safe Exam Browser ini tidak diterima | Tutup browser itu, lalu beri peserta komputer dengan versi yang sama seperti komputer acuan. Atau cari kunci yang dihitung versi ini di komputer itu, tambahkan ke **Browser Exam Key** ujiannya, lalu tekan **Coba lagi** |

1. Di **Kata sandi keluar**, tekan **Tampilkan kata sandi keluar**. Jejak audit mencatat siapa yang membacanya.
2. Ketik sendiri di komputer peserta, persis seperti tertulis, dengan tanda hubungnya. Tanda bulat selalu angka nol, dan tanda tegak selalu angka satu. Jangan bacakan: kata sandi ini sama untuk semua peserta ujian, dan tidak bisa diganti.
3. Tekan **Sembunyikan kata sandi keluar**.

## Penutupan dan berita acara

Ujian tertutup sendiri setelah tidak ada lagi yang bisa mulai dan yang mengerjakan. Bila tidak ada batas waktu yang mengakhiri tesnya, satu peserta saja bisa membuatnya tetap terbuka: setelah tidak ada lagi yang bisa mulai, halaman ujian menulis berapa yang masih mengerjakan, dan menawarkan **Tutup ujian**. Untuk menutupnya lebih awal, tekan **Lainnya** › **Tutup ujian** di halaman ujian. Di sana tertulis berapa orang yang masih mengerjakan, berapa yang masih bisa mulai, dan berapa yang masih bisa membatalkan hasilnya. Untuk peserta yang tidak terhubung, disebutkan sejak kapan: yang ditulisnya sejak itu hilang, jadi tunggulah mereka selama halamannya masih terbuka. Setelah Anda pastikan, ujian mereka langsung berakhir dengan jawaban yang tersimpan, hasil yang belum dibatalkan dipertahankan, dan ujiannya tidak bisa dibuka lagi. **Pengawasan** menampilkan "Ujian sudah bisa ditutup." begitu semua orang di semua ruang selesai, dan tidak ada lagi yang masih punya kesempatan mengerjakan, atau belum memilih untuk mempertahankan atau membatalkan hasilnya.

Setelah ujian ditutup, **Berita acara** di halaman ujian menampilkan siapa yang tidak ikut, **Daftar hadir**, **Kejadian**, termasuk subbagian siapa yang terpotong gangguan mesin CAT, dan **Tanda tangan**. Sebuah ruang punya berita acara sendiri begitu jamnya lewat dan semua di dalamnya selesai, selagi ruang lain masih mengerjakan: pengawasnya membukanya dari **Pengawasan**, atau dari halaman ujian, dan menandatangani untuk ruangnya saja. Berita acara seluruh ujian lalu memuat tanda tangan mereka.

1. Baca berita acaranya. **Cetak** mencetaknya.
2. Tekan **Tandatangani berita acara**. Nama Anda dan waktunya ditambahkan. Bila berita acara berubah setelah Anda membukanya, halaman menampilkan yang terbaru dan belum menandatanganinya: baca lagi, lalu tekan sekali lagi.
3. Tanda tangan bertuliskan "Tidak berubah sejak itu." sampai berita acara berubah, lalu "Berita acara sudah berubah sejak itu." Tandatangani lagi bila begitu.

Setelah ujian ditutup, mintalah agar data browser dihapus di setiap komputer yang juga dipakai orang lain. Bila peserta menutup halaman sebelum selesai, jawaban yang tidak sempat terkirim dan catatannya tetap ada di sana, dan yang sudah dihapus halaman masih bisa terbaca di berkas browser itu. Sebelum ujian ditutup, ini akan menghapus jawaban yang masih menunggu dikirim.

### Memasukkan peserta ke ujian lain

Setelah ujian ditutup, halamannya menyebutkan berapa peserta yang tidak ikut, beserta namanya: yang tidak datang, dan yang sudah memasukkan kode tetapi belum diterima atau belum mulai saat ujian ditutup. Di ujian itu tidak ada yang berubah, dan mereka mendapat kode baru untuk ujian yang lain.

1. Tekan **Masukkan ke ujian lain**, dan hilangkan centang pada yang tidak perlu dimasukkan. Pada yang tidak diterima masuk, halamannya menyebutkan bahwa kodenya sudah dimasukkan.
2. Tekan **Masukkan … peserta** di samping ujiannya. Ujian dengan tes yang sama ada di urutan pertama, beserta siapa di antara mereka yang sudah terdaftar di sana. Bila ujian itu punya beberapa ruang, pilih satu sesudahnya. Bila orang lain yang membuatnya, lengkap dengan ruang, administrator [menugaskan](#menugaskan-ke-ujian-atau-ruang) Anda di sana lebih dulu.
3. Tekan **Cetak … kartu**, atau **Salin tautan** di samping tiap kode. Ujian yang belum terbit memberi kodenya setelah diterbitkan.

Waktu tambahan, bagian yang dipilih peserta, dan skor dari luar ikut terbawa. Halamannya lebih dulu menyebut waktu tambahan sendiri yang ikut terbawa, karena di sana waktu itu menggantikan tambahan dari kebutuhan khusus, dan apa yang tidak dipakai tes di sana: tekan sekali lagi untuk melanjutkan.

**Buat ujian susulan baru** membuat ujian seperti yang pertama, lalu kembali ke daftar mereka.

## Penilaian

Penilai, selama ada jawaban yang menunggu. Penilai tidak melihat nama peserta. Namun, berkas yang diunggah peserta sampai kepada penilai apa adanya, dan bisa memuat nama pembuatnya.

1. Di **Penilaian**, tekan **Nilai** di samping ujiannya. Atau tekan nama ujiannya di sana, yang mencantumkan tiap soal dengan sisa jawabannya.
2. Jawaban pertama terbuka: soal, jawabannya, dan **Pedoman penilai**. Jawaban rekaman punya **Putar** dan **Jeda**.
3. Tekan nilainya, atau ketik tombolnya, atau isi di **Nilai Anda**. **Komentar** menambahkan alasan, dan menyebut kapan peserta membacanya: bersama hasilnya bila skornya berasal dari nilai ini, atau hanya bila meminta datanya.
4. Tekan **Catat …**, atau Enter. Jawaban berikutnya terbuka sendiri.

| Bila | Lakukan |
|---|---|
| Anda tahu jawaban ini milik siapa, misalnya dari tulisan tangannya | Tekan **Serahkan ke penilai lain** |
| Nilai yang Anda beri keliru | Tekan **Ubah** di samping "Terakhir Anda memberi 3.", dan jawabannya tampil lagi. Tekan nilai yang benar, lalu **Ubah … menjadi …**, atau kembali dengan **Tetap …**. Dari situ, jawaban sebelumnya dibuka dengan cara yang sama |
| Anda baru ingat kemudian bahwa sebuah nilai keliru | Di **Penilaian**, tekan nama ujiannya. **Nilai yang Anda beri** mencantumkan semuanya, yang terakhir di atas, dengan soal dan waktunya. Tekan soalnya, lalu ubah nilainya di sana. Ujian yang tidak menyisakan jawaban untuk Anda ada di bawah **Sudah Anda nilai** |
| Muncul **Nilai Anda sebelumnya** | Poin soalnya berubah sejak Anda menilai jawaban ini. Nilai Anda ditampilkan dengan poin tertingginya waktu itu, misalnya 8 dari 10. Beri nilai baru |
| Dua nilai terlalu jauh | Soalnya menampilkan **Putuskan**. Nilai Anda yang menentukan |
| Tertulis "… menunggu penilai lain." | Anda sudah menilainya. Nilai berikutnya diberikan orang lain |
| Tombol papan ketik mengganggu | Tekan **Matikan cara ini** |

Jawaban tetap pada Anda sampai waktu yang tertulis, "Untuk Anda sampai …". Nilai bisa Anda ubah sampai hasil dirilis, kecuali administrator sudah [mengoreksi skornya](#mengoreksi-skor) atau penilai ketiga sudah mulai memutuskan di antara dua nilai. Bila peserta membaca hasilnya begitu selesai, atau boleh membatalkannya, nilai yang sudah dicatat tidak bisa Anda ubah lagi, dan layar menyebutkannya sebelum itu. Administrator tetap bisa mengoreksi skornya.

### Memilih penilai sebuah ujian

Hanya administrator. Semua yang berperan **Penilai** menilai setiap ujian, sampai Anda memilih siapa yang menilai suatu ujian, misalnya guru mata pelajarannya.

1. Di [pengaturan](#pengaturan-ujian) ujiannya, atau di **Penilaian** pada halamannya, tekan **Pilih penilainya**. Ini bisa sebelum ujian, bisa juga selagi jawabannya dinilai.
2. Centang yang menilainya. Program yang menilai ada di bawah stafnya, sebagai "… (program)".
3. Tekan **Simpan**. Sejak itu hanya yang dicentang yang mendapat jawabannya, dan administrator, yang menilai setiap ujian.

Yang tidak lagi dicentang tidak mendapat jawaban lagi, dan nilai yang sudah diberikannya tetap berlaku. Bila semua centang dihapus, semua penilai menilainya lagi.

Yang dicentang lalu dinonaktifkan, atau tidak lagi berperan Penilai, tetap ada di sana dengan tulisan "Tidak bisa menilai lagi." Bila semua yang dicentang begitu, jawabannya menunggu administrator, dan halamannya menyebutkannya: centang orang lain.

Bila satu soal dinilai beberapa orang, **Penilaian** di halaman ujiannya mencantumkan mereka untuk Anda sebagai administrator di bawah soal-soalnya, juga setelah semua jawaban dinilai: berapa nilai yang diberikan masing-masing, rata-ratanya mulai dari 20 nilai, berapa kali ia memutuskan di antara dua nilai lain, dan berapa jawaban yang diserahkan ke penilai lain, di bawah rata-rata semua nilai. Tidak ada orang lain yang melihatnya. Kecuali bila dua orang menilai jawaban yang sama, selisihnya bisa kebetulan: pada beberapa puluh esai bernilai 10 poin, penilai yang sama ketatnya dapat berselisih satu poin. Baca dulu beberapa jawabannya sebelum berbicara dengan penilainya.

## Hasil

Administrator dan peran **Hasil**. Di halaman ujian, tekan **Hasil**. Bagian atasnya menyebut berapa yang siap dirilis, berapa yang belum final, dan berapa yang sudah dirilis.

Dengan peran **Hasil** saja, Anda membaca, mengunduh, merilis, [mengeluarkan peserta dari hasilnya](#mengeluarkan-peserta-dari-hasilnya), dan [menyatakan peserta tidak melanggar](#menyatakan-peserta-tidak-melanggar). Anda melihat skor dan nilai setiap soal dan, setelah ujian ditutup, soal dan jawaban di setiap hasil, tanpa kumpulan soalnya. Yang mengubah atau menghitung skor di bawah ini dikerjakan administrator.

### Merilis hasil

Ujian harus sudah ditutup. Tombolnya menghitung hasil yang sudah final; hasil yang masih menunggu nilai dirilis kemudian.

1. Periksa kuncinya. **Kunci yang perlu diperiksa** mendaftar setiap soal yang menurut jawabannya "Mungkin kuncinya salah" dan, bila kurang dari tiga, soal berikutnya: dulu yang jawaban salah terbanyaknya paling jauh di atas kuncinya, lalu yang paling jarang dijawab benar. Tekan soalnya untuk membacanya. [Buku kerjanya](#mengunduh-hasil) menunjukkan semua soal. Bila kuncinya salah, [betulkan](#memperbaiki-soal) dan [hitung ulang](#menghitung-ulang) dulu. Bila tidak ada jawaban yang benar, [beri semua orang poinnya](#menghitung-ulang). Dengan peran **Hasil** saja, baca soalnya di hasil seorang peserta yang mendapatnya, dan minta administrator mengerjakan selebihnya. Tepat setelah ujian ditutup, halamannya mengatakan bahwa jawaban sedang dihitung, lalu menampilkan daftarnya. **Kunci yang tidak diperiksa** menyebut berapa soal yang tidak bisa dinilai dari jawabannya, dan mengapa: sebuah kunci diperiksa setelah soalnya punya 30 jawaban yang sudah dinilai. Bila halamannya mengatakan bahwa ini mungkin kunci paket soal lain, bandingkan seluruh kuncinya dengan tesnya.
2. Tekan **Rilis … hasil**.
3. Dialognya lebih dulu menyebut soal yang dianulir di ujian lain, atau diperbaiki sejak ujian ini, tetapi belum di sini, masing-masing paling banyak tiga: tekan **Lihat dulu sebelum merilis**, yang mendaftar semuanya, lalu [hitung ulang](#menghitung-ulang) atau beri semua orang poinnya. Dengan peran **Hasil** saja, minta administrator mengerjakannya. Dialognya juga menyebut bahwa peserta langsung melihat hasilnya, dan rilis tidak bisa ditarik kembali. Bila ada yang [dicatat](#membantu-satu-peserta) tentang sebagian dari mereka, dialognya menyebut tentang berapa peserta, dan daftarnya tentang siapa. Dialognya juga menyebut berapa kunci yang diragukan, atau bahwa kuncinya belum diperiksa. Bila peserta melihat peringkatnya dan masih ada hasil yang belum diperingkat, dialognya menyebut berapa: peserta yang hasilnya Anda rilis melihat peringkat sejauh ini, dan belum ada yang membaca siapa yang masuk batas peringkat. Agar semua peserta langsung membaca peringkat finalnya, rilis setelah nilai terakhir masuk. Tekan **Rilis … hasil** lagi. Bila ada soal yang diperbaiki, kunci yang diragukan, catatan baru tentang salah satu dari mereka, atau salah satunya ditahan atau dikeluarkan selagi dialognya terbuka, belum ada yang dirilis: dialognya menyebutkan itu dan menampilkan keadaannya sekarang. Baca dulu, lalu tekan sekali lagi bila hasilnya tetap mau dirilis.

Untuk menahan sebuah hasil, misalnya yang masih diperiksa, tekan **Lainnya** › **Rilis sebagian saja** lalu hapus centangnya. Setiap hasil yang Anda hapus centangnya ditahan, dan dialognya menanyakan alasannya. Anda juga bisa membuka hasil peserta itu, sebelum ujian ditutup pun bisa, lalu menekan **Tahan hasil …**. Siapa pun yang membuka **Hasil** lalu membaca berapa yang ditahan, dan di samping masing-masing sejak kapan, oleh siapa, dan mengapa. Setiap rilis melewatinya, dan ujiannya tidak lagi menunggunya.

Untuk merilis hasil yang ditahan, tekan **Lainnya** › **Rilis sebagian saja**, centang hasilnya, atau semuanya dengan **Centang semua**, lalu rilis. Bila Anda merilis bergiliran, misalnya per kelas, tulis itu sebagai alasannya: yang belum dirilis ditahan sampai Anda mencentangnya. Bila seorang rekan menahan salah satunya setelah Anda membuka halamannya, dialognya menyebut namanya dan menanyakan apakah yang lain dirilis. Bila perilisan ditolak atau terputus di tengah jalan, halamannya mengatakan sebabnya dan berapa yang sudah dirilis: periksa lagi daftarnya, lalu rilis sisanya.

Bila pengaturannya **Begitu mereka selesai**, setiap hasil dirilis saat pesertanya selesai, dan tidak ada yang perlu menekan Rilis. Kuncinya lalu diperiksa selama ujian masih dibuka, paling sering sekali sehari, dan sekali lagi saat ujian ditutup. Begitu juga bila peserta boleh membatalkan hasilnya, karena mereka memilih berdasarkan skor yang mereka baca begitu selesai. Bila jawabannya menunjukkan bahwa sebuah kunci mungkin salah, **Ujian** menyebutnya di samping ujian itu: tekan **Periksa kuncinya** atau, selama pengawas masih memeriksa peserta yang masuk, buka **Hasil**-nya. Bila kuncinya salah, [betulkan soalnya](#memperbaiki-soal) dan [hitung ulang](#menghitung-ulang): hasil yang sudah dibaca ikut berubah. Bila kuncinya benar, tekan **Kuncinya benar** dan pastikan, karena ini tidak bisa dibatalkan, lalu soalnya hilang dari daftar. Soal yang diperbaiki sejak itu, atau dianulir di ujian lain, disebut di halaman ujian itu sendiri, seperti juga selama ujian masih dibuka: tekan **Lihat dan hitung ulang**.

Kunci yang diragukan tetap disebut setelah hasil dirilis, sampai Anda menghitung ulang atau menyatakan kuncinya benar. Setelah soalnya diperbaiki, barisnya menawarkan **Hitung ulang**.

### Mengunduh hasil

**Lainnya** › **Unduh hasil** menyimpan buku kerja Excel dengan tiga lembar:

| Lembar | Satu baris untuk setiap |
|---|---|
| **Hasil** | Percobaan: pesertanya, ruang dan grupnya, kapan mulai dan selesai menurut jam Anda, dengan zona waktunya di judul kolom, apakah dihentikan karena pelanggaran, dan setiap skor tes. Selama peringkatnya belum final, judul kolomnya "Peringkat sejauh ini", dan **Dalam batas peringkat** kosong. Peserta yang tidak mengerjakan juga punya baris, dengan status **Tidak hadir** atau **Ditolak** dan tanpa skor |
| **Soal** | Soal: berapa yang membukanya, berapa yang benar, apa yang dijawab, dan [apa yang mungkin salah dengannya](#menilai-soal) |
| **Jawaban** | Soal yang didapat seorang peserta: jawabannya, kuncinya, dan poinnya, sebelum dibobot oleh tes |

Nama berkasnya, dan judul kolom paling kanan di lembar **Hasil**, menyebutkan kapan diunduh: setelah skor berubah, terlihat berkas mana yang lebih baru.

Peserta yang dikeluarkan dan hasil yang dibatalkan hanya ada di lembar **Hasil**. Dengan peran **Hasil** saja, soal dan jawabannya ada di sana setelah ujian ditutup, dan sebelum itu hanya poinnya.

Isi lembar **Jawaban** adalah huruf atau kata-kata pilihan yang dipilih; jawaban untuk beberapa isian berurutan seperti dalam teksnya, dipisahkan `;`. Jika sebuah ujian punya jutaan jawaban, atau sangat banyak jawaban panjang, atau jika jawabannya tidak bisa dibaca, berkas Excel itu hanya berisi **Hasil**. Halamannya lalu memberi tahu, dan **Unduh jawaban** menyimpan semua jawaban sebagai tabel.

### Menilai soal

Lembar **Soal** menghitung percobaan pertama setiap peserta, karena di percobaan berikutnya mereka mungkin sudah tahu jawabannya. Untuk soal dengan paling sedikit 30 jawaban yang diketahui benar atau salahnya, **Perlu dilihat** menyebut yang pertama berlaku dari ini:

| Tulisannya | Berlaku bila | Lalu |
|---|---|---|
| Mungkin kuncinya salah | Sebuah jawaban salah lebih sering dipilih daripada kuncinya, dan mereka yang benar rata-rata mendapat bagian poin yang lebih kecil di semua soal lain daripada yang salah, atau kurang dari 5 orang. Bila soalnya tidak punya satu pilihan yang benar: tidak ada yang benar, atau, kecuali soalnya dipilih mesin CAT, mereka yang benar mendapat bagian yang lebih kecil itu, dengan paling sedikit 5 orang di masing-masing. Jawaban dihitung sesudah ujian ditutup dan sesudah hitung ulang, jadi catatan ini bisa lebih lama daripada hasil yang ditarik atau peserta yang dihapus sesudah itu | Bandingkan **Kunci** dengan **Yang dijawab**. Bila kuncinya salah, [betulkan](#memperbaiki-soal) dan [hitung ulang](#menghitung-ulang). Bila soalnya tidak punya jawaban atau punya dua, [beri semua orang poinnya](#menghitung-ulang) |
| Mungkin terlalu sulit | Kurang dari 3 dari 10 orang benar | Periksa kuncinya, dan apakah soalnya jelas menyebut apa yang ditanyakan |
| Mungkin terlalu mudah | Lebih dari 9 dari 10 orang benar | Biarkan skornya. Soal itu hampir tidak membedakan peserta: ubah sebelum dipakai lagi |

**Benar (%)** tidak menghitung peserta yang nilainya masih ditunggu, dan bagian poin tidak menghitung soal yang **Poin tertinggi**-nya kosong, seperti sebagian soal impor. Kuncinya diperiksa setelah ujian ditutup, dan lagi setelah setiap hitung ulang; bila hasil dirilis begitu peserta selesai, atau peserta boleh membatalkannya, juga sekali sehari selama ujian masih dibuka. Sebelum itu judul kolomnya **Perlu dilihat (kunci belum diperiksa)**. Jawaban peserta yang membatalkan hasilnya ikut dipakai untuk memeriksa kunci, meski tidak ada di lembar ini.

Baca soalnya sebelum mengubah apa pun. Dalam simulasi, sebagian besar kunci yang salah ditemukan, tetapi tidak semua, jadi lihat juga soal yang mungkin terlalu sulit. Beberapa kunci yang benar ikut disebut karena kebetulan, lebih banyak bila pesertanya sedikit atau tesnya sulit.

### Mencetak laporan skor

Bila ujian itu menerbitkan laporan skor, **Lainnya** › **Unduh laporan skor** menyimpan satu berkas untuk dicetak satu sisi: satu halaman untuk setiap laporan, urut nomor ujian. Bila ujiannya memakai beberapa ruang, **Laporan skor dari** membatasinya pada satu ruang. Setiap laporan terbit dalam satu menit setelah hasilnya dirilis.

Halaman-halaman pertama mencantumkan siapa yang belum punya laporan, beserta alasannya, misalnya "Belum dirilis" atau "Tidak mengerjakan". "Ada huruf yang tidak bisa dicetak" berarti nama atau judulnya memakai huruf selain Latin, Yunani, Kiril, Arab, Jepang, atau Korea, misalnya huruf Thai. Tulislah dengan huruf Latin, lalu laporan baru terbit dengan nomor lain. Sebelum itu, laporannya tetap terbaca di halaman laporan lewat nomornya.

### Membaca satu hasil

Tekan nama seorang peserta. Halamannya menjawab peserta yang bertanya tentang skornya, dari atas ke bawah:

1. **Yang dibaca peserta**: skor-skornya, masing-masing dengan nilai penuhnya, dan peringkatnya, bila peserta melihatnya, dengan aturan batas peringkatnya dan apakah ia termasuk di dalamnya, atau di luarnya berapa pun peringkatnya karena tidak punya skor yang disyaratkan. Untuk peserta yang dikeluarkan tertulis bahwa ia membaca bahwa ia tidak lagi terdaftar, dan skornya tercantum di bawahnya hanya untuk Anda. Skor yang masih ditunggu tertulis begitu. Skor terstandar menyebutkan cara menghitungnya dari poin peserta itu sendiri, dengan rata-rata dan simpangan baku semua yang dibandingkan, misalnya "Dihitung sebagai 500 + 100 × (1 − 6,3898305085) ÷ 2,6038885469", sehingga Anda dapat menghitungnya ulang bersama peserta.
2. **Bagaimana hasil ini terjadi**, yang terbaru di atas: siapa yang merilisnya, siapa yang menghentikan ujiannya karena pelanggaran atau menyatakan peserta tidak melanggar, setiap nilai, koreksi, skor dari luar tes, dan hitung ulang, dengan siapa yang mengisi, mengubah, atau memintanya, alasannya, dan perubahan skornya, lalu kapan peserta selesai, dan dengan versi tes yang mana. Skor yang Anda isi sebelum ujian tercantum di dekat selesainya, saat skornya masuk ke hasil. Nilai yang diubah penilainya tertulis tidak dihitung. Hitung ulang menyebutkan apa yang menggantikan apa, misalnya "Soal 5 “Planet”: versi 2 menggantikan versi 1", dan batas lulus yang berubah, dari berapa menjadi berapa: tekan versinya untuk membacanya. Perubahan yang sampai ke hasil sekaligus, misalnya dua hitung ulang yang diminta dalam beberapa detik, tercantum bersama, masing-masing dengan siapa, kapan, dan alasannya, dan di bawahnya perubahan skor dari semuanya: yang mana yang mengurangi atau menambah poin tidak bisa dibedakan di sana. Skala baru skor kohort, misalnya setelah **Hitung ulang** ditekan di **Skor kohort**, juga tercantum di sana, dengan siapa yang memintanya dan alasannya, serta rata-rata, simpangan baku, dan jumlah pesertanya sebelum dan sesudahnya. Skala itu memperhitungkan setiap nilai, skor dari luar tes, peserta yang dikeluarkan, dan hitung ulang sejak skala sebelumnya. Hanya administrator yang membaca nama staf lain di sini: dengan peran lain, Anda membaca nama Anda sendiri, dan "Seorang rekan" untuk yang lain.
3. **Soal**: masing-masing dengan jawaban peserta, jawaban yang benar, dan poinnya. Soal yang tidak pernah dibuka juga ada di sana, sehingga poinnya pas dijumlahkan. Bila tes memberi bobot pada soalnya, seperti IELTS Writing yang menghitung Task 2 dua kali, yang tampil di sini adalah poin sebelum bobot itu. Tekan sebuah soal untuk melihatnya seperti yang dilihat peserta.

Bila ujian itu menerbitkan laporan skor, **Unduh laporan skor** di samping namanya menyimpan laporan yang dipegang peserta, untuk dicetak.

### Mengisi skor yang belum masuk

Mesin CAT dari tes adaptif menghitung jawaban terakhir setelah peserta selesai, biasanya dalam sedetik. Sampai saat itu hasilnya bertuliskan "Menunggu skor tes", dan tidak dirilis. Bila skornya tidak kunjung masuk, tanyakan kepada pengelola mesin itu, lalu buka hasilnya. Di **Skor yang belum masuk**, isi skornya dan tekan **Isi skor ini**, atau tekan **Tiadakan** bila memang tidak ada. Peserta lalu membaca "Tidak ada skor", juga untuk skor yang dihitung darinya, dan tidak punya peringkat atau laporan skor bila skor untuk itu tidak ada. Untuk skor dari tahap sebelumnya, misalnya "Nilai SKD", tekan **Isi di halaman peserta** di situ.

Setelah itu, **Ubah** di samping skornya memperbaiki yang salah. Bila hasilnya sudah dirilis, halamannya juga meminta alasan perubahannya: yang mempertanggungjawabkan hasil itu membacanya di **Bagaimana hasil ini terjadi**.

### Bila satu subbagian terpotong

Mesin CAT yang gagal selama 10 menit mengakhiri subbagiannya lebih awal, dan peserta melanjutkan sisanya. Skornya menyusul begitu mesin itu menjawab lagi, atau setelah [Anda isi](#mengisi-skor-yang-belum-masuk). Daftar hasil menampilkan "terpotong gangguan" pada namanya, hasilnya dan [berita acara](#penutupan-dan-berita-acara) menyebut subbagian itu, dan peserta membaca bahwa sebagian ujiannya berakhir lebih awal karena gangguan. Bila ia perlu mengerjakan lagi, [buat ujian lain seperti ini](#membuat-ujian-lain-seperti-ini) sebelum merilisnya.

### Mengoreksi skor

Untuk banding yang diterima, pada soal yang dinilai penilai. Di halaman hasil, tekan soalnya, lalu **Koreksi skor …**. Isi **Skor baru** dan **Alasan**, lalu tekan **Koreksi skornya**. Nilai dari penilai tetap tercatat. Hasil yang sudah dirilis langsung berubah. Pada skor yang dihitung dari semua peserta, hanya skor peserta itu yang berubah setelah ada hasil yang dirilis.

Peringkat peserta lain bisa ikut berubah, begitu pula siapa yang masuk batas peringkat. Halaman setiap peserta yang posisinya berubah menyebut kapan, begitu juga daftar hasil, dengan "posisi berubah …", atau "peringkat atau batasnya berubah …" bila ada batas peringkat, dan halaman hasilnya.

### Mengeluarkan peserta dari hasilnya

Untuk kecurangan atau kekeliruan yang baru diketahui setelah ujian ditutup, baik hasilnya sudah dirilis maupun belum.

1. Di halaman hasilnya, tekan **Keluarkan …**. Layarnya menyebutkan apa saja akibatnya.
2. Isi **Alasan**, lalu tekan **Keluarkan …**.

| Yang melihat | Yang terbaca sejak itu |
|---|---|
| Peserta itu, dengan kodenya | Bahwa ia tidak lagi terdaftar, dan diminta bertanya kepada pemberi kode. Sampaikan sendiri apa yang terjadi: alasannya tidak ditampilkan kepadanya |
| Siapa pun yang memeriksa laporan skornya | Bahwa laporan itu ditarik |
| Peserta lain | Peringkat mereka tanpa peserta itu, jadi yang di bawahnya naik, dan kapan posisinya berubah |
| Staf | "Dikeluarkan sejak …" di halaman hasilnya, dengan nama dan alasannya, juga di [berita acara](#penutupan-dan-berita-acara) ujian, yang tanda tangan sebelumnya lalu bertuliskan "Berita acara sudah berubah sejak itu." |

Skor yang dihitung dari semua peserta tetap seperti semula. Agar peserta itu tidak ikut dihitung juga, administrator membuka **Skor kohort** di halaman ujian, lalu menekan **Hitung ulang**. Ini menetapkan skala baru, sehingga skor dan peringkat yang sudah dirilis bisa berubah, begitu pula siapa yang lulus. Bila sudah ada hasil yang dirilis, halamannya menyebutkan berapa, dan menanyakan alasannya: siapa pun yang mempertahankan sebuah hasil membaca kata-kata Anda di **Bagaimana hasil ini terjadi**.

**Masukkan kembali …** di halaman hasilnya membatalkannya, dan juga meminta alasan. Laporan skornya lalu bernomor baru.

### Menyatakan peserta tidak melanggar

Untuk peserta yang ujiannya dihentikan karena pelanggaran, dan ternyata tidak bersalah, kapan saja sesudahnya.

1. Di halaman hasilnya, yang bertuliskan "Dihentikan karena pelanggaran.", tekan **Nyatakan … tidak melanggar**. Layarnya menyebutkan apa saja akibatnya.
2. Isi **Alasan**, lalu tekan **Nyatakan … tidak melanggar**.

Ujiannya lalu dihitung seperti ujian yang berakhir saat penutupan, dengan jawabannya sampai saat itu: ia mendapat peringkat, yang di bawahnya turun, dan laporan skornya terbit bila ujian itu memberi laporan. Waktunya tidak dikembalikan. Peserta yang memerlukan waktunya dipindahkan ke ujian lain, sampai ujian ditutup.

[Berita acara](#penutupan-dan-berita-acara) mencantumkan keduanya, penghentian dengan alasannya dan "… dinyatakan tidak melanggar" dengan alasan Anda, begitu pula **Bagaimana hasil ini terjadi**. Tanda tangan sebelumnya lalu bertuliskan "Berita acara sudah berubah sejak itu."

### Menghitung ulang

Untuk kunci jawaban, tabel konversi, bobot, atau batas lulus yang salah.

1. [Perbaiki soalnya](#memperbaiki-soal) atau [tesnya](#menyusun-tes), atau impor paketnya yang sudah diperbaiki.
2. Tekan **Hitung ulang** di halaman soalnya, atau buka ujiannya, lalu **Hasil** › **Lainnya** › **Hitung ulang**.
3. **Berubah sejak ujian ini** mendaftar apa saja yang punya versi lebih baru, dengan apa yang berubah, waktu penyimpanannya, dan siapa yang menyimpan. Tekan **Hitung ulang** di sebelahnya, lalu isi alasannya: siapa pun yang menjawab peserta membacanya di setiap hasil.

Bila sebuah pembahasan ditambahkan atau dihapus, barisnya ikut menyebut penskoran, karena penskoran soal juga menentukan kapan pembahasannya tampil. Hal itu saja tidak mengubah skor.

Bila teks atau pilihan sebuah soal berubah, yang sudah mulai menjawabnya dengan bunyi yang lama. Untuk salah ketik yang diperbaiki, itu tidak apa-apa. Bila dulu tidak ada jawaban yang benar, tekan **Buka soalnya** saja, lalu beri semua orang poinnya. Jawaban benar yang tidak ada di soal peserta tidak dapat dipakai sama sekali.

"Ini kembali menjadi versi 1" bukan perbaikan: ada yang mengembalikan soalnya, atau mengimpor paket yang lama. Periksa jawaban benarnya sebelum menghitung ulang dengannya. Bila sebuah versi pernah dipakai di sini sampai diganti oleh penghitungan ulang, barisnya juga menyebut siapa yang memintanya, kapan, dan alasannya.

"Semua peserta di sini sudah diberi poinnya" ada di sebelah soal yang Anda anulir lalu diperbaiki. Biarkan saja, kecuali poinnya memang mau diambil kembali: hitung ulang dengannya menilai semua orang dengan jawaban benarnya yang baru.

"Tidak ada yang dihitung ulang: ini sudah berubah sejak Anda membacanya" muncul bila rekan Anda menghitung ulang, atau memberi semua orang poinnya, selagi Anda mengisi alasan. Layarnya menyebut siapa dan alasannya. Tanyakan dulu kepadanya sebelum menekan **Hitung ulang** lagi.

[Bacaan](#memperbaiki-soal) punya tombol **Pakai bacaan yang sudah diperbaiki**. Bila yang baru dari sebuah impor hanya gambar, suara, atau gaya, **Hitung ulang** memberikannya kepada yang mulai dari sekarang: yang sudah mulai tetap memakai yang lama, dan tidak ada skor yang berubah. Tes dapat dipakai bila hanya itu, penskoran, soal yang diperbaiki, dan bacaan yang diperbaiki yang berubah. Bila tidak, barisnya menyebutkan apa lagi yang berubah. Batas lulus tidak dapat dihapus dari ujian yang dimulai dengan batas lulus: agar semua lulus, beri tes batas yang dicapai semua orang, misalnya 0, lalu hitung ulang dengan itu. Soal yang poinnya berubah ikut bersama tesnya: [ubah tesnya](#menyusun-tes) agar memakai soal yang sudah diperbaiki, lalu hitung ulang dengan tes itu.

Soal yang tidak punya jawaban benar dianulir, dan tidak perlu versi baru:

1. Di halaman soalnya, tekan **Semua dapat poinnya** di sebelah ujiannya.
2. Jendelanya menyebutkan berapa orang mendapat berapa poin. Isi alasannya, lalu tekan tombol pertama. Bila rekan Anda sudah menghitung ulang dengan versi lain sementara itu, poinnya belum diberikan, dan jendelanya menyebut versi itu serta poinnya: tanyakan kepadanya apakah kunci versi itu benar sebelum Anda menekan lagi.

Ini hanya mengubah satu ujian itu. **Berubah sejak ujian ini** lalu menyebut soalnya di setiap ujian lain yang memakainya, dengan alasannya: tekan **Buka soalnya** untuk memberi semua orang poinnya di sana juga.

Semua yang mendapat soal itu mendapat poinnya, apa pun jawabannya, juga yang tidak pernah membukanya. Peringkat, skor baku, dan kemampuan membandingkan peserta satu sama lain: yang menjawab soal itu dengan benar bisa turun di sana, sebab yang lain kini mendapat poinnya juga. Skor yang dihitung mesin CAT [tidak ikut berubah](#bila-skornya-dari-mesin-cat). Yang masih mengerjakan mendapatnya setelah selesai. Setiap hasil lalu menyebutkan siapa yang memberikannya, kapan, dan mengapa. Nilai dari penilai [dikoreksi](#mengoreksi-skor) dengan tangan. Jangan pakai soal itu lagi di tes berikutnya.

Hasil yang sudah dirilis ikut berubah. Sebuah nilai dihitung selama soalnya bernilai poin yang sama seperti waktu dinilai. Bila poinnya lain, misalnya 5 dan bukan 10, semua nilainya menunggu, juga yang 5 atau kurang: 5 dari 10 itu setengah, 5 dari 5 itu penuh. Layar menyebutkannya sebelum Anda menekan: "12 jawaban dinilai dengan poin tertinggi 10, sedangkan versi ini dinilai dengan poin tertinggi 5." Jawaban itu menunggu penilai lagi, dan sampai dinilai, pesertanya tidak punya skor dan peringkat. Bila poinnya keliru, perbaiki lalu hitung ulang lagi: nilai dengan poin tertinggi 10 kembali dihitung, dan yang diberikan di antaranya menunggu.

Bila sebuah esai harus dihitung lebih kecil tanpa dinilai lagi, biarkan poinnya, lalu perbaiki bobotnya di dalam tes, kalau tesnya diimpor dengan bobot.

"Menghitung ulang: … dari … selesai." menunjukkan kemajuannya. Sampai selesai, setiap hasil ujian itu bertuliskan "Menunggu dihitung ulang". Pesertanya membaca bahwa skornya sedang dihitung ulang, juga yang sudah pernah membaca skornya, dan tidak ada yang bisa dirilis atau diunduh. Setelah itu **Hasil** menyebutkan berapa skor dan peringkat yang berubah. Tekan untuk membaca milik siapa saja, dengan skor dan peringkat sebelum dan sesudahnya, mulai dari yang tidak lagi lulus dan yang kini lulus, beserta jumlahnya, dan **Unduh yang berubah** untuk menyimpan daftarnya: hitung ulang berikutnya menggantinya. Bila sesudahnya sebuah nilai, pengeluaran peserta, atau penghitungan skor kohort mengubah sebuah baris, tertulis "Sudah berubah lagi": tekan namanya untuk melihat yang berlaku sekarang.

Peserta yang skornya tetap bisa berganti peringkat, karena peserta lain bergeser. Hasil batal yang skornya berubah bertuliskan "Dibatalkan oleh peserta", dan tetap batal sampai pesertanya mempertahankannya: ia mungkin memilih berdasarkan skor lama, jadi beri tahu bahwa kode yang sama kini menampilkan skor barunya dan bisa dipakai mempertahankan hasil itu kapan saja. Setelah itu hasilnya dirilis seperti yang lain. Pada ujian dengan skor kohort, daftarnya muncul setelah skor itu dihitung lagi, dalam semenit.

Sampai saat itu hasilnya bertuliskan "Menunggu skor kohort", dan skor lainnya, seperti nilai total dan wawancara, tetap tertera. Ini berlanjut selama ada jawaban yang menunggu penilai lagi, atau bila skornya tidak dapat dihitung: **Skor kohort** di halaman ujian menyebutkan alasannya, dan apa yang perlu dilakukan. Bila semua peserta menunggu karena satu hasil tidak punya skor yang menjadi dasarnya, isi skor itu, atau [keluarkan pesertanya](#mengeluarkan-peserta-dari-hasilnya): skor kohort dihitung dalam semenit.

**Hitung ulang**, baik untuk ujian maupun untuk skor kohort, ditolak selama ada peserta yang sudah punya skor kohort setelah rilis pertama tetapi skor yang menjadi dasarnya tidak ada, misalnya nilai wawancara yang kemudian diisi **Tanpa …**: skor kohort semua peserta lain akan ikut berubah. Halamannya mengantar ke hasil itu. Isi skornya, atau [keluarkan pesertanya](#mengeluarkan-peserta-dari-hasilnya), lalu ulangi.

Beberapa soal hasil impor tetap memakai skor lama, begitu juga [yang dihitung mesin CAT](#bila-skornya-dari-mesin-cat). **Hasil** lalu menyebutkan "Hitung ulang menyisakan skor lama di … hasil."

1. Tekan **Tampilkan yang ini saja**, lalu tekan nama pesertanya. Soalnya menyebutkan versi mana yang tidak menilainya, dan alasannya.
2. Bila skornya salah, tekan **Perbaiki …**, ubah soalnya sampai dapat menilainya, lalu hitung ulang. Hanya nilai dari penilai yang dapat [dikoreksi](#mengoreksi-skor) dengan tangan.

| Soalnya | Skor lama siapa yang tetap | Versi yang menilainya |
|---|---|---|
| Memberi petunjuk di antara percobaan | Peserta yang mencoba lebih dari sekali, karena hanya jawaban terakhir yang disimpan | Tidak memberi petunjuk di antara percobaan, dan menilai semua peserta dari jawaban terakhirnya |
| Menampilkan angka yang berbeda bagi tiap peserta | Peserta yang akan melihat angka lain dengan versi itu | Menampilkan angka yang sama, dan hanya memperbaiki penskorannya |
| Punya jawaban yang tidak dapat dibaca saat ujian berakhir | Peserta itu, yang belum punya skor untuk soal tersebut | Tidak ada. Tekan **Perbaiki …**, lalu **Semua dapat poinnya**. Ini tidak bisa untuk soal impor yang menjumlahkan poin dari penilai dengan poin dari pilihan jawaban, atau yang poinnya diberikan oleh tesnya sendiri: hasilnya tetap tanpa skor, dan pesertanya perlu mengikuti ujian lain |

#### Bila skornya dari mesin CAT

Pada tes adaptif, mesin CAT menghitung skor seperti kemampuan dari jawaban dengan poinnya saat ujian. Bila Anda memperbaiki kunci atau memberi semua orang poin sebuah soal, poin soal itu berubah, tetapi kemampuannya tidak. Peserta yang jawabannya dinilai keliru oleh kunci lama bisa saja lulus atau gagal karenanya.

1. Di **Hasil**, tekan **Tampilkan yang ini saja**, lalu tekan nama pesertanya. Di bawah skor seperti itu tertulis "Skor ini masih skor sebelum hitung ulang."
2. Minta pengelola mesin itu menghitungnya lagi. Ia memerlukan tesnya, yang Anda [ekspor](#mengekspor-atau-menghapus), dan poin setiap soal yang didapat peserta, dari hasilnya atau, untuk beberapa peserta, dari lembar **Jawaban** di [buku kerja](#mengunduh-hasil).
3. Tekan **Ubah** di samping skornya, isi yang baru, lalu tekan **Isi skor ini**. Isi juga bila skornya tetap sama, supaya keterangan itu hilang.
