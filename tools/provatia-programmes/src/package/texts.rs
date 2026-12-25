//! The words that the items show, written for this repository: sentences,
//! passages, schedules, and what a written or spoken answer answers to.

use super::media::FIGURE;
use crate::format_sheet::{Language, Material, Sentence};
use crate::layout::Group;

/// A blank in a text.
const BLANK: &str = "____";

/// The words of a passage in a language: its title, its sentences, and the
/// two sides of the sentence that holds a numbered blank. The reading of a
/// Japanese word stands after it, as `{word|reading}`.
struct Words {
    title: &'static str,
    paragraph: &'static str,
    sentences: &'static [&'static str],
    gapped: [&'static str; 2],
}

/// The words of a passage in `language`, or in Indonesian where it is none.
fn words(language: Option<Language>) -> Words {
    match language {
        None => Words {
            title: "Perpustakaan desa",
            paragraph: "Paragraf",
            sentences: &[
                "Perpustakaan desa buka setiap hari kerja mulai pukul delapan pagi.",
                "Gedungnya kecil, tetapi rak bukunya selalu tertata rapi.",
                "Banyak anak datang sepulang sekolah untuk membaca bersama.",
                "Seorang petugas mencatat buku yang dipinjam dan yang kembali.",
                "Warga boleh meminjam tiga buku selama dua minggu.",
                "Buku yang rusak diperbaiki oleh para relawan setiap hari Sabtu.",
                "Tahun lalu, sebuah ruang baca baru dibangun di samping taman.",
                "Ruang itu diterangi cahaya matahari dari jendela yang lebar.",
                "Pada sore hari, seorang guru membacakan cerita di sana.",
                "Karena itu, jumlah pengunjung bertambah dari bulan ke bulan.",
            ],
            gapped: ["Setiap pengunjung", "nama di buku tamu."],
        },
        Some(Language::English) => Words {
            title: "The village library",
            paragraph: "Paragraph",
            sentences: &[
                "The village library opens at eight every working day.",
                "The building is small, but its shelves are always in good order.",
                "Many children come after school to read with their friends.",
                "A librarian writes down which books leave and which come back.",
                "Each family may borrow three books for two weeks.",
                "Volunteers mend the damaged books on Saturday mornings.",
                "Last year, a new reading room was built beside the garden.",
                "Wide windows fill the room with light until the evening.",
                "In the afternoon, a teacher reads stories aloud there.",
                "As a result, the number of visitors has grown every month.",
            ],
            gapped: ["Every visitor", "a name in the guest book."],
        },
        Some(Language::Japanese) => Words {
            title: "{図書館|としょかん}",
            paragraph: "だんらく",
            sentences: &[
                "{日曜日|にちようび}に {友|とも}だちと {図書館|としょかん}へ {行|い}きました。",
                "{図書館|としょかん}は {駅|えき}の {前|まえ}に あります。",
                "わたしは {本|ほん}を {読|よ}みました。",
                "{友|とも}だちは {手紙|てがみ}を {書|か}きました。",
                "それから、いっしょに お{茶|ちゃ}を {飲|の}みました。",
                "とても {楽|たの}しい {一日|いちにち}でした。",
            ],
            gapped: ["わたしは", "本を {読|よ}みました。"],
        },
        Some(Language::Korean) => Words {
            title: "도서관",
            paragraph: "단락",
            sentences: &[
                "토요일에 친구와 도서관에 갔습니다.",
                "도서관은 역 앞에 있습니다.",
                "저는 책을 두 권 빌렸습니다.",
                "친구는 편지를 썼습니다.",
                "그리고 같이 차를 마셨습니다.",
                "아주 즐거운 하루였습니다.",
            ],
            gapped: ["저는", "책을 읽었습니다."],
        },
    }
}

/// `text` with the reading of each Japanese word over it where `furigana`,
/// and without it otherwise.
fn read_aloud(text: &str, furigana: bool) -> String {
    let mut written = String::new();
    for piece in text.split('{') {
        match piece.split_once('}') {
            None => written.push_str(piece),
            Some((word, after)) => {
                let (word, reading) = word.split_once('|').unwrap_or((word, ""));
                if furigana {
                    written.extend(["<ruby>", word, "<rt>", reading, "</rt></ruby>"]);
                } else {
                    written.push_str(word);
                }
                written.push_str(after);
            }
        }
    }
    written
}

