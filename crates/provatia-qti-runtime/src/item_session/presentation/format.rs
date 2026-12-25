//! The text of a number as the `format` attribute of a `qti-printed-variable`
//! asks for it: a conversion specification of C's `printf` (ISO/IEC 9899,
//! section 7.21.6.1) with the flags `#`, `0`, `-`, space, and `+`, a minimum
//! field width, a precision, and one of the conversion codes `E e f G g r R i
//! o X x`, as the QTI 3.0.1 information model profiles it in section 2.3.4,
//! or `d`, which C defines as `i` and the QTI 3 Best Practices and
//! Implementation Guide uses (interpretation INT-047). Sections of ISO/IEC
//! 9899 are those of its 2011 edition, as the committee draft N1570 numbers
//! them; a case C leaves to the implementation is settled where the code
//! meets it.

use std::iter::Peekable;
use std::ops::RangeInclusive;
use std::str::Chars;

use provatia_qti::Canonical;

use super::decimal::Case;
use crate::expression::Number;

/// The highest precision a format may give. No conversion of an `i64` or an
/// `f64` has a nonzero digit past it: the exact value of the smallest
/// positive `f64`, 2⁻¹⁰⁷⁴, has 1074 decimal places, and an `i64` has at most
/// 64 digits in base 2, so a higher precision would only add zeros.
const MAX_PRECISION: usize = 1074;

/// The widest field a format may give, in characters: the length of the
/// widest text a conversion within [`MAX_PRECISION`] produces, `%+.1074f` of
/// `f64::MAX`, a sign, 309 integer digits, the point, and 1074 decimal
/// places. A wider field would only add padding, and with this bound the
/// text one conversion produces stays below 1400 characters.
const MAX_FIELD_WIDTH: usize = 1 + 309 + 1 + MAX_PRECISION;

/// The bases the code `i` accepts: base 36 uses every digit and Latin
/// letter, and a base below 2 has no positional notation.
const BASES: RangeInclusive<u32> = 2..=36;

/// A parsed `format` attribute: one conversion specification, with the
/// literal text before and after it.
pub(crate) struct Format {
    /// The text before the specification, each `%%` read as `%`.
    prefix: String,
    specification: Specification,
    /// The text after the specification, each `%%` read as `%`.
    suffix: String,
}

impl Format {
    /// Parses `text`, or returns `None` when it is not a format: a format
    /// holds exactly one conversion specification, as the information
    /// model's section 7.30.7 calls the attribute "the format conversion
    /// specifier to use" for the one value a printed variable shows. A second
    /// specification would have no value to convert, which C leaves
    /// undefined (section 7.21.6.1, paragraph 2), and a format without one
    /// would hide the value. A width above [`MAX_FIELD_WIDTH`] or a
    /// precision above [`MAX_PRECISION`] is rejected too. The caller prints
    /// the value as if no format were given whatever the reason, so no
    /// reason is returned.
    pub(crate) fn parse(text: &str) -> Option<Format> {
        let mut prefix = String::new();
        let mut suffix = String::new();
        let mut specification = None;
        let mut characters = text.chars().peekable();
        while let Some(character) = characters.next() {
            let literal = if specification.is_none() {
                &mut prefix
            } else {
                &mut suffix
            };
            if character != '%' {
                literal.push(character);
            } else if characters.next_if_eq(&'%').is_some() {
                literal.push('%');
            } else if specification.is_none() {
                specification = Some(Specification::parse(&mut characters)?);
            } else {
                return None;
            }
        }
        Some(Format {
            prefix,
            specification: specification?,
            suffix,
        })
    }

    /// The text of the integer `value`, or `None` when the format does not
    /// apply to it: `base`, the printed variable's `base` attribute, is used
    /// by the code `i` alone and must lie in [`BASES`]; the codes `o`, `x`,
    /// and `X` take a value of 0 or more, as the guide's Appendix E says
    /// "number must be positive" of each. A float code formats the value as
    /// a float with the same digits. `power_form` is the printed variable's
    /// `power-form` attribute.
    pub(crate) fn format_integer(&self, value: i64, base: i64, power_form: bool) -> Option<String> {
        let field = match self.specification.conversion {
            Conversion::Integer(conversion) => {
                let base = match conversion {
                    IntegerConversion::Signed => u32::try_from(base).ok()?,
                    IntegerConversion::Decimal => 10,
                    IntegerConversion::Octal => 8,
                    IntegerConversion::Hexadecimal(_) => 16,
                };
                self.specification.integer_field(value, base, conversion)?
            }
            Conversion::Float(conversion) => {
                self.specification
                    .float_field(Number::Integer(value), conversion, power_form)?
            }
        };
        Some(self.surround(&field))
    }

