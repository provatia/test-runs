//! The grammar of Appendix F, productions [1] to [37a], read into a
//! [`RegularExpression`]. Each character outside the grammar, or breaking
//! one of the rules of section F.1 on character ranges, is an error at its
//! offset.

use regex_syntax::hir::{Class, ClassUnicode, Hir, Repetition};

use super::{RegularExpression, RegularExpressionError, class};
use crate::xml::{has_more_characters_than, is_char};

/// The deepest nesting of groups and of character class subtractions. The
/// patterns of the QTI 3.0.1 XSD, with the schemas it imports, and of the
/// `qti-examples` corpus nest at most 5 levels.
pub(super) const MAX_NESTING: usize = 32;

/// The most characters of a pattern. An escape such as `\W` takes two of
/// them and some 10 kB of the tree, so the limit bounds a tree by about
/// 52 MB. The longest pattern of those documents has 370.
pub(super) const MAX_CHARACTERS: usize = 10_000;

/// The tree of the pattern `source`.
pub(super) fn parse(source: &str) -> Result<RegularExpression, RegularExpressionError> {
    if has_more_characters_than(source, MAX_CHARACTERS) {
        return Err(RegularExpressionError::Length);
    }
    let characters: Vec<char> = source.chars().collect();
    if let Some(position) = characters.iter().position(|character| !is_char(*character)) {
        return Err(syntax(position));
    }
    let mut parser = Parser {
        characters,
        next: 0,
        depth: 0,
    };
    let expression = parser.reg_exp()?;
    match parser.peek() {
        None => Ok(expression),
        Some(_) => Err(syntax(parser.next)),
    }
}

/// What a character class escape identifies: one character, which may
/// bound a range, or a set.
enum Escape {
    Character(char),
    Class(ClassUnicode),
}

/// A reader of one pattern.
struct Parser {
    characters: Vec<char>,
    /// The offset of the next character to read.
    next: usize,
    /// The groups and subtractions open at `next`.
    depth: usize,
}

impl Parser {
    /// `regExp ::= branch ( '|' branch )*`.
    fn reg_exp(&mut self) -> Result<RegularExpression, RegularExpressionError> {
        let mut branches = vec![self.branch()?];
        while self.eat('|') {
            branches.push(self.branch()?);
        }
        Ok(joined(branches, Hir::alternation))
    }

    /// `branch ::= piece*`.
    fn branch(&mut self) -> Result<RegularExpression, RegularExpressionError> {
        let mut pieces = Vec::new();
        while let Some(character) = self.peek()
            && character != '|'
            && character != ')'
        {
            pieces.push(self.piece()?);
        }
        Ok(joined(pieces, Hir::concat))
    }

    /// `piece ::= atom quantifier?`, with `quantifier ::= [?*+] | ( '{'
    /// quantity '}' )`.
    fn piece(&mut self) -> Result<RegularExpression, RegularExpressionError> {
        let atom = self.atom()?;
        let start = self.next;
        let (min, max) = match self.peek() {
            Some('?') => (0, Some(1)),
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('{') => {
                self.next += 1;
                let (min, max) = self.quantity()?;
                // Appendix F defines `S{n,m}` for n <= m only.
                if max.is_some_and(|max| max < min) {
                    return Err(syntax(start));
                }
                return Ok(repeat(atom, min, max));
            }
            _ => return Ok(atom),
        };
        self.next += 1;
        Ok(repeat(atom, min, max))
    }

    /// `quantity ::= quantRange | quantMin | QuantExact` and its closing
    /// `}`, as the least and the greatest count.
    fn quantity(&mut self) -> Result<(u32, Option<u32>), RegularExpressionError> {
        let min = self.count()?;
        let max = if self.eat(',') {
            if self.peek() == Some('}') {
                None
            } else {
                Some(self.count()?)
            }
        } else {
            Some(min)
        };
        if self.eat('}') {
            Ok((min, max))
        } else {
            Err(syntax(self.next))
        }
    }

    /// `QuantExact ::= [0-9]+`.
    fn count(&mut self) -> Result<u32, RegularExpressionError> {
        let start = self.next;
        let mut count: u32 = 0;
        while let Some(digit) = self.peek().and_then(|character| character.to_digit(10)) {
            self.next += 1;
            count = count
                .checked_mul(10)
                .and_then(|count| count.checked_add(digit))
                .ok_or(RegularExpressionError::Count)?;
        }
        if self.next == start {
            Err(syntax(start))
        } else {
            Ok(count)
        }
    }

