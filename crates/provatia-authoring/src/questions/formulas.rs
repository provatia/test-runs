//! A formula of MathML as people write it on one line, such as `1/2`, `x²`, or
//! `√(a+b)`, and a script of HTML, in the title of the question that holds
//! them. The staff interface writes them so as well, and `tests/formulas.json`
//! holds both to one form.

use Script::{Above, Below};

use super::tree::{Element, Node};

/// The elements that only hold others side by side.
const ROWS: [&str; 3] = ["mrow", "mstyle", "mpadded"];

/// The elements that write an accent over a letter, or limits at a sign.
const ACCENTED: [&str; 3] = ["munder", "mover", "munderover"];

/// The elements that write one thing above or below another.
const SCRIPTS: [&str; 7] = [
    "msub",
    "msup",
    "msubsup",
    "munder",
    "mover",
    "munderover",
    "mmultiscripts",
];

/// The alphabets of Unicode's block "Mathematical Alphanumeric Symbols": where
/// the first letter of the first one stands, the characters of each, in order,
/// and the `mathvariant` of each, which follow one another without a gap.
const ALPHABETS: [(u32, &str, &[&str]); 3] = [
    (
        0x1d400,
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz",
        &[
            "bold",
            "italic",
            "bold-italic",
            "script",
            "bold-script",
            "fraktur",
            "double-struck",
            "bold-fraktur",
            "sans-serif",
            "bold-sans-serif",
            "sans-serif-italic",
            "sans-serif-bold-italic",
            "monospace",
        ],
    ),
    (
        0x1d6a8,
        "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡϴΣΤΥΦΧΨΩ∇αβγδεζηθικλμνξοπρςστυφχψω∂ϵϑϰϕϱϖ",
        &[
            "bold",
            "italic",
            "bold-italic",
            "bold-sans-serif",
            "sans-serif-bold-italic",
        ],
    ),
    (
        0x1d7ce,
        "0123456789",
        &[
            "bold",
            "double-struck",
            "sans-serif",
            "bold-sans-serif",
            "monospace",
        ],
    ),
];

/// The letters that Unicode had before the block, whose places there are empty.
const EARLIER: [(&str, &str, &str); 4] = [
    ("italic", "h", "ℎ"),
    ("script", "BEFHILMRego", "ℬℰℱℋℐℒℳℛℯℊℴ"),
    ("fraktur", "CHIRZ", "ℭℌℑℜℨ"),
    ("double-struck", "CHNPQRZ", "ℂℍℕℙℚℝℤ"),
];

/// What is written above the line, or below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Script {
    /// A power, or another superscript.
    Above,
    /// An index, or another subscript.
    Below,
}

impl Script {
    /// The sign before a script that Unicode has no characters for, what it
    /// has some for, and those that it names superscripts or subscripts, in the
    /// same order. The other letters that it raises are those of phonetic
    /// alphabets.
    fn written(self) -> (char, &'static str, &'static str) {
        match self {
            Self::Above => ('^', "0123456789+−=()in", "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁱⁿ"),
            Self::Below => (
                '_',
                "0123456789+−=()aehijklmnoprstuvxβγρφχ",
                "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓᵦᵧᵨᵩᵪ",
            ),
        }
    }

    /// `text`, such a script, after the character `before`: in the characters
    /// that Unicode has for scripts where they write all of it, and otherwise
    /// after a sign, in brackets where it is more than one character. The end of
    /// an ordinal or an abbreviation keeps its letters, and a mark that is no
    /// letter, number, or infinity, such as that of a degree, stands alone.
    pub(super) fn on_one_line(self, text: &str, before: Option<char>) -> String {
        let text = text.trim();
        if self == Self::Above && before.is_some_and(|before| ends_a_word(before, text)) {
            return text.to_owned();
        }
        let (sign, of, written) = self.written();
        let in_unicode = |character: char| {
            let character = if matches!(character, '-' | '–') {
                '−'
            } else {
                character
            };
            let place = of.chars().position(|each| each == character)?;
            written.chars().nth(place)
        };
        if let Some(script) = text.chars().map(in_unicode).collect() {
            script
        } else if text.contains(|character: char| character.is_alphanumeric() || character == '∞')
        {
            format!("{sign}{}", in_brackets(text))
        } else {
            text.to_owned()
        }
    }
}

/// Whether `text`, raised after `before`, is the end of an ordinal, as of 1st,
/// nth, or 2e, or of an abbreviation, as of Mlle or no.
fn ends_a_word(before: char, text: &str) -> bool {
    let ends_an_ordinal = match text {
        "st" | "nd" | "rd" | "th" => before.is_alphanumeric(),
        "er" | "re" | "e" => before.is_ascii_digit(),
        "o" => before.is_ascii_digit() || matches!(before, 'N' | 'n'),
        _ => false,
    };
    ends_an_ordinal
        || (before.is_uppercase()
            && text.chars().count() > 1
            && text.chars().all(char::is_lowercase))
}