    /// The text of the float `value`, or `None` when the format has an integer
    /// code: the information model's section 7.30 says float values "should
    /// only be formatted in the e, E, f, g, G, r or R styles", and C leaves an
    /// argument of the wrong type undefined (section 7.21.6.1, paragraph 9).
    /// `power_form` is the printed variable's `power-form` attribute.
    pub(crate) fn format_float(&self, value: f64, power_form: bool) -> Option<String> {
        let Conversion::Float(conversion) = self.specification.conversion else {
            return None;
        };
        let field = self
            .specification
            .float_field(Number::Float(value), conversion, power_form)?;
        Some(self.surround(&field))
    }

    fn surround(&self, field: &str) -> String {
        [self.prefix.as_str(), field, self.suffix.as_str()].concat()
    }
}

/// One conversion specification, its flags resolved as C resolves them.
struct Specification {
    sign: Sign,
    padding: Padding,
    /// The flag `#`.
    alternative: bool,
    /// The minimum field width, in characters; 0 when none is given.
    width: usize,
    precision: Option<usize>,
    conversion: Conversion,
}

impl Specification {
    /// Parses the specification that follows a `%` in `characters`.
    fn parse(characters: &mut Peekable<Chars<'_>>) -> Option<Specification> {
        let (mut alternative, mut zero, mut left, mut space, mut plus) =
            (false, false, false, false, false);
        loop {
            match characters.peek() {
                Some('#') => alternative = true,
                Some('0') => zero = true,
                Some('-') => left = true,
                Some(' ') => space = true,
                Some('+') => plus = true,
                _ => break,
            }
            characters.next();
        }
        let width = number(characters, MAX_FIELD_WIDTH)?;
        let precision = match characters.next_if_eq(&'.') {
            Some(_) => Some(number(characters, MAX_PRECISION)?),
            None => None,
        };
        let conversion = match characters.next()? {
            'i' => Conversion::Integer(IntegerConversion::Signed),
            'd' => Conversion::Integer(IntegerConversion::Decimal),
            'o' => Conversion::Integer(IntegerConversion::Octal),
            'x' => Conversion::Integer(IntegerConversion::Hexadecimal(Case::Lower)),
            'X' => Conversion::Integer(IntegerConversion::Hexadecimal(Case::Upper)),
            'f' => Conversion::Float(FloatConversion::Fixed),
            'e' => Conversion::Float(FloatConversion::Scientific(Case::Lower)),
            'E' => Conversion::Float(FloatConversion::Scientific(Case::Upper)),
            'g' => Conversion::Float(FloatConversion::General(Case::Lower)),
            'G' => Conversion::Float(FloatConversion::General(Case::Upper)),
            'r' => Conversion::Float(FloatConversion::Rounded(Case::Lower)),
            'R' => Conversion::Float(FloatConversion::Rounded(Case::Upper)),
            _ => return None,
        };
        // C: "If the space and + flags both appear, the space flag is
        // ignored", "If the 0 and - flags both appear, the 0 flag is
        // ignored", and for an integer conversion "if a precision is
        // specified, the 0 flag is ignored".
        let sign = if plus {
            Sign::Plus
        } else if space {
            Sign::Space
        } else {
            Sign::NegativeOnly
        };
        let integer_with_precision =
            matches!(conversion, Conversion::Integer(_)) && precision.is_some();
        let padding = if left {
            Padding::TrailingSpaces
        } else if zero && !integer_with_precision {
            Padding::LeadingZeros
        } else {
            Padding::LeadingSpaces
        };
        Some(Specification {
            sign,
            padding,
            alternative,
            width,
            precision,
            conversion,
        })
    }

