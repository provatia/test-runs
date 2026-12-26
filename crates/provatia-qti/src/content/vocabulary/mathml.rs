//! The declarations of MathML 3, by which the reader checks MathML in
//! content: each element with its attributes, their types, and its content.
//!
//! They are those of the schema that the QTI 3.0.1 XSD imports,
//! <https://purl.imsglobal.org/spec/mathml/v3p0/schema/xsd/mathml3.xsd>, and
//! the groups follow those the schema names.
//
// This module is derived from that schema, which 1EdTech publishes as a copy,
// but for whitespace, of the schema W3C publishes at
// https://www.w3.org/Math/XMLSchema/mathml3/ and generated from the RELAX NG
// schema of MathML 3, https://www.w3.org/Math/RelaxNG/mathml3/. Its
// declarations were written in the form of this module on 2026-12-16; nothing
// of it is kept as written but its names, values, and patterns. The notice of
// the RELAX NG schema, and the licence it names, follow.
//
// Copyright 1998-2014 W3C (MIT, ERCIM, Keio, Beihang)
//
// Use and distribution of this code are permitted under the terms W3C Software
// Notice and License
// http://www.w3.org/Consortium/Legal/2002/copyright-software-20021231
//
// This work (and included software, documentation such as READMEs, or other
// related items) is being provided by the copyright holders under the following
// license.
//
// License
//
// By obtaining, using and/or copying this work, you (the licensee) agree that
// you have read, understood, and will comply with the following terms and
// conditions.
//
// Permission to copy, modify, and distribute this software and its
// documentation, with or without modification, for any purpose and without fee
// or royalty is hereby granted, provided that you include the following on ALL
// copies of the software and documentation or portions thereof, including
// modifications:
//
// - The full text of this NOTICE in a location viewable to users of the
//   redistributed or derivative work.
//
// - Any pre-existing intellectual property disclaimers, notices, or terms and
//   conditions. If none exist, the W3C Software Short Notice should be included
//   (hypertext is preferred, text is permitted) within the body of any
//   redistributed or derivative code.
//
// - Notice of any changes or modifications to the files, including the date
//   changes were made. (We recommend you provide URIs to the location from
//   which the code is derived.)
//
// Disclaimers
//
// THIS SOFTWARE AND DOCUMENTATION IS PROVIDED "AS IS," AND COPYRIGHT HOLDERS
// MAKE NO REPRESENTATIONS OR WARRANTIES, EXPRESS OR IMPLIED, INCLUDING BUT NOT
// LIMITED TO, WARRANTIES OF MERCHANTABILITY OR FITNESS FOR ANY PARTICULAR
// PURPOSE OR THAT THE USE OF THE SOFTWARE OR DOCUMENTATION WILL NOT INFRINGE
// ANY THIRD PARTY PATENTS, COPYRIGHTS, TRADEMARKS OR OTHER RIGHTS.
//
// COPYRIGHT HOLDERS WILL NOT BE LIABLE FOR ANY DIRECT, INDIRECT, SPECIAL OR
// CONSEQUENTIAL DAMAGES ARISING OUT OF ANY USE OF THE SOFTWARE OR
// DOCUMENTATION.
//
// The name and trademarks of copyright holders may NOT be used in advertising
// or publicity pertaining to the software without specific, written prior
// permission. Title to copyright in this software and any associated
// documentation will at all times remain with copyright holders.

use super::grammar::Particle::{Choice, Element, Local, Many, Optional, Sequence};
use super::grammar::{
    Attributes, Content, Declaration, Group, Namespaces, Particle, Process, declare, optional,
    required,
};
use super::simple_type::{
    ANY, BASE64_BINARY, DECIMAL, ID, INTEGER, NCNAME, NMTOKENS, NON_NEGATIVE_INTEGER,
    POSITIVE_INTEGER, SimpleType, UNSIGNED_LONG, pattern,
};

pub(crate) const NAMESPACE: &str = "http://www.w3.org/1998/Math/MathML";

/// The elements declared at the top level, which a wildcard finds.
pub(super) static ELEMENTS: &[(Group, &[Declaration])] = &[
    (Group::ContentExpression, CONTENT_EXPRESSIONS),
    (Group::PresentationExpression, PRESENTATION_EXPRESSIONS),
    (Group::Part, PARTS),
];