/// The attribute that names `language`, none for Indonesian, that of the
/// item.
fn language_attribute(language: Option<Language>) -> &'static str {
    match language {
        None => "",
        Some(Language::English) => r#" xml:lang="en""#,
        Some(Language::Japanese) => r#" xml:lang="ja""#,
        Some(Language::Korean) => r#" xml:lang="ko""#,
    }
}

/// The paragraphs `lines` in `language`, in a block of their own.
fn block(language: Option<Language>, lines: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut block = vec![format!("    <div{}>", language_attribute(language))];
    block.extend(lines.into_iter().map(|line| format!("      {line}")));
    block.push("    </div>".to_owned());
    block
}

/// The sentences of a passage at least `length` words long, or characters
/// in Japanese and Korean.
fn sentences(language: Option<Language>, length: usize) -> Vec<&'static str> {
    let mut reached = 0;
    let all = words(language).sentences.iter().cycle();
    all.take_while(|sentence| {
        let goes_on = reached < length;
        reached += match language {
            Some(Language::Japanese | Language::Korean) => {
                read_aloud(sentence, false).chars().count()
            }
            None | Some(Language::English) => sentence.split_whitespace().count(),
        };
        goes_on
    })
    .copied()
    .collect()
}

/// The most sentences of a paragraph, where the sheet does not count the
/// paragraphs.
const PARAGRAPH: usize = 6;

/// The length of a passage whose sheet states none.
const LENGTH: usize = 100;

/// The passage of `group`, whose first question is the `number`-th of the
/// test: its texts, each with its title, of the length and in the
/// paragraphs that the sheet states, with a numbered blank for each question
/// where `gapped`.
pub(super) fn passage(group: &Group<'_>, number: usize, gapped: bool) -> Vec<String> {
    let sharing = group.sharing;
    let written = words(sharing.text);
    let sentences = sentences(sharing.text, sharing.length.unwrap_or(LENGTH));
    let texts = sharing.texts.unwrap_or(1);
    let paragraphs = sharing
        .paragraphs
        .unwrap_or_else(|| sentences.len().div_ceil(PARAGRAPH));
    let paragraphs = if gapped { group.questions } else { paragraphs };
    let show = |text: &str| read_aloud(text, sharing.furigana);
    let mut lines = Vec::new();
    for text in 1..=texts {
        let title = show(written.title);
        lines.push(if texts > 1 {
            format!("<h3>{title} {text}</h3>")
        } else {
            format!("<h3>{title}</h3>")
        });
        for place in 0..paragraphs {
            let from = place * sentences.len() / paragraphs;
            let to = (place + 1) * sentences.len() / paragraphs;
            let mut said: Vec<String> = sentences[from..to].iter().map(|said| show(said)).collect();
            if gapped {
                let [before, after] = written.gapped;
                said.push(format!(
                    "{before} ({}) {BLANK} {}",
                    number + place,
                    show(after)
                ));
            }
            let said = said.join(" ");
            lines.push(match sharing.paragraphs {
                Some(_) => format!(
                    "<p><strong>{} {}</strong> {said}</p>",
                    written.paragraph,
                    letter(place)
                ),
                None => format!("<p>{said}</p>"),
            });
        }
    }
    block(sharing.text, lines)
}

/// The `place`-th letter, from 0, of a list of paragraphs or options.
pub(super) fn letter(place: usize) -> char {
    ('A'..='Z').nth(place).unwrap_or('Z')
}

/// The schedule that a group of questions asks about.
pub(super) fn schedule() -> Vec<String> {
    let rows = [
        ("9:00", "Welcome and coffee"),
        ("9:30", "Tour of the library"),
        ("10:30", "How books are mended"),
        ("12:00", "Lunch in the garden"),
        ("13:00", "Reading aloud to children"),
    ];
    let mut lines = vec![
        "<h3>Open day at the village library</h3>".to_owned(),
        "<table>".to_owned(),
        "  <thead><tr><th>Time</th><th>Event</th></tr></thead>".to_owned(),
        "  <tbody>".to_owned(),
    ];
    lines.extend(
        rows.iter()
            .map(|(time, event)| format!("    <tr><td>{time}</td><td>{event}</td></tr>")),
    );
    lines.extend(["  </tbody>".to_owned(), "</table>".to_owned()]);
    block(Some(Language::English), lines)
}