    /// The field of the integer `value` in `base` under an integer code.
    fn integer_field(
        &self,
        value: i64,
        base: u32,
        conversion: IntegerConversion,
    ) -> Option<String> {
        let (sign, case) = match conversion {
            IntegerConversion::Signed | IntegerConversion::Decimal => {
                (self.sign.text(value < 0), Case::Lower)
            }
            // The flags + and space apply to signed conversions only, and
            // the guide's Appendix E excludes o, x, and X from both.
            IntegerConversion::Octal if value >= 0 => ("", Case::Lower),
            IntegerConversion::Hexadecimal(case) if value >= 0 => ("", case),
            IntegerConversion::Octal | IntegerConversion::Hexadecimal(_) => return None,
        };
        let magnitude = value.unsigned_abs();
        // C: "The result of converting a zero value with a precision of zero
        // is no characters."
        let mut digits = if magnitude == 0 && self.precision == Some(0) {
            String::new()
        } else {
            radix_digits(magnitude, base, case)?
        };
        let minimum = self.precision.unwrap_or(1);
        digits.insert_str(0, &"0".repeat(minimum.saturating_sub(digits.len())));
        let mut prefix = "";
        if self.alternative {
            match conversion {
                // C: for o, `#` "increases the precision, if and only if
                // necessary, to force the first digit of the result to be a
                // zero".
                IntegerConversion::Octal if !digits.starts_with('0') => digits.insert(0, '0'),
                // C: for x and X, "a nonzero result has 0x (or 0X) prefixed
                // to it".
                IntegerConversion::Hexadecimal(case) if magnitude != 0 => {
                    prefix = match case {
                        Case::Lower => "0x",
                        Case::Upper => "0X",
                    };
                }
                // An octal result that starts with 0 and a zero hexadecimal
                // one take nothing. C leaves `#` with d and i undefined, and
                // no QTI passage gives it a meaning, so it is ignored.
                IntegerConversion::Signed
                | IntegerConversion::Decimal
                | IntegerConversion::Octal
                | IntegerConversion::Hexadecimal(_) => {}
            }
        }
        Some(self.pad(sign, prefix, &digits, true))
    }

    /// The field of `number` under a float code.
    fn float_field(
        &self,
        number: Number,
        conversion: FloatConversion,
        power_form: bool,
    ) -> Option<String> {
        if let Number::Float(value) = number
            && !value.is_finite()
        {
            return Some(self.not_finite_field(value));
        }
        let sign = self.sign.text(number.is_negative());
        let body = match conversion {
            FloatConversion::Fixed => {
                let decimals = self.precision.unwrap_or(6);
                let mut body = number.fixed(decimals);
                if decimals == 0 && self.alternative {
                    body.push('.');
                }
                body
            }
            FloatConversion::Scientific(case) => number
                .scientific(self.precision.unwrap_or(6))?
                .scientific(case, false, self.alternative, power_form)?,
            FloatConversion::General(case) | FloatConversion::Rounded(case) => {
                // C: "Let P equal the precision if nonzero, 6 if the
                // precision is omitted, or 1 if the precision is zero", and
                // `decimals` is P - 1.
                let decimals = self
                    .precision
                    .map_or(5, |precision| precision.saturating_sub(1));
                let decimal = number.scientific(decimals)?;
                // C uses style f "if P > X ≥ −4", X the exponent of style e;
                // QTI's r and R drop the bound −4, and use style e "only if
                // the requested number of significant figures is less than
                // the number of digits to the left of the decimal point".
                let positional = match usize::try_from(decimal.exponent) {
                    Ok(exponent) => exponent <= decimals,
                    Err(_) => {
                        matches!(conversion, FloatConversion::Rounded(_)) || decimal.exponent >= -4
                    }
                };
                let trim = !self.alternative;
                if positional {
                    decimal.positional(trim, self.alternative)?
                } else {
                    decimal.scientific(case, trim, self.alternative, power_form)?
                }
            }
        };
        Some(self.pad(sign, "", &body, true))
    }

    /// The field of a NaN or an infinity, in the `xs:double` lexical forms
    /// `NaN`, `INF`, and `-INF` that QTI uses for these values everywhere
    /// else, rather than C's `nan` and `inf`, whose style C leaves to the
    /// implementation. The flags `-`, `+`, and space keep their meaning and
    /// `0` has no effect (C, footnote 277); NaN takes no sign, as its lexical
    /// space has none.
    fn not_finite_field(&self, value: f64) -> String {
        let sign = if value.is_nan() {
            ""
        } else {
            self.sign.text(value.is_sign_negative())
        };
        self.pad(sign, "", &value.abs().canonical(), false)
    }

