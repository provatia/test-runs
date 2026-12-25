//! A formula of MathML as people type it on one line, such as `1/2`, `x^2`,
//! or `√(a+b)`, in the title of the question that holds it. The staff interface
//! writes it so as well, and `tests/formulas.json` holds both to one form.

use super::tree::Element;

/// The elements that only hold others side by side.
const ROWS: [&str; 3] = ["mrow", "mstyle", "mpadded"];

/// The elements that write one thing above or below another.
const SCRIPTS: [&str; 6] = ["msub", "msup", "msubsup", "munder", "mover", "munderover"];

/// `formula`, a `math` element or a part of one, on one line, without what
/// annotates it.
pub(super) fn on_one_line(formula: &Element) -> String {
    let parts: Vec<_> = formula.elements().collect();
    match (formula.name.as_str(), parts.as_slice()) {
        ("annotation" | "annotation-xml", _) => String::new(),
        ("mspace", _) => " ".to_owned(),
        ("mtable", rows) => joined(rows, "; "),
        ("mtr", cells) => joined(cells, " "),
        ("mfenced", held) => format!("({})", joined(held, ",")),
        ("msqrt", root) => format!("√{}", as_one(root)),
        ("mroot", [root, index]) => format!("{}^(1/{})", as_one(&[root]), as_one(&[index])),
        ("mfrac", [above, below]) => format!("{}/{}", as_one(&[above]), as_one(&[below])),
        ("msub" | "munder", [on, below]) => as_one(&[on]) + &script('_', below),
        ("msup" | "mover", [on, above]) => as_one(&[on]) + &script('^', above),
        ("msubsup" | "munderover", [on, below, above]) => {
            as_one(&[on]) + &script('_', below) + &script('^', above)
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
/// apart: two numbers, a fraction and a letter, and a script and a letter that
/// follows its own.
fn side_by_side(parts: &[&Element]) -> String {
    let mut line = String::new();
    let mut last = "";
    for part in parts {
        let next = on_one_line(part);
        let name = part.name.as_str();
        if let (Some(before), Some(after)) = (line.chars().last(), next.chars().next()) {
            let are_apart = if before.is_numeric() && after.is_numeric() {
                true
            } else if [last, name].contains(&"mfrac") {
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

/// `parts` on one line, in brackets where nothing else holds them together.
fn as_one(parts: &[&Element]) -> String {
    let parts = flat(parts);
    let line = side_by_side(&parts);
    let is_one = match parts.as_slice() {
        [one] => one.name != "mfrac" && !line.trim().contains(char::is_whitespace),
        parts => are_in_brackets(parts),
    };
    if is_one { line } else { format!("({line})") }
}

/// Whether the first of `parts` opens a bracket that the last closes.
fn are_in_brackets(parts: &[&Element]) -> bool {
    let mut open = 0;
    parts.iter().enumerate().all(|(index, part)| {
        match (part.name.as_str(), part.characters().as_str()) {
            ("mo", "(") => open += 1,
            ("mo", ")") => open -= 1,
            _ => {}
        }
        open > 0 || index + 1 == parts.len()
    })
}

/// `script` after `sign`, or alone where it is a sign itself, such as that of
/// a degree or the arrow of a vector.
fn script(sign: char, script: &Element) -> String {
    let line = as_one(&[script]);
    if script.name == "mo" {
        line
    } else {
        format!("{sign}{line}")
    }
}