/// The elements declared abstract, separated by spaces: each names those
/// that may stand in its place, and no document may hold it.
pub(super) const ABSTRACT: &str = "\
    DeprecatedContExp Differential-Operator.class MalignExpression PresentationExpression \
    TableCellExpression TableRowExpression TokenExpression binary-linalg.class \
    binary-logical.class binary-reln.class binary-set.class constant-arith.class \
    constant-set.class int.class interval.class lambda.class limit.class nary-arith.class \
    nary-constructor.class nary-functional.class nary-linalg.class nary-logical.class \
    nary-minmax.class nary-reln.class nary-set-reln.class nary-set.class \
    nary-setlist-constructor.class nary-stats.class partialdiff.class product.class \
    quantifier.class sum.class unary-elementary.class unary-functional.class \
    unary-linalg.class unary-logical.class unary-set.class unary-veccalc.class";

static CONTENT_EXPRESSIONS: &[Declaration] = &[
    declare(
        "cn",
        Content::Mixed(&Many(&Choice(&[
            Element("mglyph"),
            Element("sep"),
            PRESENTATION_EXPRESSION,
        ]))),
        &[COMMON, DEFINITION, &[optional("type base", &ANY)]],
    ),
    declare(
        "ci",
        GLYPHS_AND_PRESENTATION,
        &[COMMON, DEFINITION, &[optional("type", &ANY)]],
    ),
    declare(
        "csymbol",
        GLYPHS_AND_PRESENTATION,
        &[
            COMMON,
            DEFINITION,
            &[optional("type", &ANY), optional("cd", &NCNAME)],
        ],
    ),
    declare(
        "apply bind",
        Content::Elements(&Sequence(&[
            CONTENT_EXPRESSION,
            BOUND_VARIABLES,
            Many(&Choice(&[
                DOMAIN_QUALIFIER,
                Element("degree"),
                Element("momentabout"),
                Element("logbase"),
            ])),
            Many(&CONTENT_EXPRESSION),
        ])),
        &[COMMON],
    ),
    declare("share", Content::Empty, &[COMMON, SOURCE]),
    declare(
        "cerror",
        Content::Elements(&Sequence(&[Element("csymbol"), Many(&CONTENT_EXPRESSION)])),
        &[COMMON],
    ),
    declare(
        "cbytes",
        Content::Text(&BASE64_BINARY),
        &[COMMON, DEFINITION],
    ),
    declare("cs", TEXT, &[COMMON, DEFINITION]),
    declare(
        "piecewise",
        Content::Elements(&Many(&Choice(&[Element("piece"), Element("otherwise")]))),
        &[COMMON, DEFINITION],
    ),
    declare("reln", Content::Elements(&Many(&CONTENT_EXPRESSION)), &[]),
    declare("fn", Content::Elements(&CONTENT_EXPRESSION), &[]),
    declare(
        "declare",
        Content::Elements(&Sequence(&[CONTENT_EXPRESSION, Many(&CONTENT_EXPRESSION)])),
        &[
            DEFINITION,
            &[
                optional("type scope", &ANY),
                optional("nargs", &NON_NEGATIVE_INTEGER),
                optional(
                    "occurrence",
                    &SimpleType::Token("prefix infix function-model"),
                ),
            ],
        ],
    ),
    declare(
        "interval",
        Content::Elements(&Sequence(&[CONTENT_EXPRESSION, CONTENT_EXPRESSION])),
        &[COMMON, DEFINITION, &[optional("closure", &ANY)]],
    ),
    declare(
        "lambda",
        Content::Elements(&Sequence(&[
            BOUND_VARIABLES,
            DOMAIN_QUALIFIERS,
            CONTENT_EXPRESSION,
        ])),
        &[COMMON, DEFINITION],
    ),
    declare(
        "set",
        CONSTRUCTOR,
        &[COMMON, DEFINITION, &[optional("type", &ANY)]],
    ),
    declare(
        "list",
        CONSTRUCTOR,
        &[
            COMMON,
            DEFINITION,
            &[optional(
                "order",
                &SimpleType::Token("numeric lexicographic"),
            )],
        ],
    ),
    declare(
        "vector matrix matrixrow",
        CONSTRUCTOR,
        &[COMMON, DEFINITION],
    ),
    declare(
        "tendsto",
        Content::Empty,
        &[COMMON, DEFINITION, &[optional("type", &ANY)]],
    ),
    // The functions, operators, relations, and constants.
    declare(
        "inverse ident domain codomain image ln log moment compose quotient divide minus power \
         rem root factorial abs conjugate arg real imaginary floor ceiling exp max min plus \
         times gcd lcm and or xor not implies equivalent forall exists eq gt lt geq leq neq \
         approx factorof int diff partialdiff divergence grad curl laplacian union intersect \
         cartesianproduct in notin notsubset notprsubset setdiff subset prsubset card sum \
         product limit sin cos tan sec csc cot sinh cosh tanh sech csch coth arcsin arccos \
         arctan arccosh arccot arccoth arccsc arccsch arcsec arcsech arcsinh arctanh mean sdev \
         variance median mode determinant transpose selector vectorproduct scalarproduct \
         outerproduct integers reals rationals naturalnumbers complexes primes emptyset \
         exponentiale imaginaryi notanumber true false pi eulergamma infinity",
        Content::Empty,
        &[COMMON, DEFINITION],
    ),
];

