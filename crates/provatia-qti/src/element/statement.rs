//! The statements that bind a struct or an enum of the model to its
//! element. The test of this module shows a whole one, with what follows
//! from it.

/// Binds a struct of the model to its element:
///
/// ```ignore
/// element!(part Moon at location = "qti-moon" [
///     identifier, mime_type = "type", href as Url, ..attributes
/// ] {
///     prompt, #[non_empty] craters, basin = "qti-basin", content of BLOCK_STATIC
/// } checked by reject_picture_of_another);
/// ```
///
/// - `"qti-moon"` is the element's name. A struct without one is named by
///   what holds it, such as the enum that holds `ul` and `ol`. Such a one
///   may have a type parameter, `Basin<U>`, of the values it holds.
/// - The brackets hold its attributes, in the order they are read and
///   written, each by the field that holds it ([`AttributeField`]). The
///   field `match_max` holds `match-max`; another name follows an `=`.
///   `href as Url` reads the text as a `Url`, which wraps the field's type,
///   and `title with document_title` reads it by that method of
///   [`Attributes`]. `..attributes` is an [`AttributeGroup`]; the
///   extensions, which take every attribute left, come last, as
///   `..extensions != QTI` where the XSD admits those of other namespaces
///   alone.
/// - The braces hold its children, in order, each by the field that holds
///   them ([`ChildField`]). `#[non_empty]` asks for one at least. A name
///   after an `=` is that of children whose type has none
///   ([`NamedChildren`]), and `content_body in PROMPT` holds the content of
///   a `qti-content-body` of that [`ContentModel`].
///   `content of BLOCK_STATIC` stands last: it takes every child left, as
///   content of that model.
/// - An element of text and elements has `mixed { content in PROMPT }` in
///   place of children.
/// - `checked by` names functions that look at the element as it is written
///   and report what no field shows, such as an attribute that another one
///   asks for. The element is read all the same.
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
        $(checked by $($check:ident),+)?
    ) => {
        $crate::element::element!(
            $type $(at $location)? $(= $name)? [$($attributes)*]
            $(mixed { $mixed in $model })?
            $({ $($children)* })?
            $(checked by $($check),+)?
        );
        $crate::content::walk_fields!(part $type { $($mixed)? $($($children)*)? });
    };
    (
        $type:ident $(<$parameter:ident>)? $(at $location:ident)? $(= $name:literal)?
        // Each entry is a group, a field, or nothing between empty brackets.
        [$(
            $(..$group:ident $(!= $own:ident)?)?
            $($field:ident $(as $text:ident)? $(with $read:ident)? $(= $attribute:literal)?)?
        ),+]
        // The content is mixed or children.
        $(mixed { $mixed:ident in $model:ident })?
        $({ $(
            $(#[$non_empty:ident])? $child:ident
            $(in $body:ident)? $(of $left:ident)? $(= $element:literal)?
        ),* })?
        $(checked by $($check:ident),+)?
    ) => {
        impl $(<$parameter: $crate::simple_types::FromText + std::fmt::Display>)?
            $crate::element::ElementType for $type $(<$parameter>)?
        {
            fn read(
                reporter: &mut $crate::element::read::Reporter,
                element: &$crate::xml::Element,
            ) -> $crate::element::read::Read<Self> {
                $($($check(reporter, element);)+)?
                // Everything is read before the first `?`, so that every
                // violation is reported.
                let attributes = &mut $crate::element::read::Attributes::new(element);
                $(
                    $(let $group = $crate::element::element!(
                        @read_group reporter, attributes, $($own)?
                    );)?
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
                    let children =
                        &mut $crate::element::element!(@children reporter, element, $($child)*);
                    $(let $child = $crate::element::element!(
                        @read_children reporter, children,
                        $($non_empty)? $(in $body)? $(of $left)? $(= $element)?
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

    // Reads the attributes that a group holds.
    (@read_group $reporter:ident, $attributes:ident,) => {
        $crate::element::AttributeGroup::read($reporter, $attributes)
    };
    (@read_group $reporter:ident, $attributes:ident, $own:ident) => {
        $crate::element::read::Read::Ok(
            $attributes.finish_with_namespaced_extensions($reporter, $crate::xml::$own),
        )
    };

    // The children, of which an element with no field for any has none.
    (@children $reporter:ident, $element:ident,) => {
        $crate::element::read::Children::none($reporter, $element)
    };
    (@children $reporter:ident, $element:ident, $($child:ident)+) => {
        $crate::element::read::Children::new($reporter, $element)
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
    // Every child that is left.
    (@read_children $reporter:ident, $children:ident, of $model:ident) => {
        $crate::content::read_left($reporter, $children, $crate::content::ContentModel::$model)
    };
    (@read_children $reporter:ident, $children:ident, non_empty of $model:ident) => {
        $crate::element::element!(@read_children $reporter, $children, of $model)
            .and_then(|content| $children.non_empty($reporter, content, "block of content"))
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
    use crate::content::BlockStatic;
    use crate::diagnostics::Location;
    use crate::element::ElementType;
    use crate::element::read::{self, Reporter};
    use crate::element::unsafe_markup::Url;
    use crate::element::write::Writer;
    use crate::simple_types::{ExtensionAttribute, Identifier, Lexical};
    use crate::xml::{self, Element, QTI};

    /// A `qti-moon`, an element of no schema.
    #[derive(Debug, PartialEq)]
    struct Moon {
        identifier: Identifier,
        orbit_days: Option<Lexical<f64>>,
        mime_type: Option<String>,
        href: String,
        extensions: Vec<ExtensionAttribute>,
        craters: Vec<Crater>,
        basin: Option<Basin<Lexical<i64>>>,
        content: Vec<BlockStatic>,
        location: Location,
    }

    element!(Moon at location = "qti-moon" [
        identifier, orbit_days, mime_type = "type", href as Url, ..extensions
    ] {
        #[non_empty] craters, basin = "qti-basin", content of BLOCK_STATIC
    } checked by reject_picture_of_another);

    /// Reports a moon whose `href` does not begin with its `identifier`.
    fn reject_picture_of_another(reporter: &mut Reporter, moon: &Element) {
        let value = |name| moon.attribute(None, name).map(|it| it.value.as_str());
        if let (Some(identifier), Some(href)) = (value("identifier"), value("href"))
            && !href.starts_with(identifier)
        {
            reporter.report(moon.position, "qti-moon shows the picture of another");
        }
    }

    /// A `qti-crater`, which vendors describe further.
    #[derive(Debug, PartialEq)]
    struct Crater {
        width: Lexical<i64>,
        extensions: Vec<ExtensionAttribute>,
    }

    element!(Crater = "qti-crater" [width, ..extensions != QTI] {});

    /// A `qti-basin`, as wide as a `W` says.
    #[derive(Debug, PartialEq)]
    struct Basin<W> {
        width: W,
    }

    element!(Basin<W> [width] {});

    fn read(text: &str) -> Result<Moon, String> {
        let root = xml::parse(text).expect("the document is well-formed");
        read::tree(&root, QTI, "qti-moon", ElementType::read, |_, _, _| {})
            .map_err(|error| error.to_string())
    }

    #[test]
    fn a_statement_reads_what_it_writes() {
        let written = r#"<qti-moon xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="phobos" orbit-days="0.32" type="image/png" href="phobos.png" data-of="mars">
  <qti-crater width="9"/>
  <qti-crater width="2" xmlns:data-ext0="urn:example:craters" data-ext0:name="Hall"/>
  <qti-basin width="1"/>
  <p>It rises in the west.</p>
</qti-moon>"#;
        let moon = read(written).expect("the moon reads");
        assert_eq!(moon.identifier.as_str(), "phobos");
        assert_eq!(moon.href, "phobos.png");
        assert_eq!((moon.craters.len(), moon.content.len()), (2, 1));
        assert_eq!(Writer::element(&moon), written);
    }

    #[test]
    fn a_statement_reports_every_violation_at_once() {
        let refused = read(
            r#"<qti-moon xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="deimos"
    orbit-days="long" href="javascript:orbit()">
  <qti-basin/>
  <qti-crater width="9" name="Swift"/>
</qti-moon>"#,
        );
        let expected = [
            "1:1: qti-moon shows the picture of another",
            "1:1: qti-moon needs at least one qti-crater",
            "2:5: attribute orbit-days of qti-moon is \"long\"; expected a number",
            "2:23: attribute href of qti-moon is \"javascript:orbit()\"; expected a URL whose scheme is not javascript or vbscript",
            "3:3: qti-basin lacks the required attribute width",
            "4:3: qti-crater is not allowed here in qti-moon",
        ];
        assert_eq!(refused, Err(expected.join("\n")));
    }
}