/// `formula`, a `math` element, on one line.
pub(super) fn formula_on_one_line(formula: &Element) -> String {
    on_one_line(&in_letters(formula, ""))
}

/// `element` with what each token in it holds in the characters of the
/// `mathvariant` stated for it, there or around it, where `outer` is.
fn in_letters(element: &Element, outer: &str) -> Element {
    let variant = element.attribute("mathvariant").unwrap_or(outer);
    let content = element.content.iter().map(|node| match node {
        Node::Element(element) => Node::Element(in_letters(element, variant)),
        Node::Text(text) if is_as_typed(&element.name, text, variant) => Node::Text(text.clone()),
        Node::Text(text) => Node::Text(
            text.chars()
                .map(|character| letter(character, variant))
                .collect(),
        ),
    });
    Element {
        name: element.name.clone(),
        attributes: element.attributes.clone(),
        content: content.collect(),
    }
}

/// Whether the player leaves `text`, which an element `name` holds, in the
/// letters it is typed in: a word, but in an alphabet that means something of
/// its own, and a single letter in italics, which a browser slants.
fn is_as_typed(name: &str, text: &str, variant: &str) -> bool {
    match (name, text.trim().chars().count()) {
        ("mi", 1) => variant == "italic",
        (_, 1) | ("mi" | "mn" | "mo" | "ms", _) => false,
        ("mtext", _) => !["script", "fraktur", "struck"]
            .iter()
            .any(|alphabet| variant.contains(alphabet)),
        _ => true,
    }
}

/// `character` in the alphabet of `variant`; plain where that has none.
fn letter(character: char, variant: &str) -> char {
    let place_in = |characters: &str| characters.chars().position(|each| each == character);
    let earlier = EARLIER
        .iter()
        .filter(|(name, ..)| *name == variant)
        .find_map(|(_, plain, written)| written.chars().nth(place_in(plain)?));
    let in_block = || {
        ALPHABETS.iter().find_map(|(start, plain, variants)| {
            let alphabet = variants.iter().position(|name| *name == variant)?;
            let place = alphabet * plain.chars().count() + place_in(plain)?;
            char::from_u32(start + u32::try_from(place).ok()?)
        })
    };
    earlier.or_else(in_block).unwrap_or(character)
}

/// `formula`, a `math` element or a part of one, on one line.
fn on_one_line(formula: &Element) -> String {
    let parts: Vec<_> = formula.elements().collect();
    match (formula.name.as_str(), parts.as_slice()) {
        // What annotates a formula, and what only leaves its own room free.
        ("annotation" | "annotation-xml" | "mphantom", _) => String::new(),
        ("mspace", _) if formula.attribute("linebreak") == Some("newline") => "; ".to_owned(),
        ("mspace", _) => " ".to_owned(),
        ("mtable" | "mstack" | "msgroup" | "mlongdiv", rows) => {
            let mut rows = rows.to_vec();
            rows.retain(|row| row.name != "msline");
            joined(&rows, "; ")
        }
        ("mtr" | "mlabeledtr", cells) => joined(cells, " "),
        ("mfenced", held) => fenced(formula, held),
        ("msqrt", root) => format!("√{}", as_base(root)),
        ("mroot", [root, index]) => match (as_base(&[root]), as_one(&[index]).as_str()) {
            (root, "3") => format!("∛{root}"),
            (root, "4") => format!("∜{root}"),
            (root, index) => format!("{root}^(1/{index})"),
        },
        // Without its line, two rows, as those of a binomial coefficient.
        ("mfrac", rows) if is_without_line(formula) => joined(rows, "; "),
        ("mfrac", [above, below]) => format!("{}/{}", as_one(&[above]), as_one(&[below])),
        ("msub" | "munder", [on, scripts @ ..]) => with_scripts(formula, on, scripts, &[Below]),
        ("msup" | "mover", [on, scripts @ ..]) => with_scripts(formula, on, scripts, &[Above]),
        ("msubsup" | "munderover", [on, scripts @ ..]) => {
            with_scripts(formula, on, scripts, &[Below, Above])
        }
        ("mmultiscripts", [on, scripts @ ..]) => {
            // Those of its second half stand before the base, as the numbers of
            // an isotope.
            let mut halves = scripts.split(|script| script.name == "mprescripts");
            let after = halves.next().unwrap_or_default();
            let before = halves.next().unwrap_or_default();
            let written = |scripts| written(formula, scripts, &[Below, Above], None);
            written(before) + &as_base(&[on]) + &written(after)
        }
        // Signs that show nothing stand between a function and what it is of,
        // and between two factors.
        (_, []) => formula
            .characters()
            .replace('\u{2061}', " ")
            .replace(['\u{2062}', '\u{2063}', '\u{2064}'], ""),
        (_, parts) => side_by_side(&flat(parts)),
    }
}

