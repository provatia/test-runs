//! What the items of the reference simulation show and play: the figure,
//! the recording and the stimulus that shares it, and the module of the
//! recording interaction.

use quick_xml::escape::escape;

use super::{SCHEMA, document};

/// The image of an item that shows a figure.
pub(super) const FIGURE: &str = "images/figure.svg";

/// The figure: four squares, each larger than the one before.
pub(super) fn figure() -> String {
    let mut lines = vec![
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="80" viewBox="0 0 320 80">"#
            .to_owned(),
        r##"  <rect width="320" height="80" fill="#ffffff"/>"##.to_owned(),
    ];
    lines.extend((0..4).map(|step| {
        let side = 20 + 15 * step;
        format!(
            r##"  <rect x="{}" y="{}" width="{side}" height="{side}" fill="none" stroke="#1a1a1a" stroke-width="3"/>"##,
            10 + 80 * step,
            70 - side
        )
    }));
    lines.push("</svg>".to_owned());
    document(&lines)
}

/// The figures of the options of a question whose options are figures: the
/// path of each, what it shows, and its shape.
pub(super) const OPTION_FIGURES: [(&str, &str, &str); 4] = [
    (
        "images/circle.svg",
        "Lingkaran",
        r#"<circle cx="40" cy="40" r="28""#,
    ),
    (
        "images/square.svg",
        "Persegi",
        r#"<rect x="14" y="14" width="52" height="52""#,
    ),
    (
        "images/triangle.svg",
        "Segitiga",
        r#"<polygon points="40,12 68,66 12,66""#,
    ),
    (
        "images/cross.svg",
        "Silang",
        r#"<path d="M14 14 L66 66 M66 14 L14 66""#,
    ),
];

/// The image of an option of the shape `shape`.
pub(super) fn option_figure(shape: &str) -> String {
    document(&[
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80" viewBox="0 0 80 80">"#
            .to_owned(),
        r##"  <rect width="80" height="80" fill="#ffffff"/>"##.to_owned(),
        format!(r##"  {shape} fill="none" stroke="#1a1a1a" stroke-width="3"/>"##),
        "</svg>".to_owned(),
    ])
}

/// The identifier of the recording that begins with `silent` seconds of
/// silence.
pub(super) fn recording_identifier(silent: u32) -> String {
    match silent {
        0 => "recording".to_owned(),
        silent => format!("recording-after-{silent}"),
    }
}

/// The path of the recording that begins with `silent` seconds of silence.
pub(super) fn recording_path(silent: u32) -> String {
    format!("media/{}.wav", recording_identifier(silent))
}

/// How long the recording sounds.
const RECORDING_SECONDS: u32 = 10;

/// The recording: after `silent` seconds, 10 seconds of a tone of 400 Hz that
/// sounds for half a second and rests for half a second, as WAVE of 8,000
/// samples a second of 8 bits, mono. Its samples are whole numbers, which
/// every machine writes alike.
pub(super) fn recording(silent: u32) -> Vec<u8> {
    const RATE: u32 = 8_000;
    // A period of 20 samples is 400 Hz; its triangle rises and falls by 8
    // a sample, 40 above and below the middle, 128.
    let silence = (0..RATE * silent).map(|_| 128);
    let samples = (0..RATE * RECORDING_SECONDS).map(|index| {
        let phase = index % 20;
        let rising = if phase < 10 { phase } else { 20 - phase };
        if (index / (RATE / 2)).is_multiple_of(2) {
            u8::try_from(88 + 8 * rising).unwrap_or(128)
        } else {
            128
        }
    });
    let data = RATE * (silent + RECORDING_SECONDS);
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
/// share it refer to, with the lines `body`.
pub(super) fn stimulus(identifier: &str, title: &str, body: Vec<String>) -> String {
    let mut lines = vec![
        r#"<?xml version="1.0" encoding="UTF-8"?>"#.to_owned(),
        format!("<qti-assessment-stimulus {SCHEMA}"),
        format!(
            r#"    identifier="{identifier}" title="{}" xml:lang="id">"#,
            escape(title)
        ),
        "  <qti-stimulus-body>".to_owned(),
    ];
    lines.extend(body);
    lines.extend([
        "  </qti-stimulus-body>".to_owned(),
        "</qti-assessment-stimulus>".to_owned(),
    ]);
    document(&lines)
}

/// The recording that questions share, which starts by itself and offers no
/// control that would pause it or play it again, so that it is heard once.
pub(super) fn shared_recording() -> Vec<String> {
    vec![format!(
        r#"    <audio src="../{}" autoplay="autoplay"/>"#,
        recording_path(0)
    )]
}

/// The module of the recording interaction, which a package names for a
/// player that does not ship it.
pub(super) const RECORDING_MODULE: &str = "modules/recording.js";

/// What the module of the recording interaction holds.
pub(super) const RECORDING_MODULE_SCRIPT: &str = r#"// The module of the recording interaction for a player that does not run
// its own: it records nothing, says so, and gives no response.
define(["qtiCustomInteractionContext"], function (qtiCustomInteractionContext) {
  "use strict";

  var typeIdentifier = "urn:provatia:interaction:recording";

  qtiCustomInteractionContext.register({
    typeIdentifier: typeIdentifier,
    getInstance: function (dom, configuration) {
      var notice = document.createElement("p");
      notice.textContent = "Pemutar ini tidak dapat merekam jawaban lisan.";
      dom.append(notice);
      var instance = {
        typeIdentifier: typeIdentifier,
        getResponse: function () {
          return undefined;
        },
        getState: function () {
          return "";
        },
      };
      configuration.onready(instance, instance.getState());
      return instance;
    },
  });
});
"#;
