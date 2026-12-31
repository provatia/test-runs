//! How the answers of a question look, by the shared vocabulary of QTI:
//! the classes and settings of its interaction.

use std::fmt;
use std::str::FromStr;

use serde::Serialize;
use thiserror::Error;
use utoipa::ToSchema;

use super::tree::Element;
use super::typed::TAKES_NUMBER;

/// The classes and settings that the kind of a question gives its
/// interaction, which are no look.
const OF_KINDS: [&str; 12] = [
    "qti-match-tabular",
    "qti-counter-up",
    "data-counter-unit",
    "data-least-words",
    "data-greatest-words",
    "data-preparation-seconds",
    "data-response-seconds",
    "data-begin-early",
    "data-playback",
    "data-min-selections-message",
    "data-max-selections-message",
    TAKES_NUMBER.0,
];

/// The class of the columns of options, before their number.
const COLUMNS: &str = "qti-choices-stacking-";

/// The most columns that class gives.
pub const MAX_COLUMNS: u32 = 5;

/// How the answers of a question look, each as the player has it when
/// absent. In a question of `parts`, each part has its own; the lists and
/// fields in a text have none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct Look {
    /// What stands before each option.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub labels: Option<OptionLabels>,
    /// In how many columns the options stand.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1, maximum = 5)]
    pub columns: Option<u32>,
    /// On which side of a text or a picture the words of its bank stand.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub words_side: Option<Side>,
    /// The width of the field of a typed answer, in characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    pub width: Option<u32>,
    /// The height of the field of an essay, in lines.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    pub lines: Option<u32>,
    /// Settings of the vocabulary that no other member names, which a client
    /// sends back as it read them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false, value_type = Vec<String>, max_items = 20, example = json!(["qti-input-control-hidden"]))]
    pub kept: Vec<Setting>,
}

provatia_api::named_values! {
    /// What stands before each option.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum OptionLabels("what stands before options", "What stands before each option.") {
        /// Nothing.
        None = "none",
        /// 1, 2, 3.
        Numbers = "numbers",
        /// a, b, c.
        SmallLetters = "small_letters",
        /// A, B, C.
        CapitalLetters = "capital_letters",
    }
}

provatia_api::named_values! {
    /// A side of a text or a picture.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Side("a side", "A side of a text or a picture.") {
        /// Above it.
        Top = "top",
        /// Below it.
        Bottom = "bottom",
        /// On its left.
        Left = "left",
        /// On its right.
        Right = "right",
    }
}

impl OptionLabels {
    /// Each, with its class.
    const CLASSES: [(Self, &str); 4] = [
        (Self::None, "qti-labels-none"),
        (Self::Numbers, "qti-labels-decimal"),
        (Self::SmallLetters, "qti-labels-lower-alpha"),
        (Self::CapitalLetters, "qti-labels-upper-alpha"),
    ];

    /// What stands before the option at `place`, counted from 0; `None`
    /// where nothing does, or a letter past z would.
    #[must_use]
    pub fn label(self, place: usize) -> Option<String> {
        let letter = |first: char| char::from_u32(u32::from(first) + u32::try_from(place).ok()?);
        match self {
            Self::None => None,
            Self::Numbers => Some((place + 1).to_string()),
            Self::SmallLetters => letter('a')
                .filter(char::is_ascii_lowercase)
                .map(String::from),
            Self::CapitalLetters => letter('A')
                .filter(char::is_ascii_uppercase)
                .map(String::from),
        }
    }
}

impl Side {
    /// Each, with its class.
    const CLASSES: [(Self, &str); 4] = [
        (Self::Top, "qti-choices-top"),
        (Self::Bottom, "qti-choices-bottom"),
        (Self::Left, "qti-choices-left"),
        (Self::Right, "qti-choices-right"),
    ];
}