static PRESENTATION_EXPRESSIONS: &[Declaration] = &[
    declare(
        "mi mn mtext",
        TOKEN_CONTENT,
        &[COMMON, COLORS, TOKEN, DEPRECATED_TOKEN],
    ),
    declare(
        "mo",
        TOKEN_CONTENT,
        &[
            COMMON,
            COLORS,
            TOKEN,
            DEPRECATED_TOKEN,
            INDENTATION,
            &[
                optional("form", &SimpleType::Token("prefix infix postfix")),
                optional(
                    "fence separator stretchy symmetric largeop movablelimits accent",
                    &BOOLEAN,
                ),
                optional("lspace rspace minsize lineleading", &LENGTH),
                optional("maxsize", &MAXIMUM_SIZE),
                optional("linebreak", &LINE_BREAK),
                optional("linebreakstyle", &LINE_BREAK_STYLE),
                optional("linebreakmultchar", &ANY),
            ],
        ],
    ),
    declare(
        "mspace",
        Content::Empty,
        &[
            COMMON,
            COLORS,
            TOKEN,
            DEPRECATED_TOKEN,
            INDENTATION,
            &[
                optional("width height depth", &LENGTH),
                optional(
                    "linebreak",
                    &SimpleType::Token("auto newline nobreak goodbreak badbreak indentingnewline"),
                ),
            ],
        ],
    ),
    declare(
        "ms",
        TOKEN_CONTENT,
        &[
            COMMON,
            COLORS,
            TOKEN,
            DEPRECATED_TOKEN,
            &[optional("lquote rquote", &ANY)],
        ],
    ),
    declare(
        "malignmark",
        Content::Empty,
        &[COMMON, COLORS, &[optional("edge", &EDGE)]],
    ),
    declare(
        "maligngroup",
        Content::Empty,
        &[COMMON, COLORS, &[optional("groupalign", &GROUP_ALIGNMENT)]],
    ),
    declare(
        "mrow",
        MATH_EXPRESSIONS,
        &[COMMON, COLORS, &[optional("dir", &DIRECTION)]],
    ),
    declare(
        "mfrac",
        TWO_EXPRESSIONS,
        &[
            COMMON,
            COLORS,
            &[
                optional("linethickness", &LINE_THICKNESS),
                optional("numalign denomalign", &HORIZONTAL_ALIGNMENT),
                optional("bevelled", &BOOLEAN),
            ],
        ],
    ),
    declare("msqrt merror mphantom", MATH_EXPRESSIONS, &[COMMON, COLORS]),
    declare("mroot", TWO_EXPRESSIONS, &[COMMON, COLORS]),
    declare(
        "mstyle",
        MATH_EXPRESSIONS,
        &[
            COMMON,
            COLORS,
            STYLE,
            INDENTATION,
            DEPRECATED_TOKEN,
            &[optional(
                "veryverythinmathspace verythinmathspace thinmathspace mediummathspace \
                 thickmathspace verythickmathspace veryverythickmathspace",
                &LENGTH,
            )],
        ],
    ),
    declare(
        "mpadded",
        MATH_EXPRESSIONS,
        &[
            COMMON,
            COLORS,
            &[optional(
                "height depth width lspace voffset",
                &PADDED_LENGTH,
            )],
        ],
    ),
    declare(
        "mfenced",
        MATH_EXPRESSIONS,
        &[COMMON, COLORS, &[optional("open close separators", &ANY)]],
    ),
    declare(
        "menclose",
        MATH_EXPRESSIONS,
        &[COMMON, COLORS, &[optional("notation", &ANY)]],
    ),
    declare("msub", TWO_EXPRESSIONS, &[COMMON, COLORS, SUBSCRIPT]),
    declare("msup", TWO_EXPRESSIONS, &[COMMON, COLORS, SUPERSCRIPT]),
    declare(
        "msubsup",
        THREE_EXPRESSIONS,
        &[COMMON, COLORS, SUBSCRIPT, SUPERSCRIPT],
    ),
    declare(
        "munder",
        TWO_EXPRESSIONS,
        &[
            COMMON,
            COLORS,
            &[
                optional("accentunder", &BOOLEAN),
                optional("align", &HORIZONTAL_ALIGNMENT),
            ],
        ],
    ),
    declare(
        "mover",
        TWO_EXPRESSIONS,
        &[
            COMMON,
            COLORS,
            &[
                optional("accent", &BOOLEAN),
                optional("align", &HORIZONTAL_ALIGNMENT),
            ],
        ],
    ),
    declare(
        "munderover",
        THREE_EXPRESSIONS,
        &[
            COMMON,
            COLORS,
            &[
                optional("accent accentunder", &BOOLEAN),
                optional("align", &HORIZONTAL_ALIGNMENT),
            ],
        ],
    ),
    declare(
        "mmultiscripts",
        Content::Elements(&Sequence(&[
            MATH_EXPRESSION,
            SCRIPT_PAIRS,
            Optional(&Sequence(&[Element("mprescripts"), SCRIPT_PAIRS])),
        ])),
        &[COMMON, COLORS, SUBSCRIPT, SUPERSCRIPT],
    ),
    declare(
        "mtable",
        Content::Elements(&Many(&Choice(&[Element("mtr"), Element("mlabeledtr")]))),
        &[
            COMMON,
            COLORS,
            &[
                optional("align", &BLOCK_ALIGNMENT),
                optional("rowalign", &VERTICAL_ALIGNMENTS),
                optional("columnalign", &COLUMN_ALIGNMENTS),
                optional("groupalign", &GROUP_ALIGNMENT_LISTS),
                optional("alignmentscope", &BOOLEANS),
                optional("columnwidth", &COLUMN_WIDTHS),
                optional(
                    "width",
                    &SimpleType::Union(&[&LENGTH, &SimpleType::Token("auto")]),
                ),
                optional("rowspacing columnspacing", &LENGTHS),
                optional("rowlines columnlines", &LINE_STYLES),
                optional("frame", &LINE_STYLE),
                optional("framespacing", &TWO_LENGTHS),
                optional("equalrows equalcolumns displaystyle", &BOOLEAN),
                optional("side", &SIDE),
                optional("minlabelspacing", &LENGTH),
            ],
        ],
    ),
    declare(
        "mstack",
        Content::Elements(&Many(&STACK_EXPRESSION)),
        &[
            COMMON,
            COLORS,
            &[
                optional("align", &BLOCK_ALIGNMENT),
                optional("stackalign", &GROUP_ALIGNMENT),
                optional("charalign", &HORIZONTAL_ALIGNMENT),
                optional("charspacing", &CHARACTER_SPACING),
            ],
        ],
    ),
    declare(
        "mlongdiv",
        Content::Elements(&Sequence(&[
            STACK_EXPRESSION,
            STACK_EXPRESSION,
            STACK_EXPRESSION,
            Many(&STACK_EXPRESSION),
        ])),
        &[
            COMMON,
            COLORS,
            &[
                optional("position shift", &INTEGER),
                optional("longdivstyle", &LONG_DIVISION_STYLE),
            ],
        ],
    ),
    declare(
        "maction",
        Content::Elements(&Sequence(&[MATH_EXPRESSION, Many(&MATH_EXPRESSION)])),
        &[
            COMMON,
            COLORS,
            &[
                required("actiontype", &ANY),
                optional("selection", &POSITIVE_INTEGER),
            ],
        ],
    ),
];

