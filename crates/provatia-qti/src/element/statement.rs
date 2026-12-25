//! The statements that bind a struct or an enum of the model to its
//! element. The test of this module shows a whole one, with what follows
//! from it.

/// Binds a struct of the model to its element:
///
/// ```ignore
/// element!(part Moon at location = "qti-moon" [
///     identifier, mime_type = "type", href as Url, ..attributes
/// ] { prompt, #[non_empty] craters, basin = "qti-basin" });
/// ```
///
/// - `"qti-moon"` is the element's name. A struct without one is named by
///   what holds it, such as the enum that holds `ul` and `ol`.
/// - The brackets hold its attributes, in the order they are read and
///   written, each by the field that holds it ([`AttributeField`]). The
///   field `match_max` holds `match-max`; another name follows an `=`.
///   `href as Url` reads the text as a `Url`, which wraps the field's type,
///   and `title with document_title` reads it by that method of
///   [`Attributes`]. `..attributes` is an [`AttributeGroup`]; the
///   extensions, which take every attribute left, come last.
/// - The braces hold its children, in order, each by the field that holds
///   them ([`ChildField`]). `#[non_empty]` asks for one at least. A name
///   after an `=` is that of children whose type has none
///   ([`NamedChildren`]), and `content_body in PROMPT` holds the content of
///   a `qti-content-body` of that [`ContentModel`].
/// - An element of text and elements has `mixed { content in PROMPT }` in
///   place of children.
/// - `part` makes it a part of an item body, with [`walk_fields!`] over the
///   same children.
/// - `at location` names the field that holds where it was read from.
///
/// [`AttributeField`]: super::AttributeField
/// [`AttributeGroup`]: super::AttributeGroup
/// [`Attributes`]: crate::element::read::Attributes
/// [`ChildField`]: super::ChildField
/// [`ContentModel`]: crate::content::ContentModel
/// [`NamedChildren`]: super::NamedChildren
/// [`walk_fields!`]: crate::content::walk_fields
macro_rules! element {
    (
        part $type:ident $(at $location:ident)? $(= $name:literal)? [$($attributes:tt)*]
        $(mixed { $mixed:ident in $model:ident })?
        $({ $($children:tt)* })?
    ) => {
        $crate::element::element!(
            $type $(at $location)? $(= $name)? [$($attributes)*]
            $(mixed { $mixed in $model })?
            $({ $($children)* })?
        );
        $crate::content::walk_fields!(part $type { $($mixed)? $($($children)*)? });
    };
    (
        $type:ident $(at $location:ident)? $(= $name:literal)?
        // Each entry is a group, a field, or nothing between empty brackets.
        [$(
            $(..$group:ident)?
            $($field:ident $(as $text:ident)? $(with $read:ident)? $(= $attribute:literal)?)?
        ),+]
        // The content is mixed or children.
        $(mixed { $mixed:ident in $model:ident })?
        $({ $(
            $(#[$non_empty:ident])? $child:ident $(in $body:ident)? $(= $element:literal)?
        ),* })?
    ) => {
        impl $crate::element::ElementType for $type {
            fn read(
                reporter: &mut $crate::element::read::Reporter,
                element: &$crate::xml::Element,
            ) -> $crate::element::read::Read<Self> {
                // Everything is read before the first `?`, so that every
                // violation is reported.
                let attributes = &mut $crate::element::read::Attributes::new(element);
                $(
                    $(let $group = $crate::element::AttributeGroup::read(reporter, attributes);)?
                    $(let $field = $crate::element::element!(
                        @read reporter, attributes,
                        $field $(as $text)? $(with $read)? $(= $attribute)?
                    );)?
                )+
                attributes.finish(reporter);
                $(let $mixed = $crate::content::read_mixed(
                    reporter,
                    element,
                    $crate::content::ContentModel::$model,
                );)?
                $(
                    let children = &mut $crate::element::read::Children::new(reporter, element);
                    $(let $child = $crate::element::element!(
                        @read_children reporter, children,
                        $($non_empty)? $(in $body)? $(= $element)?
                    );)*
                    children.finish(reporter);
                )?
                Ok(Self {
                    $($($group: $group?,)? $($field: $field?,)?)+
                    $($mixed: $mixed?,)?
                    $($($child: $child?,)*)?
                    $($location: $crate::diagnostics::Location::of(element),)?
                })
            }

            fn write_as(&self, writer: &mut $crate::element::write::Writer, name: &str) {
                let attributes = $crate::element::write::WrittenAttributes::new();
                $(
                    $(let attributes =
                        $crate::element::AttributeGroup::written(&self.$group, attributes);)?
                    $(let attributes = $crate::element::AttributeField::written(
                        &self.$field,
                        $crate::element::element!(@name $field $($attribute)?),
                        attributes,
                    );)?
                )+
                $(writer.mixed(name, attributes, &self.$mixed);)?
                $(writer.children(
                    name,
                    attributes,
                    &[$($crate::element::element!(
                        @written self.$child $(in $body)? $(= $element)?
                    )),*],
                );)?
            }
        }

        $(impl $crate::element::NamedElement for $type {
            const NAME: &'static str = $name;
        })?
    };

    // The name of the attribute that a field holds.
    (@name $field:ident $name:literal) => {
        $name
    };
    (@name $field:ident) => {
        const {
            const FIELD: &str = stringify!($field);
            const NAME: [u8; FIELD.len()] = $crate::element::hyphenated(FIELD);
            match str::from_utf8(&NAME) {
                Ok(name) => name,
                Err(_) => unreachable!(),
            }
        }
    };

    // Reads the attribute that a field holds.
    (@read $reporter:ident, $attributes:ident, $field:ident with $read:ident) => {
        $attributes.$read($reporter)
    };
    (
        @read $reporter:ident, $attributes:ident,
        $field:ident $(as $text:ident)? $(= $attribute:literal)?
    ) => {
        $crate::element::AttributeField::read(
            $reporter,
            $attributes,
            $crate::element::element!(@name $field $($attribute)?),
            |value| { $(let $text(value) = value;)? value },
        )
    };

    // Reads the children that a field holds.
    (@read_children $reporter:ident, $children:ident,) => {
        $crate::element::ChildField::read_from($reporter, $children)
    };
    (@read_children $reporter:ident, $children:ident, non_empty) => {
        $crate::element::at_least_one($reporter, $children)
    };
    (@read_children $reporter:ident, $children:ident, = $name:literal) => {
        $crate::element::NamedChildren::read_named($reporter, $children, $name)
    };
    (@read_children $reporter:ident, $children:ident, in $model:ident) => {
        $crate::content::BodyField::read_body(
            $reporter,
            $children,
            $crate::content::ContentModel::$model,
        )
    };

    // The children that a field holds, to be written.
    (@written $self:ident.$child:ident) => {
        &$self.$child
    };
    (@written $self:ident.$child:ident = $name:literal) => {
        &$crate::element::Named($name, &$self.$child)
    };
    (@written $self:ident.$child:ident in $model:ident) => {
        &$crate::content::Body(&$self.$child)
    };
}

pub(crate) use element;

/// The bytes of `field`, with a hyphen for each underscore.
pub(crate) const fn hyphenated<const LENGTH: usize>(field: &str) -> [u8; LENGTH] {
    let mut name = [0; LENGTH];
    let mut index = 0;
    while index < LENGTH {
        let byte = field.as_bytes()[index];
        name[index] = if byte == b'_' { b'-' } else { byte };
        index += 1;
    }
    name
}

/// Makes a struct an [`AttributeGroup`] of the attributes its fields hold,
/// written as [`element!`] writes them.
///
/// [`AttributeGroup`]: super::AttributeGroup
macro_rules! attribute_group {
    (
        $type:ident $(at $location:ident)?
        [$($field:ident $(as $text:ident)? $(= $attribute:literal)?),*]
    ) => {
        impl $crate::element::AttributeGroup for $type {
            fn read(
                reporter: &mut $crate::element::read::Reporter,
                attributes: &mut $crate::element::read::Attributes<'_>,
            ) -> $crate::element::read::Read<Self> {
                $(let $field = $crate::element::element!(
                    @read reporter, attributes, $field $(as $text)? $(= $attribute)?
                );)*
                Ok(Self {
                    $($field: $field?,)*
                    $($location: $crate::diagnostics::Location::of(attributes.element()),)?
                })
            }

            fn written<'a>(
                &'a self,
                attributes: $crate::element::write::WrittenAttributes<'a>,
            ) -> $crate::element::write::WrittenAttributes<'a> {
                $(let attributes = $crate::element::AttributeField::written(
                    &self.$field,
                    $crate::element::element!(@name $field $($attribute)?),
                    attributes,
                );)*
                attributes
            }
        }
    };
}