/// The class of `value` among `classes`.
fn class_of<T: PartialEq>(value: &T, classes: &[(T, &'static str)]) -> Option<&'static str> {
    let mut classes = classes.iter();
    classes.find_map(|(held, class)| (held == value).then_some(*class))
}

/// The value of `class` among `classes`.
fn value_of<T: Copy>(class: &str, classes: &[(T, &str)]) -> Option<T> {
    let mut classes = classes.iter();
    classes.find_map(|(value, held)| (*held == class).then_some(*value))
}

/// A setting of the shared vocabulary: one of its classes, such as
/// `qti-input-control-hidden`, or a `data-` attribute with its value, such
/// as `data-clipboard=interaction`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    /// The class, or the name of the attribute.
    name: String,
    /// The value of an attribute.
    value: Option<String>,
}

/// Why a text is no setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("must be a setting that was read, such as qti-input-control-hidden")]
pub struct SettingError;

impl FromStr for Setting {
    type Err = SettingError;

    fn from_str(setting: &str) -> Result<Self, SettingError> {
        let (name, value) = match setting.split_once('=') {
            Some((name, value)) => (name, Some(value.to_owned())),
            None => (setting, None),
        };
        let prefix = if value.is_some() { "data-" } else { "qti-" };
        let is_name = name.strip_prefix(prefix).is_some_and(|rest| {
            let is_part = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
            rest.bytes().all(|byte| is_part(byte) || byte == b'-')
                && rest.bytes().next().is_some_and(is_part)
        });
        if is_name && !OF_KINDS.contains(&name) {
            Ok(Self {
                name: name.to_owned(),
                value,
            })
        } else {
            Err(SettingError)
        }
    }
}

impl fmt::Display for Setting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.value {
            Some(value) => write!(f, "{}={value}", self.name),
            None => f.write_str(&self.name),
        }
    }
}

impl Serialize for Setting {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl Setting {
    /// The class, or the name of the attribute, which an interaction has
    /// once.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl Look {
    /// Whether it states nothing.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// `interaction` with this look.
    pub(super) fn write(&self, interaction: &Element) -> Element {
        let mut written = interaction
            .clone()
            .with_optional("expected-length", self.width)
            .with_optional("expected-lines", self.lines);
        let mut classes: Vec<_> = written
            .attribute("class")
            .into_iter()
            .map(ToOwned::to_owned)
            .collect();
        let labels = self.labels.as_ref();
        let labels = labels.and_then(|labels| class_of(labels, &OptionLabels::CLASSES));
        let side = self.words_side.as_ref();
        let side = side.and_then(|side| class_of(side, &Side::CLASSES));
        classes.extend(labels.into_iter().chain(side).map(ToOwned::to_owned));
        classes.extend(self.columns.map(|columns| format!("{COLUMNS}{columns}")));
        for setting in &self.kept {
            match &setting.value {
                Some(value) => written = written.with(&setting.name, value),
                None => classes.push(setting.name.clone()),
            }
        }
        written.attributes.retain(|(name, _)| name != "class");
        let classes = (!classes.is_empty()).then(|| classes.join(" "));
        written.with_optional("class", classes)
    }

    /// The look of `interaction`.
    pub(super) fn read(interaction: &Element) -> Self {
        let number = |name: &str| interaction.attribute(name)?.trim().parse().ok();
        let mut look = Self {
            width: number("expected-length"),
            lines: number("expected-lines"),
            ..Self::default()
        };
        let classes = interaction.attribute("class").unwrap_or_default();
        for class in classes.split_whitespace() {
            let labels = value_of(class, &OptionLabels::CLASSES);
            let side = value_of(class, &Side::CLASSES);
            let columns = class
                .strip_prefix(COLUMNS)
                .and_then(|columns| columns.parse().ok())
                .filter(|columns| (1..=MAX_COLUMNS).contains(columns));
            // Of two classes of one kind, the second is kept beside.
            if look.labels.is_none() && labels.is_some() {
                look.labels = labels;
            } else if look.words_side.is_none() && side.is_some() {
                look.words_side = side;
            } else if look.columns.is_none() && columns.is_some() {
                look.columns = columns;
            } else {
                look.kept.extend(class.parse());
            }
        }
        for (name, value) in &interaction.attributes {
            look.kept.extend(format!("{name}={value}").parse());
        }
        look
    }
}