static PARTS: &[Declaration] = &[
    declare(
        "math",
        MATH_EXPRESSIONS,
        &[
            COMMON,
            COLORS,
            STYLE,
            INDENTATION,
            &[
                optional("display", &SimpleType::Token("block inline")),
                optional("maxwidth altimg-width altimg-height", &LENGTH),
                optional(
                    "overflow",
                    &SimpleType::Token("linebreak scroll elide truncate scale"),
                ),
                optional("altimg alttext cdgroup mode macros", &ANY),
                optional(
                    "altimg-valign",
                    &SimpleType::Union(&[&LENGTH, &SimpleType::Token("top middle bottom")]),
                ),
            ],
        ],
    ),
    declare("annotation", TEXT, ANNOTATION_ATTRIBUTES),
    declare(
        "annotation-xml",
        Content::Elements(&Particle::Any(Namespaces::Any)),
        ANNOTATION_ATTRIBUTES,
    ),
    declare(
        "bvar",
        Content::Elements(&Many(&Choice(&[
            Element("ci"),
            Local(|| &IDENTIFIER_SEMANTICS),
            Element("degree"),
        ]))),
        &[COMMON],
    ),
    declare("sep", Content::Empty, &[]),
    declare(
        "domainofapplication condition lowlimit uplimit degree momentabout logbase",
        Content::Elements(&CONTENT_EXPRESSION),
        &[],
    ),
    declare(
        "piece",
        Content::Elements(&Sequence(&[CONTENT_EXPRESSION, CONTENT_EXPRESSION])),
        &[COMMON, DEFINITION],
    ),
    declare(
        "otherwise",
        Content::Elements(&CONTENT_EXPRESSION),
        &[COMMON, DEFINITION],
    ),
    declare(
        "mglyph",
        Content::Empty,
        &[
            COMMON,
            COLORS,
            SOURCE,
            DEPRECATED_TOKEN,
            &[
                optional("width height valign", &LENGTH),
                optional("alt", &ANY),
                optional("index", &INTEGER),
                optional("mathvariant", &VARIANT),
                optional("mathsize", &SIZE),
            ],
        ],
    ),
    declare("none mprescripts", Content::Empty, &[COMMON, COLORS]),
    declare(
        "mtr",
        Content::Elements(&Many(&Element("mtd"))),
        ROW_ATTRIBUTES,
    ),
    declare(
        "mlabeledtr",
        Content::Elements(&Sequence(&[Element("mtd"), Many(&Element("mtd"))])),
        ROW_ATTRIBUTES,
    ),
    declare(
        "mtd",
        MATH_EXPRESSIONS,
        &[
            COMMON,
            COLORS,
            &[
                optional("rowspan columnspan", &POSITIVE_INTEGER),
                optional("rowalign", &VERTICAL_ALIGNMENT),
                optional("columnalign", &HORIZONTAL_ALIGNMENT),
                optional("groupalign", &SimpleType::list(&GROUP_ALIGNMENT, 1)),
            ],
        ],
    ),
    declare(
        "msline",
        Content::Empty,
        &[
            COMMON,
            COLORS,
            &[
                optional("position", &INTEGER),
                optional("length", &UNSIGNED_LONG),
                optional("leftoverhang rightoverhang", &LENGTH),
                optional("mslinethickness", &LINE_THICKNESS),
            ],
        ],
    ),
    declare(
        "msgroup",
        Content::Elements(&Many(&STACK_EXPRESSION)),
        &[COMMON, COLORS, &[optional("position shift", &INTEGER)]],
    ),
    declare(
        "msrow",
        Content::Elements(&Many(&EXPRESSION_OR_NONE)),
        &[COMMON, COLORS, &[optional("position", &INTEGER)]],
    ),
    declare(
        "mscarries",
        Content::Elements(&Many(&Choice(&[EXPRESSION_OR_NONE, Element("mscarry")]))),
        &[
            COMMON,
            COLORS,
            CARRY,
            &[
                optional("position", &INTEGER),
                optional("scriptsizemultiplier", &DECIMAL),
            ],
        ],
    ),
    declare(
        "mscarry",
        Content::Elements(&Many(&EXPRESSION_OR_NONE)),
        &[COMMON, COLORS, CARRY],
    ),
];

