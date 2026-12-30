//! The words that the items show, written for this repository: sentences,
//! passages, schedules, and what a written or spoken answer answers to.

use std::num::NonZeroUsize;

use super::element::{Element, element, line};
use super::media::Media;
use crate::Result;
use crate::format_sheet::{Language, Material, Sentence};
use crate::layout::Group;

/// A blank in a text.
const BLANK: &str = "____";

/// The most sentences of a paragraph, where the sheet does not count the
/// paragraphs, so that a long passage is no single block.
const PARAGRAPH: usize = 6;

/// The passage `identifier` of `group`: its texts, each with its title, of the
/// length and in the paragraphs that the sheet states, with a blank for each
/// question, numbered from 1, where `gapped`.
pub(super) fn passage(identifier: &str, group: &Group<'_>, gapped: bool) -> Result<Element> {
    let sharing = group.sharing;
    let written = words(sharing.text);
    let length = sharing
        .length
        .ok_or_else(|| format!("{identifier}: no length"))?;
    let sentences = sentences(sharing.text, length.get());
    let texts = sharing.texts.map_or(1, NonZeroUsize::get);
    let paragraphs = sharing
        .paragraphs
        .map_or_else(|| sentences.len().div_ceil(PARAGRAPH), NonZeroUsize::get);
    let paragraphs = if gapped { group.questions } else { paragraphs };
    let show = |text: &str| with_readings(text, sharing.furigana);
    let paragraph = |(place, letter): (usize, char)| {
        let from = place * sentences.len() / paragraphs;
        let to = (place + 1) * sentences.len() / paragraphs;
        let mut said: Vec<String> = sentences[from..to].iter().map(|said| show(said)).collect();
        if gapped {
            let [before, after] = written.gapped;
            let blank = place + 1;
            said.push(format!("{before} ({blank}) {BLANK} {}", show(after)));
        }
        let named = sharing.paragraphs.map_or_else(String::new, |_| {
            format!("<strong>{} {letter}</strong> ", written.paragraph)
        });
        line("p", named + &said.join(" "))
    };
    let mut held = Vec::new();
    for text in 1..=texts {
        let title = show(written.title);
        let title = if texts > 1 {
            format!("{title} {text}")
        } else {
            title
        };
        held.push(line("h3", title));
        held.extend((0..paragraphs).zip(('A'..='Z').cycle()).map(paragraph));
    }
    Ok(element(in_language("div", sharing.text), held))
}

/// The schedule that a group of questions asks about.
pub(super) fn schedule() -> Element {
    let rows = [
        ("9:00", "Welcome and coffee"),
        ("9:30", "Tour of the library"),
        ("10:30", "How books are mended"),
        ("12:00", "Lunch in the garden"),
        ("13:00", "Reading aloud to children"),
    ];
    let rows = rows.map(|(time, event)| line("tr", format!("<td>{time}</td><td>{event}</td>")));
    let header = line("thead", "<tr><th>Time</th><th>Event</th></tr>");
    element(
        in_language("div", Some(Language::English)),
        [
            line("h3", "Open day at the village library"),
            element("table", [header, element("tbody", rows)]),
        ],
    )
}

