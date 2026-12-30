//! What the items of the reference simulation show, play, and load from files
//! of their own, and the stimuli that they share.

use std::iter;

use provatia_authoring::questions::spoken;
use quick_xml::escape::escape;

use super::SCHEMA;
use super::element::{Element, document, element, empty};
use crate::format_sheet::{QuestionKind, Recording};

/// A file that an item shows, plays, or loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Media {
    /// Four squares, each larger than the one before.
    Figure,
    Recording(Recording),
    /// The module of the recording interaction, which a package names for a
    /// player that does not ship it.
    RecordingModule,
    /// The figure of the option at a place of [`OPTION_FIGURES`].
    OptionFigure(usize),
}

/// The figures of the options of a question whose options are figures: the
/// name of each, what it shows, and its shape.
pub(super) const OPTION_FIGURES: [(&str, &str, &str); 5] = [
    ("circle", "Lingkaran", r#"circle cx="40" cy="40" r="28""#),
    (
        "square",
        "Persegi",
        r#"rect x="14" y="14" width="52" height="52""#,
    ),
    (
        "triangle",
        "Segitiga",
        r#"polygon points="40,12 68,66 12,66""#,
    ),
    ("cross", "Silang", r#"path d="M14 14 L66 66 M66 14 L14 66""#),
    (
        "hexagon",
        "Segi enam",
        r#"polygon points="24,12 56,12 72,40 56,68 24,68 8,40""#,
    ),
];

impl Media {
    /// What an item of `kind` shows, plays, and loads.
    pub(super) fn of(kind: &QuestionKind) -> impl Iterator<Item = Self> {
        let options = if kind.has_option_figures() {
            OPTION_FIGURES.len()
        } else {
            0
        };
        let figure = kind.figure.then_some(Self::Figure);
        let recording = kind.recording().map(Self::Recording);
        let module = kind.is_spoken().then_some(Self::RecordingModule);
        let one = [figure, recording, module].into_iter().flatten();
        one.chain((0..options).map(Self::OptionFigure))
    }

    /// Its identifier in the manifest.
    pub(super) fn identifier(self) -> String {
        match self {
            Self::Figure => "figure".to_owned(),
            Self::Recording(Recording { silent, sounding }) => {
                let after = if silent == 0 {
                    String::new()
                } else {
                    format!("-after-{silent}")
                };
                format!("recording-{sounding}{after}")
            }
            Self::RecordingModule => "recording-module".to_owned(),
            Self::OptionFigure(place) => OPTION_FIGURES[place].0.to_owned(),
        }
    }

    /// Its path in the package.
    pub(super) fn path(self) -> String {
        match self {
            Self::Figure | Self::OptionFigure(_) => format!("images/{}.svg", self.identifier()),
            Self::Recording(_) => format!("media/{}.wav", self.identifier()),
            Self::RecordingModule => "modules/recording.js".to_owned(),
        }
    }

    /// What the file holds.
    pub(super) fn content(self) -> Vec<u8> {
        match self {
            Self::Figure => {
                let squares = (0..4).map(|step| {
                    let side = 20 + 15 * step;
                    let (x, y) = (10 + 80 * step, 70 - side);
                    format!(r#"rect x="{x}" y="{y}" width="{side}" height="{side}""#)
                });
                image(320, squares)
            }
            Self::Recording(recording) => wave(recording),
            Self::RecordingModule => spoken::MODULE.as_bytes().to_vec(),
            Self::OptionFigure(place) => image(80, [OPTION_FIGURES[place].2.to_owned()]),
        }
    }
}

/// The image of `shapes`, `width` pixels wide and 80 high.
fn image(width: u32, shapes: impl IntoIterator<Item = String>) -> Vec<u8> {
    let ground = format!(r##"rect width="{width}" height="80" fill="#ffffff""##);
    let drawn = shapes
        .into_iter()
        .map(|shape| format!(r##"{shape} fill="none" stroke="#1a1a1a" stroke-width="3""##));
    let tag = format!(
        r#"svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="80" viewBox="0 0 {width} 80""#
    );
    let image = element(tag, iter::once(ground).chain(drawn).map(empty));
    image.to_string().into_bytes()
}

/// The recording `recording`: after its silence, a tone of 400 Hz that sounds
/// for half a second and rests for half a second, as WAVE of 8,000 samples a
/// second of 8 bits, mono, which takes 480 kB a minute, and next to nothing in
/// an archive. Its samples are whole numbers, which every machine writes alike.
fn wave(recording: Recording) -> Vec<u8> {
    const RATE: u32 = 8_000;
    // A period of 20 samples is 400 Hz; its triangle rises and falls by 8
    // a sample, 40 above and below the middle, 128.
    let silence = (0..RATE * recording.silent).map(|_| 128);
    let samples = (0..RATE * recording.sounding).map(|index| {
        let phase = index % 20;
        let rising = if phase < 10 { phase } else { 20 - phase };
        if (index / (RATE / 2)).is_multiple_of(2) {
            u8::try_from(88 + 8 * rising).unwrap_or(128)
        } else {
            128
        }
    });
    let data = RATE * recording.seconds();
    let mut wave = Vec::new();
    wave.extend(b"RIFF");
    wave.extend((36 + data).to_le_bytes());
    wave.extend(b"WAVEfmt ");
    wave.extend(16_u32.to_le_bytes());
    // PCM, one channel, the rate, the bytes a second, a sample's bytes,
    // and its bits.
    wave.extend(1_u16.to_le_bytes());
    wave.extend(1_u16.to_le_bytes());
    wave.extend(RATE.to_le_bytes());
    wave.extend(RATE.to_le_bytes());
    wave.extend(1_u16.to_le_bytes());
    wave.extend(8_u16.to_le_bytes());
    wave.extend(b"data");
    wave.extend(data.to_le_bytes());
    wave.extend(silence.chain(samples));
    wave
}

/// The stimulus `identifier`, titled `title`, which the questions that
/// share it refer to, with the content `shown`.
pub(super) fn stimulus(identifier: &str, title: &str, shown: Element) -> String {
    let title = escape(title);
    let tag = format!(
        "qti-assessment-stimulus {SCHEMA}\n    identifier=\"{identifier}\" title=\"{title}\" xml:lang=\"id\""
    );
    document(&element(tag, [element("qti-stimulus-body", [shown])]))
}

/// The `recording` that questions share, which starts by itself and offers no
/// control that would pause it or play it again, so that it is heard once.
pub(super) fn shared_recording(recording: Recording) -> Element {
    let path = Media::Recording(recording).path();
    empty(format!(r#"audio src="../{path}" autoplay="autoplay""#))
}