/// The `semantics` around an expression. The schema declares `semantics`
/// only inside the content models that admit it.
pub(super) static SEMANTICS: Declaration = declare(
    "semantics",
    Content::Elements(&Sequence(&[MATH_EXPRESSION, ANNOTATIONS])),
    SEMANTICS_ATTRIBUTES,
);

/// The `semantics` around the identifier of a bound variable.
static IDENTIFIER_SEMANTICS: Declaration = declare(
    "semantics",
    Content::Elements(&Sequence(&[
        Choice(&[Element("ci"), Local(|| &IDENTIFIER_SEMANTICS)]),
        ANNOTATIONS,
    ])),
    SEMANTICS_ATTRIBUTES,
);

const TEXT: Content = Content::Mixed(&Sequence(&[]));

const CONTENT_EXPRESSION: Particle = Particle::Group(Group::ContentExpression);
const PRESENTATION_EXPRESSION: Particle = Particle::Group(Group::PresentationExpression);

/// An expression of either kind.
const MATH_EXPRESSION: Particle = Choice(&[
    CONTENT_EXPRESSION,
    PRESENTATION_EXPRESSION,
    Local(|| &SEMANTICS),
]);

const MATH_EXPRESSIONS: Content = Content::Elements(&Many(&MATH_EXPRESSION));
const TWO_EXPRESSIONS: Content = Content::Elements(&Sequence(&[MATH_EXPRESSION, MATH_EXPRESSION]));
const THREE_EXPRESSIONS: Content = Content::Elements(&Sequence(&[
    MATH_EXPRESSION,
    MATH_EXPRESSION,
    MATH_EXPRESSION,
]));

