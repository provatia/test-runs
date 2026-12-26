//! How the types of the model are bound to their elements: what each field
//! holds, and from that how the type is read and written.
//!
//! [`element!`] binds a struct, in one statement after it, and
//! [`elements!`] an enum. An element that no statement fits, such as one
//! whose child depends on the value of an attribute, implements
//! [`ElementType`] by hand, with the [`Attributes`], [`Children`], and
//! [`Writer`] that the statements use too.
//!
//! [`Attributes`]: crate::element::read::Attributes
//! [`Children`]: crate::element::read::Children

pub(crate) mod extension_naming;
pub(crate) mod ids;
pub(crate) mod read;
pub(crate) mod unsafe_markup;
pub(crate) mod write;

mod fields;
mod statement;

pub(crate) use fields::{
    AttributeField, AttributeGroup, Child, ChildField, Named, NamedChildren, at_least_one, required,
};
pub(crate) use statement::{attribute_group, element, elements, hyphenated};

use crate::element::read::{Read, Reporter};
use crate::element::write::{WriteXml, Writer};
use crate::xml::Element;

/// A type of the model that holds one element.
pub(crate) trait ElementType: Sized {
    /// Reads `element`, whatever its name.
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self>;

    /// Writes it as an element named `name`.
    fn write_as(&self, writer: &mut Writer, name: &str);
}

/// An [`ElementType`] whose element has the same name wherever it stands.
pub(crate) trait NamedElement: ElementType {
    /// The name of the element.
    const NAME: &'static str;
}

impl<T: NamedElement> WriteXml for T {
    fn write(&self, writer: &mut Writer) {
        self.write_as(writer, T::NAME);
    }
}

impl<T: ElementType> ElementType for Box<T> {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        T::read(reporter, element).map(Box::new)
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        T::write_as(self, writer, name);
    }
}