    /// `atom ::= Char | charClass | ( '(' regExp ')' )`, where `Char` is
    /// any XML character but `|` and the metacharacters, `.`, `\`, `?`, `*`,
    /// `+`, `{`, `}`, `(`, `)`, `[`, and `]`. Production [10] leaves `{` and
    /// `}` out of its exclusions, but Appendix F defines both as
    /// metacharacters, which only escaping makes normal characters, so an
    /// unescaped one outside a quantifier is an error.
    fn atom(&mut self) -> Result<RegularExpression, RegularExpressionError> {
        let start = self.next;
        let class = match self.take()? {
            '(' => {
                let depth = self.enter()?;
                let expression = self.reg_exp()?;
                if !self.eat(')') {
                    return Err(syntax(self.next));
                }
                self.depth = depth;
                return Ok(expression);
            }
            '[' => self.class_expression()?,
            '\\' => match self.escape()? {
                Escape::Character(character) => class::set(&[(character, character)]),
                Escape::Class(class) => class,
            },
            // `[^\n\r]`.
            '.' => class::complement(&class::set(&[('\n', '\n'), ('\r', '\r')])),
            '?' | '*' | '+' | '{' | '}' | ']' => return Err(syntax(start)),
            character => class::set(&[(character, character)]),
        };
        Ok(RegularExpression {
            hir: Hir::class(Class::Unicode(class)),
            positions: 1,
        })
    }

    /// The rest of `charClassExpr ::= '[' charGroup ']'` after its `[`,
    /// with `charGroup ::= posCharGroup | negCharGroup | charClassSub`.
    ///
    /// Section F.1 makes `-` a character range only at the start or the end
    /// of a positive character group, which a subtraction may follow, as in
    /// `[a--[b]]`, where production [22] `XmlCharIncDash` admits it before
    /// the `-[` of [16] `charClassSub`. Production [20] `charOrEsc`, with
    /// [21] `XmlChar`, keeps it from either end of a range unless escaped,
    /// though the prose of section F.1 does not exclude it as a range's end.
    fn class_expression(&mut self) -> Result<ClassUnicode, RegularExpressionError> {
        let negative = self.eat('^');
        let mut group = Vec::new();
        let mut first = true;
        let subtracted = loop {
            let start = self.next;
            let low = match self.take()? {
                ']' if !first => break None,
                '-' if !first && self.peek() == Some('[') => {
                    self.next += 1;
                    let depth = self.enter()?;
                    let subtracted = self.class_expression()?;
                    self.depth = depth;
                    if !self.eat(']') {
                        return Err(syntax(self.next));
                    }
                    break Some(subtracted);
                }
                '-' if first || self.ends_group(start) => {
                    group.push(('-', '-'));
                    first = false;
                    continue;
                }
                '\\' => match self.escape()? {
                    Escape::Character(character) => character,
                    Escape::Class(class) => {
                        group.extend(class.iter().map(|range| (range.start(), range.end())));
                        first = false;
                        continue;
                    }
                },
                '-' | '[' | ']' => return Err(syntax(start)),
                character => character,
            };
            first = false;
            let high = if self.peek() == Some('-')
                && self.characters.get(self.next + 1) != Some(&'[')
                && !self.ends_group(self.next)
            {
                self.next += 1;
                self.range_end(low)?
            } else {
                low
            };
            group.push((low, high));
        };
        let mut set = class::set(&group);
        if negative {
            set = class::complement(&set);
        }
        if let Some(subtracted) = subtracted {
            set.difference(&subtracted);
        }
        Ok(set)
    }

    /// Whether the `-` at the offset `dash`, which is not the first of its
    /// group, is the last character of a positive character group: followed
    /// by the `]` that closes the group or by the `-[` of a subtraction.
    fn ends_group(&self, dash: usize) -> bool {
        match self.characters.get(dash + 1) {
            Some(']') => true,
            Some('-') => self.characters.get(dash + 2) == Some(&'['),
            _ => false,
        }
    }