/// The content of a token element: text, glyphs, and alignment marks.
const TOKEN_CONTENT: Content =
    Content::Mixed(&Many(&Choice(&[Element("mglyph"), Element("malignmark")])));

const GLYPHS_AND_PRESENTATION: Content = Content::Mixed(&Many(&Choice(&[
    Element("mglyph"),
    PRESENTATION_EXPRESSION,
])));

const EXPRESSION_OR_NONE: Particle = Choice(&[MATH_EXPRESSION, Element("none")]);

/// A subscript and a superscript, any number of times.
const SCRIPT_PAIRS: Particle = Many(&Sequence(&[EXPRESSION_OR_NONE, EXPRESSION_OR_NONE]));

/// A row of elementary mathematics, in an `mstack` or an `mlongdiv`.
const STACK_EXPRESSION: Particle = Choice(&[
    MATH_EXPRESSION,
    Element("mscarries"),
    Element("msline"),
    Element("msrow"),
    Element("msgroup"),
]);

const BOUND_VARIABLES: Particle = Many(&Element("bvar"));

const DOMAIN_QUALIFIER: Particle = Choice(&[
    Element("domainofapplication"),
    Element("condition"),
    Sequence(&[Element("lowlimit"), Optional(&Element("uplimit"))]),
]);
const DOMAIN_QUALIFIERS: Particle = Many(&DOMAIN_QUALIFIER);

const CONSTRUCTOR: Content = Content::Elements(&Sequence(&[
    BOUND_VARIABLES,
    DOMAIN_QUALIFIERS,
    Many(&CONTENT_EXPRESSION),
]));

const ANNOTATIONS: Particle = Many(&Choice(&[Element("annotation"), Element("annotation-xml")]));

/// The attributes every element but a few deprecated ones may carry.
const COMMON: &[Attributes] = &[
    optional("id", &ID),
    optional("class", &NMTOKENS),
    optional("xref style href other", &ANY),
    Attributes::Other {
        namespaces: Namespaces::Other(NAMESPACE),
        process: Process::Skip,
    },
];

/// What defines the meaning of a symbol of content MathML.
const DEFINITION: &[Attributes] = &[optional("encoding definitionURL", &ANY)];

const SOURCE: &[Attributes] = &[optional("src", &ANY)];

const SYMBOL: &[Attributes] = &[optional("cd name", &NCNAME)];

const SEMANTICS_ATTRIBUTES: &[&[Attributes]] = &[COMMON, DEFINITION, SYMBOL];
const ANNOTATION_ATTRIBUTES: &[&[Attributes]] = &[COMMON, DEFINITION, SYMBOL, SOURCE];

/// The attributes every element of presentation MathML may carry besides.
const COLORS: &[Attributes] = &[
    optional("mathcolor", &COLOR),
    optional("mathbackground", &BACKGROUND),
];

/// The attributes of a token element, the group `TokenAtt` less those it
/// deprecates.
const TOKEN: &[Attributes] = &[
    optional("mathvariant", &VARIANT),
    optional("mathsize", &SIZE),
    optional("dir", &DIRECTION),
];

const DEPRECATED_TOKEN: &[Attributes] = &[
    optional("fontfamily", &ANY),
    optional("fontweight", &SimpleType::Token("normal bold")),
    optional("fontstyle", &SimpleType::Token("normal italic")),
    optional("fontsize", &LENGTH),
    optional("color", &COLOR),
    optional("background", &BACKGROUND),
];

const SUBSCRIPT: &[Attributes] = &[optional("subscriptshift", &LENGTH)];
const SUPERSCRIPT: &[Attributes] = &[optional("superscriptshift", &LENGTH)];

const CARRY: &[Attributes] = &[
    optional("location", &CARRY_LOCATION),
    optional("crossout", &CROSSOUT),
];