    /// Pads `sign`, `prefix`, and `body` to the field width. Zeros go after
    /// the sign and the prefix, as C puts them "following any indication of
    /// sign or base", and only where `zeros_allowed`.
    fn pad(&self, sign: &str, prefix: &str, body: &str, zeros_allowed: bool) -> String {
        // Every character of a field is ASCII, so its length in bytes is its
        // width in characters.
        let fill = self
            .width
            .saturating_sub(sign.len() + prefix.len() + body.len());
        match self.padding {
            Padding::TrailingSpaces => [sign, prefix, body, &" ".repeat(fill)].concat(),
            Padding::LeadingZeros if zeros_allowed => {
                [sign, prefix, &"0".repeat(fill), body].concat()
            }
            Padding::LeadingZeros | Padding::LeadingSpaces => {
                [&" ".repeat(fill), sign, prefix, body].concat()
            }
        }
    }
}

/// The sign a positive value takes, from the flags `+` and space.
#[derive(Clone, Copy)]
enum Sign {
    NegativeOnly,
    Space,
    Plus,
}

impl Sign {
    fn text(self, negative: bool) -> &'static str {
        match (negative, self) {
            (true, _) => "-",
            (false, Sign::NegativeOnly) => "",
            (false, Sign::Space) => " ",
            (false, Sign::Plus) => "+",
        }
    }
}

/// How a field is filled to its width, from the flags `-` and `0`.
enum Padding {
    LeadingSpaces,
    LeadingZeros,
    TrailingSpaces,
}

#[derive(Clone, Copy)]
enum Conversion {
    Integer(IntegerConversion),
    Float(FloatConversion),
}

#[derive(Clone, Copy)]
enum IntegerConversion {
    /// `i`, in the base the printed variable gives.
    Signed,
    /// `d`, in base 10, which the printed variable's `base` does not change.
    Decimal,
    /// `o`.
    Octal,
    /// `x` and `X`.
    Hexadecimal(Case),
}

#[derive(Clone, Copy)]
enum FloatConversion {
    /// `f`.
    Fixed,
    /// `e` and `E`.
    Scientific(Case),
    /// `g` and `G`.
    General(Case),
    /// `r` and `R`.
    Rounded(Case),
}

/// Reads the decimal digits at the start of `characters` as a number, 0
/// when there are none, or returns `None` when it exceeds `limit`.
fn number(characters: &mut Peekable<Chars<'_>>, limit: usize) -> Option<usize> {
    let mut value: usize = 0;
    while let Some(digit) = characters.next_if(char::is_ascii_digit) {
        let digit = usize::try_from(digit.to_digit(10)?).ok()?;
        value = value.checked_mul(10)?.checked_add(digit)?;
        if value > limit {
            return None;
        }
    }
    Some(value)
}