/// The sentence in `language` above the options of a question: whole where
/// `form` is none. None where no text is written for the two.
pub(super) fn sentence(
    language: Option<Language>,
    form: Option<Sentence>,
    furigana: bool,
) -> Option<Vec<Element>> {
    let lines = match (language?, form) {
        (Language::English, Some(Sentence::Blank)) => {
            vec![format!("The librarian {BLANK} the door at eight.")]
        }
        (Language::Japanese, None) => vec!["これは わたしの {本|ほん}です。".to_owned()],
        (Language::Japanese, Some(Sentence::Blank)) => {
            vec![format!("わたしは まいあさ お{{茶|ちゃ}}を {BLANK}。")]
        }
        (Language::Japanese, Some(Sentence::Underlined)) => {
            vec![r#"これは わたしの <span class="qti-underline">本</span>です。"#.to_owned()]
        }
        (Language::Japanese, Some(Sentence::Starred)) => {
            vec![format!(
                "きのう {BLANK} {BLANK} ★ {BLANK} {{行|い}}きました。"
            )]
        }
        (Language::Japanese, Some(Sentence::Dialogue)) => vec![
            "A：どこへ {行|い}きますか。".to_owned(),
            format!("B：{{図書館|としょかん}}へ {BLANK}。"),
        ],
        (Language::Korean, None) => vec!["이것은 제 책입니다.".to_owned()],
        (Language::Korean, Some(Sentence::Blank)) => {
            vec![format!("저는 매일 아침에 차를 {BLANK}.")]
        }
        _ => return None,
    };
    let lines = lines.iter().map(|text| with_readings(text, furigana));
    let lines = lines.map(|text| line(in_language("p", language), text));
    Some(lines.collect())
}

/// The image of the figure.
pub(super) fn figure_shown() -> Element {
    let path = Media::Figure.path();
    let image = format!(
        r#"<img src="../{path}" alt="Empat buah persegi, makin besar dari kiri ke kanan" width="320" height="80"/>"#
    );
    line("p", image)
}

/// What a written or spoken answer answers to, in English, or in Indonesian
/// where the owner's test is.
pub(super) fn material(material: Material) -> Element {
    let p = |text: &str| line("p", text);
    let list = |points: &[&str]| element("ul", points.iter().map(|point| line("li", point)));
    let shown = match material {
        Material::TextToRead => vec![p(
            "The village library opens at eight every working day. Many children come after school to read with their friends. In the afternoon, a teacher reads stories aloud in the new room beside the garden.",
        )],
        Material::Question => vec![p(
            "Some people like to read at home. Other people like to read in a library. Which do you prefer? Give reasons and examples.",
        )],
        Material::Situation => {
            vec![p(
                "You are new at the village library. The librarian tells you how it works.",
            )]
        }
        Material::Interview => vec![p(
            "The village library would like to know its readers better. Someone who works there calls you and asks you a few questions.",
        )],
        Material::EmailTask => vec![
            p(
                "You borrowed a book from the village library, and some of its pages are missing. Write an email to the librarian. In your email:",
            ),
            list(&[
                "say which book you borrowed;",
                "describe what is wrong with it;",
                "ask what you should do.",
            ]),
            p("<strong>To:</strong> The village library"),
            p("<strong>Subject:</strong> A book with missing pages"),
        ],
        Material::LetterTask => vec![
            p(
                "The village library plans to close on Saturdays. Write a letter to its head. In your letter:",
            ),
            list(&[
                "say how you use the library;",
                "explain why Saturday matters to you;",
                "suggest another day.",
            ]),
            p("Begin your letter: Dear Sir or Madam,"),
        ],
        Material::ReceivedEmail => vec![
            p("<strong>From:</strong> The village library"),
            p("<strong>Subject:</strong> Open day"),
            p(
                "We are planning an open day in May and would like to hear from our readers. What would you like to see and do on that day?",
            ),
            p("Answer the email. Make two suggestions and ask one question."),
        ],
        Material::Posts => vec![
            p(
                "<strong>Professor:</strong> This week we discuss public libraries. Should a village spend its money on a larger library or on a sports field? Why?",
            ),
            p(
                "<strong>Student A:</strong> I would choose the library. It is open to people of every age, and it helps children with their school work.",
            ),
            p(
                "<strong>Student B:</strong> I would choose the sports field. People can read at home, but they need a place to play together.",
            ),
        ],
        Material::TwoWords => vec![p("<strong>square / larger</strong>")],
        Material::Introduction => vec![p(
            "Tell the people of your study group who you are. Say where you grew up and what you do in the evening.",
        )],
        Material::SituationToAnswer => vec![p(
            "You borrowed a book from the village library for a friend, who has left it on a bus. You go to the librarian to explain what happened and to offer a way to put it right. What would you say to the librarian?",
        )],
        Material::PromptingSentence => vec![p(
            "Gambar berikut menunjukkan pertambahan jumlah buku di perpustakaan desa selama empat tahun.",
        )],
    };
    let language = (material != Material::PromptingSentence).then_some(Language::English);
    element(in_language("div", language), shown)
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

/// The lines of notes with a gap each: what stands before the gap, what fills
/// it, the words of the passage first and then what is as right, and what
/// follows.
pub(super) const NOTES: [(&str, &[&str], &str); 10] = [
    ("The library opens at", &["eight", "8"], "in the morning."),
    ("The new room stands beside the", &["garden"], "."),
    ("Each family may borrow", &["three", "3"], "books."),
    ("A book may be kept for", &["two weeks", "2 weeks"], "."),
    (
        "Damaged books are mended on",
        &["Saturday mornings", "Saturday"],
        ".",
    ),
    ("The people who mend them are", &["volunteers"], "."),
    ("Stories are read aloud by a", &["teacher"], "."),
    ("The room has wide", &["windows"], "."),
    ("Children come after", &["school"], "."),
    ("Every visitor signs the", &["guest book"], "."),
];

/// Questions with a gap for the answer, as [`NOTES`].
pub(super) const QUESTIONS: [(&str, &[&str], &str); 3] = [
    ("At what time does the library open?", &["eight", "8"], ""),
    (
        "On which day are damaged books mended?",
        &["Saturday", "Saturday mornings"],
        "",
    ),
    ("What does every visitor sign?", &["guest book"], ""),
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

/// Statements about the English passage: those that it bears out, those that
/// it contradicts, and those of which it says nothing.
pub(super) const JUDGED: [[&str; 4]; 3] = [
    [
        "The library keeps its shelves tidy.",
        "Children read at the library when their lessons are over.",
        "The reading room is newer than the rest of the library.",
        "The library has more visitors every month.",
    ],
    [
        "The library stands in a large building.",
        "A family may keep its books for a month.",
        "Damaged books are thrown away.",
        "The reading room is dark in the afternoon.",
    ],
    [
        "The librarian lives in the village.",
        "Most of the volunteers are teachers.",
        "The reading room cost more than the books.",
        "The library lends films.",
    ],
];

/// `text` with the reading of each Japanese word over it where `furigana`,
/// and without it otherwise.
fn with_readings(text: &str, furigana: bool) -> String {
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

/// The start tag of the element `name` in `language`, which is that of the
/// item where it is none.
fn in_language(name: &str, language: Option<Language>) -> String {
    let language = match language {
        None => return name.to_owned(),
        Some(Language::English) => "en",
        Some(Language::Japanese) => "ja",
        Some(Language::Korean) => "ko",
    };
    format!(r#"{name} xml:lang="{language}""#)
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
                with_readings(sentence, false).chars().count()
            }
            None | Some(Language::English) => sentence.split_whitespace().count(),
        };
        goes_on
    })
    .copied()
    .collect()
}