const ROW_ATTRIBUTES: &[&[Attributes]] = &[
    COMMON,
    COLORS,
    &[
        optional("rowalign", &VERTICAL_ALIGNMENT),
        optional("columnalign", &COLUMN_ALIGNMENTS),
        optional("groupalign", &GROUP_ALIGNMENT_LISTS),
    ],
];

const INDENTATION: &[Attributes] = &[
    optional(
        "indentalign",
        &SimpleType::Token("left center right auto id"),
    ),
    optional(
        "indentalignfirst indentalignlast",
        &SimpleType::Token("left center right auto id indentalign"),
    ),
    optional("indentshift", &LENGTH),
    optional("indentshiftfirst indentshiftlast", &INDENT_SHIFT),
    optional("indenttarget", &ANY),
];

/// The attributes by which `math` and `mstyle` give the elements inside them
/// their defaults, the groups `mstyle.specificattributes` and
/// `mstyle.generalattributes` less those of [`INDENTATION`].
const STYLE: &[Attributes] = &[
    optional("scriptlevel position shift", &INTEGER),
    optional("scriptsizemultiplier", &DECIMAL),
    optional("columnspan rowspan selection", &POSITIVE_INTEGER),
    optional("length", &UNSIGNED_LONG),
    optional(
        "displaystyle accent accentunder bevelled equalcolumns equalrows fence largeop \
         movablelimits separator stretchy symmetric",
        &BOOLEAN,
    ),
    optional("alignmentscope", &BOOLEANS),
    optional(
        "scriptminsize depth height leftoverhang lineleading lspace minlabelspacing minsize \
         rightoverhang rspace subscriptshift superscriptshift valign width",
        &LENGTH,
    ),
    optional("columnspacing rowspacing", &LENGTHS),
    optional("framespacing", &TWO_LENGTHS),
    optional("columnwidth", &COLUMN_WIDTHS),
    optional("linethickness mslinethickness", &LINE_THICKNESS),
    optional("mathsize", &SIZE),
    optional("maxsize", &MAXIMUM_SIZE),
    optional("charspacing", &CHARACTER_SPACING),
    optional("align charalign denomalign numalign", &HORIZONTAL_ALIGNMENT),
    optional("columnalign", &COLUMN_ALIGNMENTS),
    optional("rowalign", &VERTICAL_ALIGNMENTS),
    optional("groupalign", &GROUP_ALIGNMENT_LISTS),
    optional("stackalign", &GROUP_ALIGNMENT),
    optional("frame", &LINE_STYLE),
    optional("columnlines rowlines", &LINE_STYLES),
    optional(
        "infixlinebreakstyle",
        &SimpleType::Token("before after duplicate"),
    ),
    optional("linebreak", &LINE_BREAK),
    optional("linebreakstyle", &LINE_BREAK_STYLE),
    optional("form", &SimpleType::Token("prefix infix postfix")),
    optional("mathvariant", &VARIANT),
    optional("dir", &DIRECTION),
    optional("edge", &EDGE),
    optional("side", &SIDE),
    optional("location", &CARRY_LOCATION),
    optional("crossout", &CROSSOUT),
    optional("longdivstyle", &LONG_DIVISION_STYLE),
    optional("decimalpoint", &CHARACTER),
    optional(
        "close linebreakmultchar lquote notation open rquote separators",
        &ANY,
    ),
];

static BOOLEAN: SimpleType = SimpleType::Token("true false");
static BOOLEANS: SimpleType = SimpleType::list(&BOOLEAN, 1);

static LENGTH: SimpleType = pattern!(
    "a length such as 2em or 50%",
    r"\s*((-?[0-9]*([0-9]\.?|\.[0-9])[0-9]*(e[mx]|in|cm|mm|p[xtc]|%)?)|(negative)?((very){0,2}thi(n|ck)|medium)mathspace)\s*",
);
static LENGTHS: SimpleType = SimpleType::list(&LENGTH, 1);
static TWO_LENGTHS: SimpleType = SimpleType::List {
    item: &LENGTH,
    min: 2,
    max: 2,
};
static PADDED_LENGTH: SimpleType = pattern!(
    "a length such as 2em, or a change such as +20%",
    r"\s*([\+\-]?[0-9]*([0-9]\.?|\.[0-9])[0-9]*\s*((%?\s*(height|depth|width)?)|e[mx]|in|cm|mm|p[xtc]|((negative)?((very){0,2}thi(n|ck)|medium)mathspace))?)\s*",
);
static COLUMN_WIDTHS: SimpleType = SimpleType::list(
    &SimpleType::Union(&[&LENGTH, &SimpleType::Token("auto fit")]),
    1,
);
static LINE_THICKNESS: SimpleType =
    SimpleType::Union(&[&LENGTH, &SimpleType::Token("thin medium thick")]);