/// The digits of `magnitude` in `base`, the letters above 9 in `case`, or
/// `None` when `base` is outside [`BASES`].
fn radix_digits(mut magnitude: u64, base: u32, case: Case) -> Option<String> {
    if !BASES.contains(&base) {
        return None;
    }
    let mut digits = Vec::new();
    loop {
        let digit = u32::try_from(magnitude % u64::from(base)).ok()?;
        let digit = char::from_digit(digit, base)?;
        digits.push(match case {
            Case::Lower => digit,
            Case::Upper => digit.to_ascii_uppercase(),
        });
        magnitude /= u64::from(base);
        if magnitude == 0 {
            break;
        }
    }
    Some(digits.iter().rev().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A value of a row of a table: an integer or a float variable.
    enum Value {
        Integer(i32),
        Float(f64),
    }

    fn integer(format: &str, value: i64) -> Option<String> {
        Format::parse(format)
            .expect("the format parses")
            .format_integer(value, 10, false)
    }

    fn float(format: &str, value: f64) -> Option<String> {
        Format::parse(format)
            .expect("the format parses")
            .format_float(value, false)
    }

    /// Every row of the QTI 3 Best Practices and Implementation Guide,
    /// Appendix E "Format Attribute of Printed Variable", as the guide
    /// writes it: `_` stands for a space. An integer input under a float
    /// code is formatted both as an integer and as a float.
    #[test]
    fn every_row_of_the_guide_formats_as_the_guide_shows() {
        let rows = [
            ("%i", Value::Integer(-987), "-987"),
            ("%.4i", Value::Integer(-987), "-0987"),
            ("%.0i", Value::Integer(0), ""),
            ("%8i", Value::Integer(987), "_____987"),
            ("%2i", Value::Integer(987), "987"),
            ("%-8i", Value::Integer(987), "987_____"),
            ("%08i", Value::Integer(987), "00000987"),
            ("%+i", Value::Integer(987), "+987"),
            ("%_i", Value::Integer(987), "_987"),
            ("%o", Value::Integer(987), "1733"),
            ("%#o", Value::Integer(987), "01733"),
            ("%x", Value::Integer(987), "3db"),
            ("%#x", Value::Integer(987), "0x3db"),
            ("%X", Value::Integer(987), "3DB"),
            ("%#X", Value::Integer(987), "0X3DB"),
            ("%f", Value::Float(987.654), "987.654000"),
            ("%.2f", Value::Float(987.654), "987.65"),
            ("%#.0f", Value::Integer(987), "987."),
            ("%e", Value::Float(987.654), "9.876540e+02"),
            ("%.2e", Value::Float(987.654), "9.88e+02"),
            ("%E", Value::Float(987.654), "9.876540E+02"),
            ("%g", Value::Float(987_654.321), "987654"),
            ("%g", Value::Integer(987), "987"),
            ("%g", Value::Integer(987_654_321), "9.87654e+08"),
            ("%g", Value::Float(0.000_098_765_432_1), "9.87654e-05"),
            ("%#g", Value::Integer(987), "987.000"),
            ("%G", Value::Float(0.000_098_765_432_1), "9.87654E-05"),
            ("%r", Value::Float(0.000_098_765_432_1), "0.0000987654"),
            ("%R", Value::Float(0.000_098_765_432_1), "0.0000987654"),
        ];
        for (format, value, expected) in rows {
            let format = format.replace('_', " ");
            let expected = Some(expected.replace('_', " "));
            match value {
                Value::Integer(value) => {
                    assert_eq!(integer(&format, i64::from(value)), expected, "{format}");
                    let parsed = Format::parse(&format).expect("the format parses");
                    if let Some(text) = parsed.format_float(f64::from(value), false) {
                        assert_eq!(Some(text), expected, "{format} of a float");
                    }
                }
                Value::Float(value) => assert_eq!(float(&format, value), expected, "{format}"),
            }
        }
    }

    #[test]
    fn the_code_i_writes_the_digits_of_the_given_base() {
        let format = Format::parse("%i").expect("the format parses");
        assert_eq!(
            format.format_integer(987, 2, false).as_deref(),
            Some("1111011011")
        );
        assert_eq!(
            format.format_integer(-987, 2, false).as_deref(),
            Some("-1111011011")
        );
        assert_eq!(
            format.format_integer(987, 16, false).as_deref(),
            Some("3db")
        );
        assert_eq!(format.format_integer(71, 36, false).as_deref(), Some("1z"));
        assert_eq!(
            format.format_integer(i64::MIN, 2, false),
            Some(["-1", &"0".repeat(63)].concat())
        );
        let padded = Format::parse("%+.12i").expect("the format parses");
        assert_eq!(
            padded.format_integer(987, 2, false).as_deref(),
            Some("+001111011011")
        );
    }

    /// The test of interpretation INT-047 of the conformance suite.
    #[test]
    fn the_code_d_writes_an_integer_in_base_10_and_takes_no_float() {
        let d = Format::parse("%+05d").expect("d is a code");
        assert_eq!(d.format_integer(42, 16, false), Some("+0042".to_owned()));
        assert_eq!(d.format_float(2.0, false), None);
    }

    #[test]
    fn a_base_outside_2_to_36_is_not_formatted() {
        let format = Format::parse("%i").expect("the format parses");
        for base in [-2, 0, 1, 37, i64::MAX] {
            assert_eq!(format.format_integer(987, base, false), None, "{base}");
        }
    }

    #[test]
    fn the_base_is_ignored_by_codes_other_than_i() {
        let format = Format::parse("%x").expect("the format parses");
        assert_eq!(format.format_integer(987, 0, false).as_deref(), Some("3db"));
    }

    #[test]
    fn r_rounds_as_g_does_but_allows_any_number_of_leading_zeros() {
        // Scientific form when the figures requested are fewer than the
        // digits left of the point, for both.
        assert_eq!(float("%.3r", 98_765.0).as_deref(), Some("9.88e+04"));
        assert_eq!(float("%.3g", 98_765.0).as_deref(), Some("9.88e+04"));
        assert_eq!(float("%.5R", 98_765.0).as_deref(), Some("98765"));
        assert_eq!(float("%.5G", 98_765.0).as_deref(), Some("98765"));
        assert_eq!(float("%#.2r", 100.0).as_deref(), Some("1.0e+02"));
        // Only g and G limit the leading zeros right of the point.
        assert_eq!(float("%R", 1e-10).as_deref(), Some("0.0000000001"));
        assert_eq!(float("%G", 1e-10).as_deref(), Some("1E-10"));
        assert_eq!(float("%#r", 1e-10).as_deref(), Some("0.000000000100000"));
        assert_eq!(float("%.0r", 0.25).as_deref(), Some("0.2"));
        assert_eq!(float("%r", 9_999_995.0).as_deref(), Some("1e+07"));
    }

    #[test]
    fn power_form_writes_the_exponent_as_a_power_of_ten() {
        let format = Format::parse("%e").expect("the format parses");
        assert_eq!(
            format.format_float(987.654, true).as_deref(),
            Some("9.876540 x 10 to the power 2")
        );
        let upper = Format::parse("%.2E").expect("the format parses");
        assert_eq!(
            upper.format_float(0.000_098_765_432_1, true).as_deref(),
            Some("9.88 x 10 to the power -5")
        );
        let general = Format::parse("%g").expect("the format parses");
        assert_eq!(
            general.format_integer(987_654_321, 10, true).as_deref(),
            Some("9.87654 x 10 to the power 8")
        );
        assert_eq!(general.format_float(987.0, true).as_deref(), Some("987"));
        let integer = Format::parse("%i").expect("the format parses");
        assert_eq!(
            integer.format_integer(987, 10, true).as_deref(),
            Some("987")
        );
    }

    #[test]
    fn text_around_the_specification_is_copied_and_a_double_percent_is_one() {
        assert_eq!(
            float("Total: %.1f points", 9.25).as_deref(),
            Some("Total: 9.2 points")
        );
        assert_eq!(integer("100%% of %i", 7).as_deref(), Some("100% of 7"));
        assert_eq!(integer("%i%%", 7).as_deref(), Some("7%"));
        assert_eq!(integer("€%-3i|", 7).as_deref(), Some("€7  |"));
    }

    #[test]
    fn a_format_without_exactly_one_valid_specification_is_rejected() {
        for format in [
            "", "abc", "100%%", "%", "%%i%", "%i %i", "%s", "%u", "%li", "%*i", "%.*i", "%5", "%.",
            "%-",
        ] {
            assert!(Format::parse(format).is_none(), "{format}");
        }
        assert!(Format::parse("%.i").is_some());
    }

    #[test]
    fn a_width_or_precision_above_its_bound_is_rejected() {
        assert!(Format::parse(&format!("%{MAX_FIELD_WIDTH}f")).is_some());
        assert!(Format::parse(&format!("%{}f", MAX_FIELD_WIDTH + 1)).is_none());
        assert!(Format::parse(&format!("%.{MAX_PRECISION}f")).is_some());
        assert!(Format::parse(&format!("%.{}f", MAX_PRECISION + 1)).is_none());
        assert!(Format::parse("%999999999f").is_none());
        assert!(Format::parse("%.99999999999999999999999999i").is_none());
    }

    #[test]
    fn the_widest_conversion_fills_the_widest_field() {
        let widest = float(&format!("%+.{MAX_PRECISION}f"), -f64::MAX).expect("it formats");
        assert_eq!(widest.len(), MAX_FIELD_WIDTH);
        let smallest =
            float(&format!("%.{MAX_PRECISION}f"), f64::from_bits(1)).expect("it formats");
        assert!(smallest.ends_with('5'));
        let integer = integer(&format!("%.{MAX_PRECISION}e"), i64::MIN).expect("it formats");
        assert!(integer.starts_with("-9.223372036854775808000"));
    }

    #[test]
    fn nan_and_infinities_print_their_qti_lexical_forms() {
        assert_eq!(float("%f", f64::NAN).as_deref(), Some("NaN"));
        assert_eq!(float("%+E", -f64::NAN).as_deref(), Some("NaN"));
        assert_eq!(float("%e", f64::INFINITY).as_deref(), Some("INF"));
        assert_eq!(float("%.2f", f64::NEG_INFINITY).as_deref(), Some("-INF"));
        assert_eq!(float("%+g", f64::INFINITY).as_deref(), Some("+INF"));
        assert_eq!(float("% r", f64::INFINITY).as_deref(), Some(" INF"));
        assert_eq!(float("%08f", f64::INFINITY).as_deref(), Some("     INF"));
        assert_eq!(float("%-6f", f64::NAN).as_deref(), Some("NaN   "));
    }

    #[test]
    fn a_float_under_an_integer_code_is_not_formatted() {
        for format in ["%i", "%o", "%x", "%X"] {
            assert_eq!(float(format, 987.0), None, "{format}");
        }
    }

    #[test]
    fn a_negative_integer_under_an_unsigned_code_is_not_formatted() {
        for format in ["%o", "%x", "%X"] {
            assert_eq!(integer(format, -987), None, "{format}");
        }
        assert_eq!(integer("%x", 0).as_deref(), Some("0"));
    }

    #[test]
    fn the_flags_combine_as_c_resolves_them() {
        assert_eq!(float("%+08.2f", -1.5).as_deref(), Some("-0001.50"));
        assert_eq!(integer("%#010x", 987).as_deref(), Some("0x000003db"));
        assert_eq!(integer("%08.3i", 987).as_deref(), Some("     987"));
        assert_eq!(integer("%-08i", 987).as_deref(), Some("987     "));
        assert_eq!(integer("%+ i", 987).as_deref(), Some("+987"));
        assert_eq!(integer("% .0i", 0).as_deref(), Some(" "));
        assert_eq!(integer("%#i", 987).as_deref(), Some("987"));
        assert_eq!(integer("%#o", 0).as_deref(), Some("0"));
        assert_eq!(integer("%#.0o", 0).as_deref(), Some("0"));
        assert_eq!(integer("%#.5o", 987).as_deref(), Some("01733"));
        assert_eq!(integer("%#x", 0).as_deref(), Some("0"));
        assert_eq!(float("%#.0e", 987.654).as_deref(), Some("1.e+03"));
        assert_eq!(float("%010.2e", -987.654).as_deref(), Some("-09.88e+02"));
    }

    #[test]
    fn a_negative_zero_keeps_its_sign() {
        assert_eq!(float("%.2f", -0.0).as_deref(), Some("-0.00"));
        assert_eq!(float("%.2f", -0.001).as_deref(), Some("-0.00"));
        assert_eq!(float("%e", 0.0).as_deref(), Some("0.000000e+00"));
    }

    #[test]
    fn an_integer_and_a_float_round_a_tie_alike() {
        for (value, expected) in [
            (25, "2e+01"),
            (35, "4e+01"),
            (-45, "-4e+01"),
            (251, "3e+02"),
        ] {
            assert_eq!(integer("%.0e", value).as_deref(), Some(expected), "{value}");
            let value = f64::from(i32::try_from(value).expect("the value fits"));
            assert_eq!(float("%.0e", value).as_deref(), Some(expected), "{value}");
        }
        assert_eq!(integer("%.1e", 999).as_deref(), Some("1.0e+03"));
    }

    #[test]
    fn an_integer_under_a_float_code_keeps_every_digit() {
        assert_eq!(
            integer("%.15e", 9_007_199_254_740_993).as_deref(),
            Some("9.007199254740993e+15")
        );
        assert_eq!(
            integer("%.1f", 9_007_199_254_740_993).as_deref(),
            Some("9007199254740993.0")
        );
        assert_eq!(
            integer("%.18g", i64::MIN).as_deref(),
            Some("-9.22337203685477581e+18")
        );
    }
}