    /// The end of the range `low-e` after its `-`, which neither a `[` nor
    /// the end of the group follows: a character but `\` and `-`, or a
    /// single character escape, no lower than `low`.
    fn range_end(&mut self, low: char) -> Result<char, RegularExpressionError> {
        let start = self.next;
        let high = match self.take()? {
            '\\' => match self.escape()? {
                Escape::Character(character) => character,
                Escape::Class(_) => return Err(syntax(start)),
            },
            '-' => return Err(syntax(start)),
            character => character,
        };
        if high < low {
            Err(syntax(start))
        } else {
            Ok(high)
        }
    }

    /// The rest of a character class escape after its `\`: production [24]
    /// `SingleCharEsc`, [25] `catEsc`, [26] `complEsc`, or [37]
    /// `MultiCharEsc`.
    fn escape(&mut self) -> Result<Escape, RegularExpressionError> {
        let start = self.next;
        Ok(match self.take()? {
            'n' => Escape::Character('\n'),
            'r' => Escape::Character('\r'),
            't' => Escape::Character('\t'),
            character @ ('\\' | '|' | '.' | '?' | '*' | '+' | '(' | ')' | '{' | '}' | '-' | '['
            | ']' | '^') => Escape::Character(character),
            letter => {
                let set = match letter.to_ascii_lowercase() {
                    'p' => self.property()?,
                    letter => class::multi_character(letter).ok_or_else(|| syntax(start))?,
                };
                Escape::Class(if letter.is_ascii_uppercase() {
                    class::complement(&set)
                } else {
                    set
                })
            }
        })
    }

    /// The rest of `catEsc ::= '\p{' charProp '}'` after its `p`, with
    /// `charProp ::= IsCategory | IsBlock`.
    fn property(&mut self) -> Result<ClassUnicode, RegularExpressionError> {
        if !self.eat('{') {
            return Err(syntax(self.next));
        }
        let start = self.next;
        while self.peek().is_some_and(|character| character != '}') {
            self.next += 1;
        }
        let name: String = self
            .characters
            .get(start..self.next)
            .unwrap_or_default()
            .iter()
            .collect();
        if !self.eat('}') {
            return Err(syntax(self.next));
        }
        match name.strip_prefix("Is") {
            Some(block) => class::block(block),
            None => class::category(&name),
        }
        .ok_or_else(|| syntax(start))
    }

    /// Opens a group or a subtraction, returning the depth to restore when
    /// it closes.
    fn enter(&mut self) -> Result<usize, RegularExpressionError> {
        let depth = self.depth;
        if depth >= MAX_NESTING {
            return Err(RegularExpressionError::Nesting);
        }
        self.depth = depth + 1;
        Ok(depth)
    }

    fn peek(&self) -> Option<char> {
        self.characters.get(self.next).copied()
    }

    fn eat(&mut self, expected: char) -> bool {
        let found = self.peek() == Some(expected);
        if found {
            self.next += 1;
        }
        found
    }

    fn take(&mut self) -> Result<char, RegularExpressionError> {
        let character = self.peek().ok_or_else(|| syntax(self.next))?;
        self.next += 1;
        Ok(character)
    }
}

/// The failure of a pattern whose character at offset `position`, or whose
/// end when `position` is its length, breaks the grammar.
fn syntax(position: usize) -> RegularExpressionError {
    RegularExpressionError::Syntax { position }
}

/// `expressions` as the one that `join` makes of them.
fn joined(expressions: Vec<RegularExpression>, join: fn(Vec<Hir>) -> Hir) -> RegularExpression {
    let positions = expressions.iter().map(RegularExpression::positions);
    RegularExpression {
        positions: positions.fold(0, usize::saturating_add),
        hir: join(
            expressions
                .into_iter()
                .map(|expression| expression.hir)
                .collect(),
        ),
    }
}

/// `atom` repeated from `min` to `max` times, or without end when `max` is
/// `None`.
fn repeat(atom: RegularExpression, min: u32, max: Option<u32>) -> RegularExpression {
    let occurrences = max.unwrap_or(min.saturating_add(1));
    RegularExpression {
        positions: usize::try_from(occurrences)
            .unwrap_or(usize::MAX)
            .saturating_mul(atom.positions),
        hir: Hir::repetition(Repetition {
            min,
            max,
            greedy: true,
            sub: Box::new(atom.hir),
        }),
    }
}