/// The sentence in `language` above the options of a question: whole where
/// `form` is none.
pub(super) fn sentence(
    language: Option<Language>,
    form: Option<Sentence>,
    furigana: bool,
) -> Vec<String> {
    let underlined = |[before, word, after]: [&str; 3]| {
        format!(r#"{before}<span class="qti-underline">{word}</span>{after}"#)
    };
    let lines = match (form, language) {
        (None, None) => vec![words(None).sentences[0].to_owned()],
        (None, Some(Language::English)) => {
            vec![words(language).sentences[0].to_owned()]
        }
        (None, Some(Language::Japanese)) => vec!["これは わたしの {本|ほん}です。".to_owned()],
        (None, Some(Language::Korean)) => vec!["이것은 제 책입니다.".to_owned()],
        (Some(Sentence::Blank), None) => vec![format!("Ibu {BLANK} buku di kamar.")],
        (Some(Sentence::Blank), Some(Language::English)) => {
            vec![format!("The librarian {BLANK} the door at eight.")]
        }
        (Some(Sentence::Blank), Some(Language::Japanese)) => {
            vec![format!("わたしは まいあさ お{{茶|ちゃ}}を {BLANK}。")]
        }
        (Some(Sentence::Blank), Some(Language::Korean)) => {
            vec![format!("저는 아침마다 차를 {BLANK}.")]
        }
        (Some(Sentence::Underlined), None) => {
            vec![underlined(["Ibu ", "membaca", " buku di kamar."])]
        }
        (Some(Sentence::Underlined), Some(Language::English)) => {
            vec![underlined([
                "The librarian ",
                "opens",
                " the door at eight.",
            ])]
        }
        (Some(Sentence::Underlined), Some(Language::Japanese)) => {
            vec![underlined(["これは わたしの ", "本", "です。"])]
        }
        (Some(Sentence::Underlined), Some(Language::Korean)) => {
            vec![underlined(["이것은 제 ", "책", "입니다."])]
        }
        (Some(Sentence::Starred), _) => {
            vec![format!(
                "きのう {BLANK} {BLANK} ★ {BLANK} {{行|い}}きました。"
            )]
        }
        (Some(Sentence::Dialogue), None) => vec![
            "A: Anda mau ke mana?".to_owned(),
            format!("B: Saya {BLANK} ke perpustakaan."),
        ],
        (Some(Sentence::Dialogue), Some(Language::English)) => vec![
            "A: Where are you going?".to_owned(),
            format!("B: I am {BLANK} to the library."),
        ],
        (Some(Sentence::Dialogue), Some(Language::Japanese)) => vec![
            "A：どこへ {行|い}きますか。".to_owned(),
            format!("B：{{図書館|としょかん}}へ {BLANK}。"),
        ],
        (Some(Sentence::Dialogue), Some(Language::Korean)) => vec![
            "가: 어디에 가요?".to_owned(),
            format!("나: 도서관에 {BLANK}."),
        ],
    };
    let lang = language_attribute(language);
    lines
        .iter()
        .map(|line| format!("    <p{lang}>{}</p>", read_aloud(line, furigana)))
        .collect()
}

/// The image of the figure.
pub(super) fn figure_shown() -> String {
    format!(
        r#"    <p><img src="../{FIGURE}" alt="Empat persegi, makin besar dari kiri ke kanan" width="320" height="80"/></p>"#
    )
}

/// What a written or spoken answer answers to, in English, or in Indonesian
/// where the owner's test is.
pub(super) fn material(material: Material) -> Vec<String> {
    let lines: &[&str] = match material {
        Material::TextToRead => &[
            "<p>The village library opens at eight every working day. Many children come after school to read with their friends. In the afternoon, a teacher reads stories aloud in the new room beside the garden.</p>",
        ],
        Material::Question => &[
            "<p>Some people like to read at home. Other people like to read in a library. Which do you prefer? Give reasons and examples.</p>",
        ],
        Material::Situation => {
            &["<p>You are new at the village library. The librarian tells you how it works.</p>"]
        }
        Material::EmailTask => &[
            "<p>You borrowed a book from the village library, and some of its pages are missing. Write an email to the librarian. In your email:</p>",
            "<ul>",
            "  <li>say which book you borrowed;</li>",
            "  <li>describe what is wrong with it;</li>",
            "  <li>ask what you should do.</li>",
            "</ul>",
            "<p><strong>To:</strong> The village library</p>",
            "<p><strong>Subject:</strong> A book with missing pages</p>",
        ],
        Material::LetterTask => &[
            "<p>The village library plans to close on Saturdays. Write a letter to its head. In your letter:</p>",
            "<ul>",
            "  <li>say how you use the library;</li>",
            "  <li>explain why Saturday matters to you;</li>",
            "  <li>suggest another day.</li>",
            "</ul>",
            "<p>Begin your letter: Dear Sir or Madam,</p>",
        ],
        Material::ReceivedEmail => &[
            "<p><strong>From:</strong> The village library</p>",
            "<p><strong>Subject:</strong> Open day</p>",
            "<p>We are planning an open day in May and would like to hear from our readers. What would you like to see and do on that day?</p>",
            "<p>Answer the email. Make two suggestions and ask one question.</p>",
        ],
        Material::Posts => &[
            "<p><strong>Professor:</strong> This week we discuss public libraries. Should a village spend its money on a larger library or on a sports field? Why?</p>",
            "<p><strong>Student A:</strong> I would choose the library. It is open to people of every age, and it helps children with their school work.</p>",
            "<p><strong>Student B:</strong> I would choose the sports field. People can read at home, but they need a place to play together.</p>",
        ],
        Material::TwoWords => &["<p><strong>square / larger</strong></p>"],
        Material::Introduction => &[
            "<p>Introduce yourself. You could talk about one or more of these:</p>",
            "<ul>",
            "  <li>the place where you live;</li>",
            "  <li>what you like to read;</li>",
            "  <li>why you are learning English.</li>",
            "</ul>",
        ],
        Material::SituationToAnswer => &[
            "<p>You borrowed a book from the village library for a friend, who has left it on a bus. You go to the librarian to explain what happened and to offer a way to put it right. What would you say to the librarian?</p>",
        ],
        Material::PromptingSentence => &[
            "<p>Gambar berikut menunjukkan pertambahan jumlah buku di perpustakaan desa selama empat tahun.</p>",
        ],
    };
    let language = (material != Material::PromptingSentence).then_some(Language::English);
    block(language, lines.iter().map(|&line| line.to_owned()))
}

/// A paragraph of which each second word after the first sentence lacks its
/// second half: what stands before each gap, the letters it lacks, and what
/// ends the paragraph.
pub(super) const INCOMPLETE_WORDS: ([(&str, &str); 10], &str) = (
    [
        (
            "Gardens in the middle of a city do more than please the eye. They co",
            "ol",
        ),
        (" the a", "ir"),
        (" on h", "ot"),
        (" days a", "nd"),
        (" give bi", "rds"),
        (" a sa", "fe"),
        (" place t", "o"),
        (" rest. Peo", "ple"),
        (" who wo", "rk"),
        (" near th", "em"),
    ],
    " often say that a short walk under the trees clears the mind. For this reason, many towns now plant small gardens on empty land beside busy roads, where neighbours meet, grow vegetables, and teach their children the names of flowers.",
);

/// The lines of notes with a gap each: what stands before the gap, the word
/// or number that fills it, and what follows.
pub(super) const NOTES: [(&str, &str, &str); 10] = [
    ("The library opens at", "8", "in the morning."),
    ("The new room stands beside the", "garden", "."),
    ("Each family may borrow", "3", "books."),
    ("A book may be kept for", "two weeks", "."),
    ("Damaged books are mended on", "Saturday", "."),
    ("The people who mend them are", "volunteers", "."),
    ("Stories are read aloud by a", "teacher", "."),
    ("The room has wide", "windows", "."),
    ("Children come after", "school", "."),
    ("Every visitor signs the", "guest book", "."),
];

/// The sentence of a first speaker; the reply to it, a gap at each `None`;
/// and the words to move into its gaps, those of the gaps in order and then
/// one that belongs nowhere.
pub(super) const FIRST_SPEAKER: &str = "Did you find the book you wanted?";
pub(super) const REPLY: [Option<&str>; 8] = [
    Some("Yes,"),
    None,
    None,
    None,
    None,
    Some("it"),
    None,
    Some("me."),
];
pub(super) const REPLY_WORDS: [&str; 6] = ["the", "librarian", "had", "kept", "for", "keeps"];

/// A gap of a text: what stands before it, the word that fills it, and the
/// words offered for it, of which no other fits.
pub(super) struct Gap {
    pub(super) before: &'static str,
    pub(super) word: &'static str,
    pub(super) offered: [&'static str; 4],
}

/// The gaps of a text, of which no word fills the gap of another.
pub(super) const GAPS: [Gap; 5] = [
    Gap {
        before: "Public libraries are changing. Once they were quiet rooms where people came to ",
        word: "borrow",
        offered: ["arrive", "borrow", "borrowing", "borrows"],
    },
    Gap {
        before: " books. Today many of them are also ",
        word: "lively",
        offered: ["crowds", "enjoy", "lively", "loudly"],
    },
    Gap {
        before: " places, with computers and language classes. Some towns have ",
        word: "built",
        offered: ["build", "building", "builds", "built"],
    },
    Gap {
        before: " libraries beside parks, so that parents can read ",
        word: "while",
        offered: ["because of", "despite", "during", "while"],
    },
    Gap {
        before: " their children play. The result is a place that ",
        word: "belongs",
        offered: ["belong", "belongs", "includes", "owns"],
    },
];

/// What stands after the last of [`GAPS`].
pub(super) const AFTER_GAPS: &str = " to everyone, whatever their age.";

/// Words that fill none of [`GAPS`].
pub(super) const OTHER_WORDS: [&str; 3] = ["arrival", "between", "slowly"];

/// The paragraphs of a text, in their order, each of which takes up what the
/// one before it says.
pub(super) const PARAGRAPHS: [&str; 5] = [
    "In 1998, the people of a small village decided to open a library of their own.",
    "They had no money for a new building, so a farmer lent them an empty barn.",
    "The barn had no shelves, and its roof let in the rain, so the neighbours repaired it at weekends.",
    "When these repairs were done, each family brought ten books from home.",
    "Those first books are still on the shelves today, beside thousands that have joined them since.",
];

/// A text as it is shown to who hears it, with a `*` before each word that
/// differs from what is heard: day, small, school, leave, and three.
pub(super) const TRANSCRIPT: &str = "The village library opens at eight every working *night. The building is *empty, but its shelves are always in good order. Many children come after *lunch to read with their friends. A librarian writes down which books *fall and which come back. Each family may borrow *thirty books for two weeks.";

/// The words of a sentence that is dictated, each once.
pub(super) const DICTATED: [&str; 8] = [
    "Volunteers",
    "mend",
    "the",
    "damaged",
    "books",
    "on",
    "Saturday",
    "mornings",
];

/// Sentences of four marked parts, of which the first is wrong in the first,
/// the second in the second, and so on: each part with what stands before
/// it, and what ends the sentence.
pub(super) const WRONG_PARTS: [([(&str, &str); 4], &str); 4] = [
    (
        [
            ("", "Much"),
            (" students ", "walk"),
            (" to ", "the library"),
            (" ", "after"),
        ],
        " school.",
    ),
    (
        [
            ("The members of ", "the club"),
            (" ", "meets"),
            (" every ", "Friday"),
            (" evening ", "at"),
        ],
        " the library.",
    ),
    (
        [
            ("", "The bus"),
            (" to ", "the museum"),
            (" leaves ", "in"),
            (" nine ", "every"),
        ],
        " morning.",
    ),
    (
        [
            ("", "She"),
            (" has ", "lived"),
            (" in ", "this town"),
            (" ", "since"),
        ],
        " ten years.",
    ),
];