static SIZE: SimpleType = SimpleType::Union(&[&LENGTH, &SimpleType::Token("small normal big")]);
static INDENT_SHIFT: SimpleType = SimpleType::Union(&[&LENGTH, &SimpleType::Token("indentshift")]);
static MAXIMUM_SIZE: SimpleType = SimpleType::Union(&[&LENGTH, &SimpleType::Token("infinity")]);
static CHARACTER_SPACING: SimpleType =
    SimpleType::Union(&[&LENGTH, &SimpleType::Token("loose medium tight")]);

static COLOR: SimpleType = pattern!(
    "a colour such as #c00 or red",
    r"\s*((#[0-9a-fA-F]{3}([0-9a-fA-F]{3})?)|[aA][qQ][uU][aA]|[bB][lL][aA][cC][kK]|[bB][lL][uU][eE]|[fF][uU][cC][hH][sS][iI][aA]|[gG][rR][aA][yY]|[gG][rR][eE][eE][nN]|[lL][iI][mM][eE]|[mM][aA][rR][oO][oO][nN]|[nN][aA][vV][yY]|[oO][lL][iI][vV][eE]|[pP][uU][rR][pP][lL][eE]|[rR][eE][dD]|[sS][iI][lL][vV][eE][rR]|[tT][eE][aA][lL]|[wW][hH][iI][tT][eE]|[yY][eE][lL][lL][oO][wW])\s*",
);
static BACKGROUND: SimpleType = SimpleType::Union(&[&COLOR, &SimpleType::Token("transparent")]);

static HORIZONTAL_ALIGNMENT: SimpleType = SimpleType::Token("left center right");
static COLUMN_ALIGNMENTS: SimpleType = SimpleType::list(&HORIZONTAL_ALIGNMENT, 1);
static VERTICAL_ALIGNMENT: SimpleType = SimpleType::Token("top bottom center baseline axis");
static VERTICAL_ALIGNMENTS: SimpleType = SimpleType::list(&VERTICAL_ALIGNMENT, 1);
static GROUP_ALIGNMENT: SimpleType = SimpleType::Token("left center right decimalpoint");
static GROUP_ALIGNMENT_LISTS: SimpleType = pattern!(
    "lists of alignments such as {left right}",
    r"(\s*\{\s*(left|center|right|decimalpoint)(\s+(left|center|right|decimalpoint))*\})*\s*",
);
static BLOCK_ALIGNMENT: SimpleType = pattern!(
    "an alignment such as axis, or such as axis and a row's number",
    r"\s*(top|bottom|center|baseline|axis)(\s+-?[0-9]+)?\s*",
);

static LINE_STYLE: SimpleType = SimpleType::Token("none solid dashed");
static LINE_STYLES: SimpleType = SimpleType::list(&LINE_STYLE, 1);
static LINE_BREAK: SimpleType = SimpleType::Token("auto newline nobreak goodbreak badbreak");
static LINE_BREAK_STYLE: SimpleType =
    SimpleType::Token("before after duplicate infixlinebreakstyle");

static VARIANT: SimpleType = SimpleType::Token(
    "normal bold italic bold-italic double-struck bold-fraktur script bold-script fraktur \
     sans-serif bold-sans-serif sans-serif-italic sans-serif-bold-italic monospace initial \
     tailed looped stretched",
);
static DIRECTION: SimpleType = SimpleType::Token("ltr rtl");
static EDGE: SimpleType = SimpleType::Token("left right");
static SIDE: SimpleType = SimpleType::Token("left right leftoverlap rightoverlap");
static CARRY_LOCATION: SimpleType = SimpleType::Token("w nw n ne e se s sw");
static CROSSOUT: SimpleType = SimpleType::list(
    &SimpleType::Token("none updiagonalstrike downdiagonalstrike verticalstrike horizontalstrike"),
    0,
);
static LONG_DIVISION_STYLE: SimpleType = SimpleType::Token(
    r"lefttop stackedrightright mediumstackedrightright shortstackedrightright righttop left/\right left)(right :right=right stackedleftleft stackedleftlinetop",
);
static CHARACTER: SimpleType = pattern!("one character", r"\s*\S\s*");
