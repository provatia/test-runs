//! What a field of a struct may hold of its element: an attribute, a group
//! of them, or children. The type of the field says how many: `Option` is
//! one that need not be there, and `Vec` as many as there are.

use std::fmt::Display;

use super::{ElementType, NamedElement};
use crate::element::read::{self, Attributes, Children, Read, Reporter};
use crate::element::write::{WriteXml, Writer, WrittenAttributes};
use crate::simple_types::{ExtensionAttribute, FromText};
use crate::xml::{Element, Name, QTI};

/// A field that holds one attribute: a value where the element requires the
/// attribute, and an `Option` where it does not.
pub(crate) trait AttributeField: Sized {
    /// The value, without the `Option`.
    type Value;

    /// Reads the attribute `name` as a `T`, which `value` makes the value.
    fn read<T: FromText>(
        reporter: &mut Reporter,
        attributes: &mut Attributes<'_>,
        name: &str,
        value: impl Fn(T) -> Self::Value,
    ) -> Read<Self>;

    /// `attributes` with the attribute `name`, where there is a value.
    fn written<'a>(
        &self,
        name: &'a str,
        attributes: WrittenAttributes<'a>,
    ) -> WrittenAttributes<'a>;
}

impl<V: FromText + Display> AttributeField for V {
    type Value = V;

    fn read<T: FromText>(
        reporter: &mut Reporter,
        attributes: &mut Attributes<'_>,
        name: &str,
        value: impl Fn(T) -> V,
    ) -> Read<Self> {
        attributes.required(reporter, name).map(value)
    }

    fn written<'a>(
        &self,
        name: &'a str,
        attributes: WrittenAttributes<'a>,
    ) -> WrittenAttributes<'a> {
        attributes.with(name, self)
    }
}

impl<V: FromText + Display> AttributeField for Option<V> {
    type Value = V;

    fn read<T: FromText>(
        reporter: &mut Reporter,
        attributes: &mut Attributes<'_>,
        name: &str,
        value: impl Fn(T) -> V,
    ) -> Read<Self> {
        Ok(attributes.optional(reporter, name)?.map(value))
    }

    fn written<'a>(
        &self,
        name: &'a str,
        attributes: WrittenAttributes<'a>,
    ) -> WrittenAttributes<'a> {
        attributes.with_optional(name, self.as_ref())
    }
}

/// A field that holds several attributes: those that some elements share, or
/// every one that is left.
pub(crate) trait AttributeGroup: Sized {
    fn read(reporter: &mut Reporter, attributes: &mut Attributes<'_>) -> Read<Self>;

    /// `attributes` with those the field holds.
    fn written<'a>(&'a self, attributes: WrittenAttributes<'a>) -> WrittenAttributes<'a>;
}

impl AttributeGroup for Vec<ExtensionAttribute> {
    fn read(reporter: &mut Reporter, attributes: &mut Attributes<'_>) -> Read<Self> {
        Ok(attributes.finish_with_extensions(reporter))
    }

    fn written<'a>(&'a self, attributes: WrittenAttributes<'a>) -> WrittenAttributes<'a> {
        attributes.with_extensions(self)
    }
}

/// What a child of an element is read as: a [`NamedElement`], or an enum of
/// the several that may stand in one place
/// ([`elements!`](super::elements)).
pub(crate) trait Child: Sized {
    /// The names it may have, such as `td or th`.
    const NAMES: &'static str;

    /// Reads `child`, a child of `parent`, if it is one.
    fn read_child(reporter: &mut Reporter, child: &Element, parent: &Element)
    -> Option<Read<Self>>;

    /// Whether an element named `name`, which is none, stands for one where
    /// the parent lacks it, and is reported in its stead.
    fn is_stand_in(_name: &Name) -> bool {
        false
    }

    /// What is said of an element without the child that it requires.
    fn absence() -> String {
        format!("needs {}", Self::NAMES)
    }
}

impl<T: NamedElement> Child for T {
    const NAMES: &'static str = T::NAME;

    fn read_child(reporter: &mut Reporter, child: &Element, _: &Element) -> Option<Read<Self>> {
        child
            .name
            .is(Some(QTI), T::NAME)
            .then(|| T::read(reporter, child))
    }

    fn absence() -> String {
        format!("lacks the required element {}", T::NAME)
    }
}

/// A field that holds children: a [`Child`] that must be there, an `Option`
/// of one that need not, or a `Vec` of as many as there are.
pub(crate) trait ChildField: Sized {
    /// Reads the children that are the field's.
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self>;
}

impl<T: Child> ChildField for T {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let read = ChildField::read_from(reporter, children)?;
        required(reporter, children, read)
    }
}

/// `read`, the child of a field that the content model requires: its absence
/// is reported or, in its stead, the first child left that stands for it.
pub(crate) fn required<T: Child>(
    reporter: &mut Reporter,
    children: &mut Children<'_>,
    read: Option<T>,
) -> Read<T> {
    if let Some(read) = read {
        return Ok(read);
    }
    children.reject_first(reporter, T::is_stand_in)?;
    children.reject_parent(reporter, &T::absence())
}

impl<T: Child> ChildField for Option<T> {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let parent = children.parent();
        let mut read = children.take(|child| T::read_child(reporter, child, parent));
        read.next().transpose()
    }
}

impl<T: Child> ChildField for Vec<T> {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let parent = children.parent();
        read::all(children.take(|child| T::read_child(reporter, child, parent)))
    }
}

/// Reads the children of a field that holds one of them at least.
pub(crate) fn at_least_one<T: Child>(
    reporter: &mut Reporter,
    children: &mut Children<'_>,
) -> Read<Vec<T>> {
    let read: Vec<T> = ChildField::read_from(reporter, children)?;
    if read.is_empty() {
        children.reject_first(reporter, T::is_stand_in)?;
    }
    children.non_empty(reporter, read, T::NAMES)
}

/// A field that holds the children of one name, which the statement gives:
/// an [`ElementType`] that must be there, an `Option` of one that need not,
/// or a `Vec` of as many as there are.
pub(crate) trait NamedChildren: Sized {
    fn read_named(reporter: &mut Reporter, children: &mut Children<'_>, name: &str) -> Read<Self>;

    fn write_named(&self, writer: &mut Writer, name: &str);
}

impl<T: ElementType> NamedChildren for T {
    fn read_named(reporter: &mut Reporter, children: &mut Children<'_>, name: &str) -> Read<Self> {
        children.required(reporter, name, T::read)
    }

    fn write_named(&self, writer: &mut Writer, name: &str) {
        self.write_as(writer, name);
    }
}

impl<T: ElementType> NamedChildren for Option<T> {
    fn read_named(reporter: &mut Reporter, children: &mut Children<'_>, name: &str) -> Read<Self> {
        children.read_optional(reporter, name, T::read)
    }

    fn write_named(&self, writer: &mut Writer, name: &str) {
        if let Some(child) = self {
            child.write_as(writer, name);
        }
    }
}

impl<T: ElementType> NamedChildren for Vec<T> {
    fn read_named(reporter: &mut Reporter, children: &mut Children<'_>, name: &str) -> Read<Self> {
        children.each(reporter, name, T::read)
    }

    fn write_named(&self, writer: &mut Writer, name: &str) {
        for child in self {
            child.write_as(writer, name);
        }
    }
}

/// [`NamedChildren`] and their name, to be written.
pub(crate) struct Named<'a, T>(pub(crate) &'static str, pub(crate) &'a T);

impl<T: NamedChildren> WriteXml for Named<'_, T> {
    fn write(&self, writer: &mut Writer) {
        self.1.write_named(writer, self.0);
    }
}
