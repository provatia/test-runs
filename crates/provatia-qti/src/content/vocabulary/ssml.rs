//! The declarations of SSML 1.1, by which the reader checks SSML in content:
//! each element with its attributes, their types, and its content; and those
//! of the attributes of the XML namespace, which SSML takes from its schema.
//!
//! They are those of the schemas that the QTI 3.0.1 XSD imports,
//! <https://purl.imsglobal.org/spec/ssml/v1p1/schema/xsd/ssmlv1p1-core.xsd>,
//! which redefines two types of `synthesis-nonamespace.xsd` beside it, and
//! <https://purl.imsglobal.org/spec/w3/2001/schema/xsd/xml.xsd>.
//
// This module is derived from those schemas, which 1EdTech publishes with the
// amendments their documentation lists. Their declarations were written in the
// form of this module on 2026-12-16; nothing of them is kept as written but
// their names, values, and patterns. The notices of the two files of SSML
// follow, and the notice the W3C Document License,
// https://www.w3.org/copyright/document-license-2023/, requires for the schema
// of the XML namespace, https://www.w3.org/2001/xml.xsd.
//
// Copyright 1998-2008 W3C (MIT, ERCIM, Keio), All Rights Reserved. Permission
// to use, copy, modify and distribute the SSML schema and its accompanying
// documentation for any purpose and without fee is hereby granted in
// perpetuity, provided that the above copyright notice and this paragraph
// appear in all copies. The copyright holders make no representation about the
// suitability of the schema for any purpose. It is provided "as is" without
// expressed or implied warranty.
//
// Copyright 1998-2008 W3C (MIT, ERCIM, Keio), All Rights Reserved. Permission
// to use, copy, modify and distribute the SSML core schema and its accompanying
// documentation for any purpose and without fee is hereby granted in
// perpetuity, provided that the above copyright notice and this paragraph
// appear in all copies. The copyright holders make no representation about the
// suitability of the schema for any purpose. It is provided "as is" without
// expressed or implied warranty.
//
// Copyright © 2023 W3C®. This software or document includes material copied
// from or derived from the schema document for the XML namespace,
// https://www.w3.org/2001/xml.xsd.

use super::grammar::Particle::{Choice, Element, Local, Many, Optional, Sequence};
use super::grammar::{
    Attributes, Content, Declaration, Group, Namespaces, Particle, Process, declare, optional,
    required,
};
use super::simple_type::{
    ANY, ID, IDREF, LANGUAGE, NMTOKEN, NMTOKENS, NON_NEGATIVE_INTEGER, POSITIVE_INTEGER, QNAME,
    SimpleType, pattern,
};
use crate::read::FromText;
use crate::simple_types::Decimal;

pub(crate) const NAMESPACE: &str = "http://www.w3.org/2001/10/synthesis";

/// The elements declared abstract, as [`super::mathml::ABSTRACT`] lists
/// those of MathML.
pub(super) const ABSTRACT: &str = "aws struct";

/// The elements declared at the top level, which a wildcard finds.
pub(super) static ELEMENTS: &[(Group, &[Declaration])] = &[
    (Group::WithinSentence, WITHIN_SENTENCE),
    (Group::Structure, STRUCTURE),
    (Group::Part, PARTS),
];

