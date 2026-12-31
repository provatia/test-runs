//! What the tool's pages say, in each language they speak, and which of
//! them a user reads.

use axum::http::{HeaderMap, header};
use sqlx::Type;

/// A language the pages speak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Type)]
#[sqlx(type_name = "text")]
pub(crate) enum Locale {
    /// English, also for a user whose languages are no other of these.
    #[sqlx(rename = "en")]
    English,
    /// Indonesian.
    #[sqlx(rename = "id")]
    Indonesian,
}

impl Locale {
    /// The language's tag (BCP 47), for the `lang` of a page.
    pub(super) const fn tag(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Indonesian => "id",
        }
    }

    /// The language that `tag`, such as `id-ID`, names by its primary
    /// subtag, if the pages speak it.
    pub(super) fn of_tag(tag: &str) -> Option<Self> {
        let primary = tag
            .split(|character: char| !character.is_ascii_alphanumeric())
            .next()?;
        [Self::English, Self::Indonesian]
            .into_iter()
            .find(|locale| primary.eq_ignore_ascii_case(locale.tag()))
    }

    /// The language that the `Accept-Language` of `headers` prefers of those
    /// the pages speak (RFC 9110, section 12.5.4); English when it names
    /// none. A range's weight is its parameter `q`, whose name is
    /// case-insensitive (section 12.4.2).
    pub(super) fn accepted(headers: &HeaderMap) -> Self {
        let ranges = headers
            .get(header::ACCEPT_LANGUAGE)
            .and_then(|accepted| accepted.to_str().ok())
            .unwrap_or_default();
        let mut preferred = (Self::English, 0.0);
        for range in ranges.split(',') {
            let (tag, parameters) = range.split_once(';').unwrap_or((range, ""));
            let weight = match parameters.trim().split_once('=') {
                Some((name, weight)) if name.eq_ignore_ascii_case("q") => {
                    weight.parse().unwrap_or(0.0)
                }
                _ => 1.0,
            };
            if let Some(locale) = Self::of_tag(tag.trim())
                && weight > preferred.1
            {
                preferred = (locale, weight);
            }
        }
        preferred.0
    }
}

impl Locale {
    /// How many attempts a learner has completed.
    pub(super) fn taken(self, count: u32) -> String {
        match (self, count) {
            (Self::English, 1) => "You have completed this once.".to_owned(),
            (Self::English, _) => format!("You have completed this {count} times."),
            (Self::Indonesian, 1) => "Anda sudah mengerjakan ini sekali.".to_owned(),
            (Self::Indonesian, _) => format!("Anda sudah mengerjakan ini {count} kali."),
        }
    }

    /// How many more attempts, at least one, a learner may complete.
    pub(super) fn left(self, count: u32) -> String {
        match (self, count) {
            (Self::English, 1) => "You may take it once more.".to_owned(),
            (Self::English, _) => format!("You may take it {count} more times."),
            (Self::Indonesian, 1) => "Anda masih boleh mengerjakannya sekali lagi.".to_owned(),
            (Self::Indonesian, _) => format!("Anda masih boleh mengerjakannya {count} kali lagi."),
        }
    }
}

/// Defines [`Text`] with what each of its variants says in each language.
macro_rules! texts {
    ($($name:ident: $english:literal, $indonesian:literal;)*) => {
        /// Something a page says.
        #[derive(Debug, Clone, Copy)]
        pub(crate) enum Text {
            $(#[doc = $english] $name,)*
        }

        impl Text {
            /// What it is in `locale`.
            pub(super) const fn in_locale(self, locale: Locale) -> &'static str {
                let (english, indonesian) = match self {
                    $(Self::$name => ($english, $indonesian),)*
                };
                match locale {
                    Locale::English => english,
                    Locale::Indonesian => indonesian,
                }
            }
        }
    };
}