/// Each of `parts` on one line, with `between` two of them.
fn joined(parts: &[&Element], between: &str) -> String {
    let lines: Vec<_> = parts.iter().copied().map(on_one_line).collect();
    lines.join(between)
}

/// `parts`, with what its rows hold in their place.
fn flat<'a>(parts: &[&'a Element]) -> Vec<&'a Element> {
    let flat = parts.iter().flat_map(|part| {
        if ROWS.contains(&part.name.as_str()) {
            flat(&part.elements().collect::<Vec<_>>())
        } else {
            vec![*part]
        }
    });
    flat.collect()
}

/// `parts`, which stand side by side, on one line. What would read as one is
/// apart: two numbers, a fraction or a root and a letter, and a script and a
/// letter that follows its own.
fn side_by_side(parts: &[&Element]) -> String {
    let mut line = String::new();
    let mut last = "";
    for part in parts {
        let next = on_one_line(part);
        let name = part.name.as_str();
        if let (Some(before), Some(after)) = (line.chars().last(), next.chars().next()) {
            let are_apart = if before.is_numeric() && after.is_numeric() {
                true
            } else if [last, name].contains(&"mfrac") || matches!(last, "msqrt" | "mroot") {
                before.is_alphanumeric() && after.is_alphanumeric()
            } else {
                SCRIPTS.contains(&last) && before.is_alphabetic() && after.is_alphabetic()
            };
            if are_apart {
                line.push(' ');
            }
        }
        line.push_str(&next);
        last = name;
    }
    line
}

/// `parts` on one line, in brackets where nothing else holds them together: more
/// than one, a fraction, or words.
fn as_one(parts: &[&Element]) -> String {
    let parts = flat(parts);
    let line = side_by_side(&parts);
    let is_one = match parts.as_slice() {
        [] => true,
        [one] => one.name != "mfrac" && !line.trim().contains(char::is_whitespace),
        _ => false,
    };
    if is_one { line } else { in_brackets(&line) }
}

/// `parts`, which bear a script or a root, on one line as [`as_one`] writes
/// them, and in brackets where they are a script, whose own would read as one
/// with the next.
fn as_base(parts: &[&Element]) -> String {
    match flat(parts).as_slice() {
        [one] if SCRIPTS.contains(&one.name.as_str()) => in_brackets(&on_one_line(one)),
        parts => as_one(parts),
    }
}

/// `line` in brackets, unless it is one character, or stands in some.
fn in_brackets(line: &str) -> String {
    let mut open = 0;
    let mut characters = line.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '(' => open += 1,
            ')' => open -= 1,
            _ => {}
        }
        if open <= 0 && characters.peek().is_some() {
            return format!("({line})");
        }
    }
    line.to_owned()
}

/// `on` with the `scripts` that `formula` writes on it, in turn of the `kinds`.
fn with_scripts(formula: &Element, on: &Element, scripts: &[&Element], kinds: &[Script]) -> String {
    let base = as_base(&[on]);
    let before = base.chars().last();
    base + &written(formula, scripts, kinds, before)
}

/// The `scripts` of `formula` after the character `before`, in turn of the
/// `kinds`.
fn written(
    formula: &Element,
    scripts: &[&Element],
    kinds: &[Script],
    before: Option<char>,
) -> String {
    let scripts = scripts.iter().zip(kinds.iter().cycle());
    scripts
        .map(|(script, kind)| {
            let line = on_one_line(script);
            // The accent over a letter is no script, and an ordinal is written
            // in words.
            if script.name == "mo" && ACCENTED.contains(&formula.name.as_str()) {
                line
            } else {
                kind.on_one_line(&line, before.filter(|_| script.name == "mtext"))
            }
        })
        .collect()
}

/// What the `mfenced` `formula` holds, between its fences and with its
/// separators, as MathML 3, section 3.3.8, expands it.
fn fenced(formula: &Element, held: &[&Element]) -> String {
    let attribute = |name, default| formula.attribute(name).unwrap_or(default);
    let separators = attribute("separators", ",");
    let separators: Vec<_> = separators
        .chars()
        .filter(|sign| !sign.is_whitespace())
        .collect();
    let mut line = attribute("open", "(").to_owned();
    for (index, part) in held.iter().enumerate() {
        if index > 0 {
            line.extend(separators.get(index - 1).or(separators.last()));
        }
        line.push_str(&on_one_line(part));
    }
    line + attribute("close", ")")
}

/// Whether the `mfrac` `formula` has no line between its two parts.
fn is_without_line(formula: &Element) -> bool {
    formula.attribute("linethickness").is_some_and(|thickness| {
        thickness.starts_with('0') && !thickness.contains(|digit| matches!(digit, '1'..='9'))
    })
}