pub(crate) use attribute_group;

/// Binds an enum of the model, whose variants each hold one element, to the
/// elements: `elements!(part Cell, "td or th" { Td = "td", Th = "th" })`.
/// Between the name and the braces stands what a parent that has none of
/// them needs. `part` makes it a part of an item body, with
/// [`walk_variants!`] over the same variants.
///
/// [`walk_variants!`]: crate::content::walk_variants
macro_rules! elements {
    (part $type:ident, $names:literal { $($variant:ident = $name:literal),+ }) => {
        $crate::element::elements!($type, $names { $($variant = $name),+ });
        $crate::content::walk_variants!($type { $($variant),+ });
    };
    ($type:ident, $names:literal { $($variant:ident = $name:literal),+ }) => {
        impl $crate::element::Child for $type {
            const NAMES: &'static str = $names;

            fn read_next(
                reporter: &mut $crate::element::read::Reporter,
                children: &mut $crate::element::read::Children<'_>,
            ) -> Option<$crate::element::read::Read<Self>> {
                Some(match children.next_local()? {
                    $($name => $crate::element::ElementType::read(
                        reporter,
                        children.next_element()?,
                    )
                    .map($type::$variant),)+
                    _ => return None,
                })
            }
        }

        impl $crate::element::write::WriteXml for $type {
            fn write(&self, writer: &mut $crate::element::write::Writer) {
                match self {
                    $($type::$variant(element) => {
                        $crate::element::ElementType::write_as(element, writer, $name);
                    })+
                }
            }
        }
    };
}