texts! {
    // Titles, and what the page of a completed attempt says.
    NotOpened: "The assessment cannot be opened", "Asesmen tidak dapat dibuka";
    AssessmentCannotBeLinked: "The assessment cannot be linked", "Asesmen tidak dapat ditautkan";
    Assessment: "Assessment", "Asesmen";
    NoneLeft: "No attempt is left.", "Kesempatan Anda sudah habis.";
    Closed: "The assessment is closed.", "Asesmen ini sudah ditutup.";
    ScoreReplaced:
        "If you take it again, the new score replaces the one in the gradebook, even if it is lower.",
        "Jika Anda mengerjakan lagi, skor yang baru menggantikan skor di buku nilai, walaupun lebih rendah.";
    ScoreAwaited:
        "Your answers are still being marked. If you take it again, only the new score goes to the gradebook.",
        "Jawaban Anda masih dinilai. Jika Anda mengerjakan lagi, hanya skor yang baru yang masuk ke buku nilai.";
    SeeAnswers: "See your answers", "Lihat jawaban Anda";
    TakeAgain: "Take it again", "Kerjakan lagi";
    SessionEnded: "This session has ended", "Sesi ini sudah berakhir";
    Launching: "Launching", "Meluncurkan";
    Returning: "Returning to the learning platform", "Kembali ke platform pembelajaran";
    ChooseAssessment: "Choose an assessment", "Pilih asesmen";

    // The refusals of a login, a launch, or a deep linking request.
    Failed: "The tool failed. Try again in a moment.", "Alat ini gagal. Coba lagi sebentar lagi.";
    PlatformNotRegistered:
        "The learning platform is not registered with this tool. Ask its administrator to register it.",
        "Platform pembelajaran ini belum terdaftar di alat ini. Minta administratornya mendaftarkannya.";
    PlatformAmbiguous:
        "The learning platform has several registrations with this tool, and its login names no client identifier. Ask its administrator to keep one of them.",
        "Platform pembelajaran ini memiliki beberapa pendaftaran di alat ini, dan permintaan masuknya tidak menyebutkan pengenal klien. Minta administratornya menyisakan satu.";
    PlatformNoLongerRegistered:
        "The learning platform is no longer registered with this tool. Ask its administrator to register it again.",
        "Platform pembelajaran ini tidak lagi terdaftar di alat ini. Minta administratornya mendaftarkannya lagi.";
    NotKeptHere:
        "This browser holds no record of the launch. Launch again from the learning platform. If that fails, allow cookies for this tool, or open the link in a new tab.",
        "Browser ini tidak menyimpan catatan peluncuran ini. Luncurkan lagi dari platform pembelajaran. Jika tetap gagal, izinkan cookie untuk alat ini, atau buka tautannya di tab baru.";
    NoLoginWaiting:
        "No login is waiting for this launch. Launch again from the learning platform.",
        "Tidak ada proses masuk yang menunggu peluncuran ini. Luncurkan lagi dari platform pembelajaran.";
    TooManyLaunches:
        "Too many launches are under way. Launch again in a few minutes.",
        "Terlalu banyak peluncuran sedang berlangsung. Luncurkan lagi beberapa menit lagi.";
    PlatformUnreachable:
        "The learning platform cannot be reached to check the launch. Launch again in a moment.",
        "Platform pembelajaran tidak dapat dihubungi untuk memeriksa peluncuran ini. Luncurkan lagi sebentar lagi.";
    LaunchInvalid:
        "The launch is not valid. Launch again from the learning platform.",
        "Peluncuran ini tidak sah. Luncurkan lagi dari platform pembelajaran.";
    LinkNotBound:
        "This link leads to no assessment yet. A teacher can choose one in the learning platform.",
        "Tautan ini belum terhubung dengan asesmen. Pengajar dapat memilihnya di platform pembelajaran.";
    ChoiceNotHeld:
        "This tool no longer knows the assessment chosen for this link. A teacher can choose it again in the learning platform.",
        "Alat ini tidak lagi mengenali asesmen yang dipilih untuk tautan ini. Pengajar dapat memilihnya lagi di platform pembelajaran.";
    AnonymousLaunch:
        "An anonymous launch cannot take the assessment. Sign in to the learning platform, and open the link again.",
        "Peluncuran tanpa identitas tidak dapat mengerjakan asesmen. Masuk ke platform pembelajaran, lalu buka lagi tautannya.";
    AssessmentClosed:
        "The assessment is closed, so it can no longer be taken. Ask your teacher if you still have to take it.",
        "Asesmen ini sudah ditutup, jadi tidak dapat dikerjakan lagi. Tanyakan kepada pengajar jika Anda masih harus mengerjakannya.";
    NothingPresented:
        "This assessment has no part for you. Tell your teacher, who can link another.",
        "Asesmen ini tidak memiliki bagian untuk Anda. Beri tahu pengajar, yang dapat menautkan asesmen lain.";
    AssessmentNotStarted:
        "The assessment cannot be started now. Launch again in a moment.",
        "Asesmen tidak dapat dimulai sekarang. Luncurkan lagi sebentar lagi.";
    AssessmentNotRead:
        "The assessment cannot be read now. Launch again in a moment.",
        "Asesmen tidak dapat dibaca sekarang. Luncurkan lagi sebentar lagi.";
    NoLongerAllowed:
        "This tool may no longer open the school's assessments. Tell your school's administrator.",
        "Alat ini tidak lagi diizinkan membuka asesmen sekolah ini. Beri tahu administrator sekolah Anda.";
    LearnerLinks:
        "A learner cannot link an assessment. Ask your teacher to link it.",
        "Pelajar tidak dapat menautkan asesmen. Minta pengajar menautkannya.";
    NoResourceLinkAccepted:
        "The learning platform accepts no resource link here, the only content this tool links. Open the tool where an activity or an assignment is added.",
        "Platform pembelajaran tidak menerima tautan sumber di sini, padahal hanya itu yang dapat ditautkan alat ini. Buka alat ini di tempat aktivitas atau tugas ditambahkan.";

    // The details of a link, and the picker.
    SeenAfterAttempt: "What a learner sees after an attempt", "Yang dilihat pelajar setelah mengerjakan";
    SeesNothing: "Nothing", "Tidak ada";
    SeesResponses: "The questions and their responses", "Soal dan jawabannya";
    SeesSolutions:
        "The questions, their responses, and the correct responses if the test allows them",
        "Soal, jawabannya, dan jawaban yang benar jika diizinkan tesnya";
    AttemptLimit: "Attempts a learner may complete", "Berapa kali pelajar boleh mengerjakan";
    AttemptLimitOrNone:
        "Attempts a learner may complete; empty for no limit",
        "Berapa kali pelajar boleh mengerjakan; kosongkan jika tanpa batas";
    NoLimit: "No limit", "Tanpa batas";
    FindByTitle: "Find by title", "Cari menurut judul";
    Find: "Find", "Cari";
    NoTitleMatches:
        "No title matches. Find another part of it, or empty the field to see them all.",
        "Tidak ada judul yang cocok. Cari bagian lain dari judulnya, atau kosongkan kolomnya untuk melihat semuanya.";
    OpenDelivery: "An open assessment", "Asesmen yang masih dibuka";
    Created: "Created", "Dibuat";
    NoOpenDelivery:
        "No assessment is open. Create one from a test below.",
        "Belum ada asesmen yang dibuka. Buat dari sebuah tes di bawah.";
    MoreDeliveries: "More assessments", "Asesmen lainnya";
    LinkDelivery: "Link the assessment", "Tautkan asesmen";
    NewDelivery: "A new assessment from a test", "Asesmen baru dari sebuah tes";
    NoTest:
        "There is no test yet. Ask whoever prepares the tests to add one.",
        "Belum ada tes. Minta penyusun tes menambahkannya.";
    MoreTests: "More tests", "Tes lainnya";
    NeedsMarker:
        "It has questions that a person must mark, and nobody can mark them here.",
        "Ada soal yang harus dinilai orang, dan di sini tidak ada yang bisa menilainya.";
    CreateAndLink: "Create the assessment and link it", "Buat asesmen dan tautkan";
    Cancel: "Cancel", "Batal";
    Return: "Return to the learning platform", "Kembali ke platform pembelajaran";

    // The end of a learner's session.
    LaunchForSession:
        "Launch again from the learning platform, in this browser. Answers not sent yet are kept on this device, and sent then.",
        "Luncurkan lagi dari platform pembelajaran, di browser ini. Jawaban yang belum terkirim disimpan di perangkat ini, dan dikirim setelahnya.";

    // The refusals of a choice.
    ChooseAgain: "Choose again", "Pilih lagi";
    ChoiceMade:
        "This choice has been made. Open it again from the learning platform.",
        "Pilihan ini sudah dibuat. Buka lagi dari platform pembelajaran.";
    ChoiceExpired:
        "This choice has expired. Open it again from the learning platform.",
        "Pilihan ini sudah kedaluwarsa. Buka lagi dari platform pembelajaran.";
    AttemptLimitInvalid:
        "The attempt limit is a whole number of 1 or more, or empty for no limit.",
        "Batas pengerjaan adalah bilangan bulat mulai dari 1, atau kosong jika tanpa batas.";
    NothingChosen:
        "Choose an open assessment, or a test and what a learner sees after an attempt.",
        "Pilih asesmen yang masih dibuka, atau sebuah tes dan yang dilihat pelajar setelah mengerjakan.";
    DeliveryClosed:
        "The assessment is closed, so it starts no attempt. Choose an open one.",
        "Asesmen ini sudah ditutup, jadi tidak dapat dikerjakan lagi. Pilih yang masih dibuka.";
    AdaptiveTest:
        "This test has adaptive sections, so an assessment from it cannot be created here. Ask your administrator to create it through the API, and then choose it here among the open assessments.",
        "Tes ini memiliki subbagian adaptif, jadi asesmennya tidak dapat dibuat di sini. Minta administrator membuatnya melalui API, lalu pilih di sini di antara asesmen yang masih dibuka.";
    TestNeedsMarker:
        "This test has questions that a person must mark, and nobody can mark them here, so learners would get no score. Choose another test.",
        "Tes ini punya soal yang harus dinilai orang, dan di sini tidak ada yang bisa menilainya, jadi pelajar tidak akan mendapat skor. Pilih tes lain.";
    NotFound:
        "There is no such assessment or test. Choose another.",
        "Asesmen atau tes itu tidak ada. Pilih yang lain.";
    NoSuchPage:
        "This page has no such choice. Open it again from the learning platform.",
        "Halaman ini tidak memiliki pilihan itu. Buka lagi dari platform pembelajaran.";
    ChoicesNotRead:
        "The assessments cannot be read now. Try again in a moment.",
        "Daftar asesmen tidak dapat dibaca sekarang. Coba lagi sebentar lagi.";
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    #[test]
    fn a_tag_names_the_language_of_its_primary_subtag() {
        for (tag, locale) in [
            ("id", Some(Locale::Indonesian)),
            ("ID-id", Some(Locale::Indonesian)),
            ("en-GB-oxendict", Some(Locale::English)),
            ("idt", None),
            ("fr", None),
            ("", None),
        ] {
            assert_eq!(Locale::of_tag(tag), locale, "{tag}");
        }
    }

    #[test]
    fn the_language_the_browser_prefers_of_those_spoken_is_taken() {
        for (accepted, locale) in [
            ("id-ID,id;q=0.9,en;q=0.8", Locale::Indonesian),
            ("fr, en;q=0.3, id;q=0.7", Locale::Indonesian),
            ("en,id", Locale::English),
            ("id;q=0", Locale::English),
            ("fr,*;q=0.5", Locale::English),
            ("en;Q=0.1, id ; Q=0.9", Locale::Indonesian),
        ] {
            let mut headers = HeaderMap::new();
            headers.insert(header::ACCEPT_LANGUAGE, HeaderValue::from_static(accepted));
            assert_eq!(Locale::accepted(&headers), locale, "{accepted}");
        }
        assert_eq!(Locale::accepted(&HeaderMap::new()), Locale::English);
    }
}
