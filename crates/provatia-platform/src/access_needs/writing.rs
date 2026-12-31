//! Access needs written into a PNP document, whatever else it states kept.

use provatia_qti::pnp::{
    AdditionalTestingTime, DeclaredTime, Environment, EnvironmentDetail, InvertDisplayPolarity,
    LanguageMode, LanguageSupport, LineReader, LinkIndication, Magnification, MagnificationScope,
    PnpDocument, PnpEntry, ReadingType, SetKind, SetMember, Spoken, SpokenSetting, Support,
    SupportName, SupportSet, TextAppearance, TextAppearanceSetting, TypingEcho, ZoomAmount,
};
use provatia_qti::{Language, Lexical};

use super::reading::font_size_of;
use super::{AccessNeeds, MoreTime, Need, SupportNeed};

impl AccessNeeds {
    /// The text of `held`, or of a new document, once it states these needs
    /// and no other: `held` itself where it already does, and `None` where
    /// nothing is left to state.
    ///
    /// # Panics
    ///
    /// Panics if `held` is no PNP document, which nothing stored is.
    pub(crate) fn written_into(&self, held: Option<&str>) -> Option<String> {
        let mut document = held.map_or_else(
            || PnpDocument {
                content: Vec::new(),
            },
            |held| PnpDocument::read(held).expect("a stored PNP document reads"),
        );
        let before = Self::read(&document);
        if self.states_the_same(&before) {
            return held.map(str::to_owned);
        }
        if before.more_time != self.more_time {
            write_time(&mut document, self.more_time);
        }
        if before.breaks != self.breaks {
            write_breaks(&mut document, self.breaks);
        }
        if before.interface_languages != self.interface_languages {
            write_languages(&mut document, &self.interface_languages);
        }
        let changed = || {
            Need::ALL
                .into_iter()
                .filter(|need| before.given(*need) != self.given(*need))
        };
        // First, since another need may be stated by the same support.
        for need in changed().filter(|need| self.given(*need).is_none()) {
            forget(&mut document, need);
        }
        for (kind, stated) in changed().filter_map(|need| self.given(need)) {
            write_support(&mut document, stated);
            name(&mut document, kind, stated.support.support_name());
        }
        document
            .content
            .retain(|entry| !matches!(entry, PnpEntry::Set(set) if set.members.is_empty()));
        (!document.content.is_empty()).then(|| document.to_xml())
    }

    /// Whether it states what `other` does, its supports in any order.
    fn states_the_same(&self, other: &Self) -> bool {
        self.more_time == other.more_time
            && self.breaks == other.breaks
            && self.interface_languages == other.interface_languages
            && Need::ALL
                .iter()
                .all(|need| self.given(*need) == other.given(*need))
    }

    /// How `need` is stated, and the set that names it.
    fn given(&self, need: Need) -> Option<(SetKind, &SupportNeed)> {
        let active = self
            .active
            .iter()
            .map(|stated| (SetKind::ActivateAtInitialization, stated));
        let offered = self
            .offered
            .iter()
            .map(|stated| (SetKind::ActivateAsOption, stated));
        active
            .chain(offered)
            .find(|(_, stated)| stated.support == need)
    }
}

/// Gives `document` the additional testing time `time`.
fn write_time(document: &mut PnpDocument, time: Option<MoreTime>) {
    unname(document, SupportName::AdditionalTestingTime);
    let Some(time) = time else {
        return remove(document, SupportName::AdditionalTestingTime);
    };
    let declared = match time {
        MoreTime::Multiplier { multiplier } => DeclaredTime::Multiplier(Lexical::new(multiplier)),
        MoreTime::Minutes { minutes } => DeclaredTime::FixedMinutes(Lexical::new(minutes.into())),
        MoreTime::Unlimited => DeclaredTime::Unlimited,
    };
    if let Some(Support::AdditionalTestingTime(held)) =
        support(document, SupportName::AdditionalTestingTime)
    {
        held.time = declared;
    } else {
        add(
            document,
            Support::AdditionalTestingTime(AdditionalTestingTime {
                replaces: Vec::new(),
                time: declared,
            }),
        );
    }
}

/// Grants `document`'s candidate breaks, or no longer does.
fn write_breaks(document: &mut PnpDocument, granted: bool) {
    let environment = document.content.iter_mut().find_map(|entry| match entry {
        PnpEntry::Support(Support::Environment(environment)) => Some(environment),
        _ => None,
    });
    let breaks = granted.then(|| EnvironmentDetail::Breaks(Lexical::new(true)));
    if let Some(environment) = environment {
        environment
            .details
            .retain(|detail| !matches!(detail, EnvironmentDetail::Breaks(_)));
        environment.details.extend(breaks);
        document.content.retain(|entry| {
            !matches!(
                entry,
                PnpEntry::Support(Support::Environment(environment))
                    if environment.details.is_empty() && environment.replaces.is_empty()
            )
        });
    } else if let Some(breaks) = breaks {
        add(
            document,
            Support::Environment(Environment {
                replaces: Vec::new(),
                details: vec![breaks],
            }),
        );
    }
}

/// Gives `document` the languages of the interface `languages`, in order.
fn write_languages(document: &mut PnpDocument, languages: &[Language]) {
    remove(
        document,
        SupportName::Language(LanguageSupport::LanguageOfInterface),
    );
    for language in languages {
        add(
            document,
            Support::Language(
                LanguageSupport::LanguageOfInterface,
                LanguageMode {
                    replaces: Vec::new(),
                    xml_lang: language.clone(),
                },
            ),
        );
    }
}