static WITHIN_SENTENCE: &[Declaration] = &[
    declare(
        "token w",
        Content::Mixed(&Many(&Choice(&[
            Element("audio"),
            Element("break"),
            Element("emphasis"),
            Element("mark"),
            Element("phoneme"),
            Element("prosody"),
            Element("say-as"),
            Element("sub"),
            Element("voice"),
            OTHER_ELEMENT,
        ]))),
        &[
            OTHER,
            LANGUAGE_AND_FAILURE,
            &[
                optional("xml:id", &ID),
                optional("role", &SimpleType::list(&QNAME, 0)),
            ],
        ],
    ),
    declare(
        "voice",
        Content::Mixed(&Many(&SENTENCE_OR_STRUCTURE)),
        &[
            OTHER,
            &[
                optional(
                    "gender",
                    &SimpleType::Union(&[&SimpleType::Text("male female neutral"), &EMPTY]),
                ),
                optional("age", &SimpleType::Union(&[&NON_NEGATIVE_INTEGER, &EMPTY])),
                optional("variant", &SimpleType::Union(&[&POSITIVE_INTEGER, &EMPTY])),
                optional("name", &ANY),
                optional("languages", &SimpleType::Union(&[&NMTOKENS, &EMPTY])),
                optional("required ordering", &VOICE_FEATURES),
                optional(
                    "onvoicefailure",
                    &SimpleType::Text("priorityselect keepexisting processorchoice"),
                ),
            ],
        ],
    ),
    declare(
        "prosody",
        Content::Mixed(&Many(&SENTENCE_OR_STRUCTURE)),
        &[
            OTHER,
            &[
                optional("pitch range", &PITCH),
                optional("contour", &SimpleType::list(&CONTOUR_POINT, 0)),
                optional("rate", &RATE),
                optional("duration", &DURATION),
                optional("volume", &VOLUME),
            ],
        ],
    ),
    declare(
        "audio",
        Content::Mixed(&Many(&Choice(&[
            SENTENCE_OR_STRUCTURE,
            Element("desc"),
            OTHER_ELEMENT,
        ]))),
        &[
            OTHER,
            FETCHING,
            &[
                optional("src", &ANY),
                optional("fetchhint", &SimpleType::Text("safe prefetch")),
            ],
        ],
    ),
    declare(
        "emphasis",
        Content::Mixed(&Many(&SENTENCE_PART)),
        &[
            OTHER,
            &[optional(
                "level",
                &SimpleType::Text("strong moderate none reduced"),
            )],
        ],
    ),
    declare("sub", TEXT, &[OTHER, &[required("alias", &ANY)]]),
    declare(
        "say-as",
        TEXT,
        &[
            OTHER,
            &[
                required("interpret-as", &NMTOKEN),
                optional("format detail", &NMTOKEN),
            ],
        ],
    ),
    declare(
        "phoneme",
        TEXT,
        &[
            OTHER,
            &[
                required("ph", &ANY),
                optional("alphabet", &ALPHABET),
                optional("type", &SimpleType::Text("default ruby")),
            ],
        ],
    ),
    declare(
        "break",
        NO_TEXT,
        &[
            OTHER,
            &[
                optional("time", &DURATION),
                optional(
                    "strength",
                    &SimpleType::Text("none x-weak weak medium strong x-strong"),
                ),
            ],
        ],
    ),
    declare("mark", NO_TEXT, &[OTHER, &[required("name", &ANY)]]),
    declare(
        "lang",
        Content::Mixed(&Many(&Choice(&[SENTENCE_OR_STRUCTURE, OTHER_ELEMENT]))),
        &[
            OTHER,
            &[
                required("xml:lang", &LANGUAGE),
                optional("onlangfailure", &LANGUAGE_FAILURE),
            ],
        ],
    ),
];

static STRUCTURE: &[Declaration] = &[
    declare(
        "p",
        Content::Mixed(&Many(&Choice(&[SENTENCE_PART, Element("s")]))),
        &[OTHER, LANGUAGE_AND_FAILURE, &[optional("xml:id", &ID)]],
    ),
    declare(
        "s",
        Content::Mixed(&Many(&SENTENCE_PART)),
        &[OTHER, LANGUAGE_AND_FAILURE, &[optional("xml:id", &ID)]],
    ),
];

static PARTS: &[Declaration] = &[
    declare(
        "speak",
        Content::Mixed(&Sequence(&[
            Many(&Choice(&[
                Local(|| &META),
                Local(|| &METADATA),
                Local(|| &LEXICON),
                OTHER_ELEMENT,
            ])),
            Optional(&Sequence(&[
                SENTENCE_OR_STRUCTURE,
                Many(&Choice(&[SENTENCE_OR_STRUCTURE, OTHER_ELEMENT])),
            ])),
        ])),
        &[
            OTHER,
            &[
                required("version", &NMTOKEN),
                required("xml:lang", &LANGUAGE),
                optional("xml:base startmark endmark", &ANY),
                optional("onlangfailure", &LANGUAGE_FAILURE),
            ],
        ],
    ),
    declare("desc", TEXT, &[OTHER, LANGUAGE_AND_FAILURE]),
    declare(
        "lookup",
        Content::Mixed(&Many(&Choice(&[SENTENCE_OR_STRUCTURE, OTHER_ELEMENT]))),
        &[OTHER, &[required("ref", &IDREF)]],
    ),
];

/// The elements the schema declares only at the start of a `speak`.
pub(super) static META: Declaration = declare(
    "meta",
    NO_TEXT,
    &[
        OTHER,
        &[
            optional("name http-equiv", &NMTOKEN),
            required("content", &ANY),
        ],
    ],
);
pub(super) static METADATA: Declaration = declare(
    "metadata",
    NO_TEXT,
    &[&[Attributes::Other {
        namespaces: Namespaces::Any,
        process: Process::Strict,
    }]],
);
pub(super) static LEXICON: Declaration = declare(
    "lexicon",
    NO_TEXT,
    &[
        OTHER,
        FETCHING,
        &[
            required("uri", &ANY),
            required("xml:id", &ID),
            optional("type", &ANY),
        ],
    ],
);

/// The attributes the schema of the XML namespace declares, by which a
/// wildcard checks them.
pub(super) static XML_ATTRIBUTES: &[Attributes] = &[
    optional("xml:base", &ANY),
    optional("xml:id", &ID),
    optional("xml:lang", &LANGUAGE),
    optional("xml:space", &SimpleType::Token("default preserve")),
];