pub(crate) use elements;

#[cfg(test)]
mod tests {
    use crate::diagnostics::Location;
    use crate::element::ElementType;
    use crate::element::read;
    use crate::element::unsafe_markup::Url;
    use crate::element::write::Writer;
    use crate::simple_types::{ExtensionAttribute, Identifier, Lexical};
    use crate::xml::{self, QTI};

    /// A `qti-moon`, an element of no schema.
    #[derive(Debug, PartialEq)]
    struct Moon {
        identifier: Identifier,
        orbit_days: Option<Lexical<f64>>,
        mime_type: Option<String>,
        href: String,
        extensions: Vec<ExtensionAttribute>,
        craters: Vec<Crater>,
        basin: Option<Crater>,
        location: Location,
    }

    element!(Moon at location = "qti-moon" [
        identifier, orbit_days, mime_type = "type", href as Url, ..extensions
    ] { #[non_empty] craters, basin = "qti-basin" });

    /// A `qti-crater`, or a `qti-basin`, a crater that a sea fills.
    #[derive(Debug, PartialEq)]
    struct Crater {
        width: Lexical<i64>,
    }

    element!(Crater = "qti-crater" [width] {});

    fn read(text: &str) -> Result<Moon, String> {
        let root = xml::parse(text).expect("the document is well-formed");
        read::tree(&root, QTI, "qti-moon", ElementType::read, |_, _, _| {})
            .map_err(|error| error.to_string())
    }

    #[test]
    fn a_statement_reads_what_it_writes() {
        let written = r#"<qti-moon xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="phobos" orbit-days="0.32" type="image/png" href="phobos.png" data-of="mars">
  <qti-crater width="9"/>
  <qti-crater width="2"/>
  <qti-basin width="1"/>
</qti-moon>"#;
        let moon = read(written).expect("the moon reads");
        assert_eq!(moon.identifier.as_str(), "phobos");
        assert_eq!(moon.href, "phobos.png");
        assert_eq!(moon.craters.len(), 2);
        assert_eq!(Writer::element(&moon), written);
    }

    #[test]
    fn a_statement_reports_every_violation_at_once() {
        let refused = read(
            r#"<qti-moon xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    orbit-days="long" href="javascript:orbit()">
  <qti-basin/>
  <qti-crater width="9"/>
</qti-moon>"#,
        );
        let expected = [
            "1:1: qti-moon lacks the required attribute identifier",
            "1:1: qti-moon needs at least one qti-crater",
            "2:5: attribute orbit-days of qti-moon is \"long\"; expected a number",
            "2:23: attribute href of qti-moon is \"javascript:orbit()\"; expected a URL whose scheme is not javascript or vbscript",
            "3:3: qti-basin lacks the required attribute width",
            "4:3: qti-crater is not allowed here in qti-moon",
        ];
        assert_eq!(refused, Err(expected.join("\n")));
    }
}