/// Takes `need` from `document` with its settings; what the look of text has
/// besides its size stays, on or offered as it was.
fn forget(document: &mut PnpDocument, need: Need) {
    if let Some(Support::TextAppearance(appearance)) = support(document, need.support_name()) {
        appearance
            .settings
            .retain(|setting| !matches!(setting, TextAppearanceSetting::FontSize(_)));
        if !appearance.settings.is_empty() {
            return;
        }
    }
    unname(document, need.support_name());
    remove(document, need.support_name());
}

/// Gives `document` the support `stated` names with its setting, the other
/// settings of one it holds kept.
fn write_support(document: &mut PnpDocument, stated: &SupportNeed) {
    let name = stated.support.support_name();
    if support(document, name).is_none() {
        add(document, bare(name));
    }
    let held = support(document, name).expect("it was added where it was missing");
    match held {
        Support::TextAppearance(appearance) => {
            let size = stated.font_size.map(font_size_of).map(Lexical::new);
            appearance
                .settings
                .retain(|setting| !matches!(setting, TextAppearanceSetting::FontSize(_)));
            appearance
                .settings
                .push(TextAppearanceSetting::FontSize(size));
        }
        Support::Magnification(magnification) => {
            magnification.scope = MagnificationScope::AllContent(ZoomAmount {
                zoom_amount: stated.zoom.map(Lexical::new),
            });
        }
        Support::Spoken(spoken) => {
            let read_by = if stated.support == Need::ScreenReader {
                ReadingType::ScreenReader
            } else {
                ReadingType::ComputerReadAloud
            };
            for setting in &mut spoken.settings {
                if let SpokenSetting::ReadingType(reading) = setting {
                    *reading = Some(read_by);
                }
            }
        }
        Support::Language(_, mode) => {
            if let Some(language) = &stated.language {
                mode.xml_lang = language.clone();
            }
        }
        _ => {}
    }
}

/// The support `name` of a need, without a setting but those the profile
/// requires.
fn bare(name: SupportName) -> Support {
    let replaces = Vec::new();
    match name {
        SupportName::TextAppearance => Support::TextAppearance(TextAppearance {
            replaces,
            settings: Vec::new(),
        }),
        SupportName::Magnification => Support::Magnification(Magnification {
            replaces,
            scope: MagnificationScope::AllContent(ZoomAmount { zoom_amount: None }),
        }),
        SupportName::Spoken => Support::Spoken(Spoken {
            replaces,
            settings: vec![
                SpokenSetting::ReadingType(None),
                SpokenSetting::LinkIndication(LinkIndication::None),
                SpokenSetting::TypingEcho(TypingEcho::None),
            ],
        }),
        SupportName::InvertDisplayPolarity => {
            Support::InvertDisplayPolarity(InvertDisplayPolarity {
                replaces,
                foreground: None,
                background: None,
            })
        }
        SupportName::LineReader => Support::LineReader(LineReader {
            replaces,
            highlight_color: None,
        }),
        SupportName::Language(support) => Support::Language(
            support,
            LanguageMode {
                replaces,
                xml_lang: "und".parse().expect("und is a language tag"),
            },
        ),
        SupportName::Simple(support) => Support::Simple(support, replaces),
        SupportName::OnScreenTool(tool) => Support::OnScreenTool(tool),
        SupportName::InputRequirements
        | SupportName::AdditionalTestingTime
        | SupportName::Braille
        | SupportName::LongDescription
        | SupportName::CalculatorOnScreen => unreachable!("{name:?} is no need"),
    }
}

/// The support `name` that `document` gives.
fn support(document: &mut PnpDocument, name: SupportName) -> Option<&mut Support> {
    document.content.iter_mut().find_map(|entry| match entry {
        PnpEntry::Support(support) if support.name() == Some(name) => Some(support),
        _ => None,
    })
}

/// Adds `support` to `document`, before its sets.
fn add(document: &mut PnpDocument, support: Support) {
    let at = document
        .content
        .iter()
        .position(|entry| matches!(entry, PnpEntry::Set(_)))
        .unwrap_or(document.content.len());
    document.content.insert(at, PnpEntry::Support(support));
}

/// Takes the support `name` from `document`.
fn remove(document: &mut PnpDocument, name: SupportName) {
    document.content.retain(
        |entry| !matches!(entry, PnpEntry::Support(support) if support.name() == Some(name)),
    );
}

/// Has the set `kind` of `document` name `support`, and no other set.
fn name(document: &mut PnpDocument, kind: SetKind, support: SupportName) {
    unname(document, support);
    let member = SetMember::Support(support);
    let set = document.content.iter_mut().find_map(|entry| match entry {
        PnpEntry::Set(set) if set.kind == kind => Some(set),
        _ => None,
    });
    if let Some(set) = set {
        set.members.push(member);
    } else {
        document.content.push(PnpEntry::Set(SupportSet {
            kind,
            members: vec![member],
        }));
    }
}

/// Has no set of `document` name `support`.
fn unname(document: &mut PnpDocument, support: SupportName) {
    for entry in &mut document.content {
        if let PnpEntry::Set(set) = entry {
            set.members
                .retain(|member| *member != SetMember::Support(support));
        }
    }
}