const OTHER_ELEMENT: Particle = Particle::Any(Namespaces::Other(NAMESPACE));

/// Elements of other namespaces, with text and without.
const TEXT: Content = Content::Mixed(&Many(&OTHER_ELEMENT));
const NO_TEXT: Content = Content::Elements(&Many(&OTHER_ELEMENT));

/// What a sentence holds.
const SENTENCE_PART: Particle = Choice(&[
    Particle::Group(Group::WithinSentence),
    Element("lookup"),
    OTHER_ELEMENT,
]);

/// What a sentence holds, or a sentence or a paragraph.
const SENTENCE_OR_STRUCTURE: Particle = Choice(&[
    Particle::Group(Group::WithinSentence),
    Particle::Group(Group::Structure),
    Element("lookup"),
]);

/// The wildcard of every element but `metadata`.
const OTHER: &[Attributes] = &[Attributes::Other {
    namespaces: Namespaces::Other(NAMESPACE),
    process: Process::Lax,
}];

const LANGUAGE_AND_FAILURE: &[Attributes] = &[
    optional("xml:lang", &LANGUAGE),
    optional("onlangfailure", &LANGUAGE_FAILURE),
];

const FETCHING: &[Attributes] = &[
    optional("fetchtimeout", &DURATION),
    optional("maxage maxstale", &NON_NEGATIVE_INTEGER),
];

static EMPTY: SimpleType = SimpleType::checked("the empty string", str::is_empty);

static LANGUAGE_FAILURE: SimpleType =
    SimpleType::Text("changevoice ignoretext ignorelang processorchoice");

static VOICE_FEATURES: SimpleType =
    SimpleType::list(&SimpleType::Text("name languages gender age variant"), 0);

static DURATION: SimpleType = pattern!(
    "a time such as 250ms or 3s",
    r"(\+)?([0-9]*\.)?[0-9]+(ms|s)",
);

static ALPHABET: SimpleType = pattern!("ipa, or a name that begins with x-", "(ipa|x-.*)");

// In the patterns that follow, `.` is the schema's: it stands where a decimal
// point was meant, and matches any character.

static PITCH: SimpleType = SimpleType::Union(&[
    &FREQUENCY,
    &RELATIVE_FREQUENCY,
    &RELATIVE_PERCENTAGE,
    &SEMITONES,
    &SimpleType::Text("x-high high medium low x-low default"),
]);
static FREQUENCY: SimpleType = pattern!(
    "a frequency such as 120Hz",
    "([0-9]+|[0-9]+.[0-9]*|[0-9]*.[0-9]+)Hz",
);
static RELATIVE_FREQUENCY: SimpleType = pattern!(
    "a change such as +10Hz",
    r"[+\-]([0-9]+|[0-9]+.[0-9]*|[0-9]*.[0-9]+)Hz",
);
static RELATIVE_PERCENTAGE: SimpleType = pattern!(
    "a percentage such as +10%",
    r"[+\-]?([0-9]+|[0-9]+.[0-9]*|[0-9]*.[0-9]+)%",
);
static SEMITONES: SimpleType = pattern!(
    "a change such as +2st",
    r"[+\-]([0-9]+|[0-9]+.[0-9]*|[0-9]*.[0-9]+)st",
);

static CONTOUR_POINT: SimpleType = pattern!(
    "a position and a pitch such as (50%,+10Hz)",
    r"\(([0-9]+|[0-9]+.[0-9]*|[0-9]*.[0-9]+)%,(([0-9]+|[0-9]+.[0-9]*|[0-9]*.[0-9]+)Hz|[+\-]([0-9]+|[0-9]+.[0-9]*|[0-9]*.[0-9]+)Hz|[+\-]?([0-9]+|[0-9]+.[0-9]*|[0-9]*.[0-9]+)%|[+\-]([0-9]+|[0-9]+.[0-9]*|[0-9]*.[0-9]+)st|x-high|high|medium|low|x-low|default)\)",
);

static RATE: SimpleType = SimpleType::Union(&[
    &NON_NEGATIVE_DECIMAL,
    &PERCENTAGE,
    &SimpleType::Text("x-fast fast medium slow x-slow default"),
]);
static NON_NEGATIVE_DECIMAL: SimpleType =
    SimpleType::checked("a number that is not negative", |value| {
        Decimal::from_text(value).is_some()
            && (!value.contains('-') || !value.contains(|digit| matches!(digit, '1'..='9')))
    });
static PERCENTAGE: SimpleType = pattern!(
    "a percentage such as 80%",
    "([0-9]+|[0-9]+.[0-9]*|[0-9]*.[0-9]+)%",
);

static VOLUME: SimpleType = SimpleType::Union(&[
    &DECIBELS,
    &SimpleType::Text("silent x-soft soft medium loud x-loud default"),
]);
static DECIBELS: SimpleType = pattern!("a change such as +6dB", r"(\+|-)?([0-9]*\.)?[0-9]+dB");
