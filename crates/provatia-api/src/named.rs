//! Enumerations written by name: displayed, serialised, read, and described
//! in the API description by the name each value is defined with.

use thiserror::Error;

/// A name that names no value of an enumeration.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{name} is not {what}")]
pub struct UnknownNameError {
    /// The name given.
    pub name: String,
    /// What a value of the enumeration is, such as `a scope`.
    pub what: &'static str,
}

/// Defines an enumeration of an API, each value written with its name. After
/// the type's name stand what a value is, for the error of a name that names
/// none, and the type's description in the API description, which lists after
/// it each value that has a comment, with that comment; and `as` its name
/// there, where that is not the type's.
///
/// The type has the constant `ALL` of its values, in the order they are
/// written, and `name`, and implements `Display`, `FromStr`, `Serialize`,
/// `Deserialize`, `PartialSchema`, `ToSchema`, and
/// [`member::Enumeration`](crate::member::Enumeration) by the names. With the
/// feature `sqlx`, it is bound and read as the `text` of the name.
#[macro_export]
macro_rules! named_values {
    (
        $(#[$attribute:meta])*
        $vis:vis enum $type:ident($what:literal, $description:literal $(, as $schema:literal)? $(,)?) {
            $(
                $(#[doc = $meaning:literal])*
                // `$default` matches nothing: only what names a variable can
                // be repeated below.
                $(#[default $($default:tt)?])?
                $value:ident = $name:literal,
            )+
        }
    ) => {
        $(#[$attribute])*
        $vis enum $type {
            $(
                $(#[doc = $meaning])*
                $(#[default $($default)?])?
                $value,
            )+
        }

        impl $type {
            /// Every value, in order.
            $vis const ALL: [Self; [$($name),+].len()] = [$(Self::$value),+];

            /// The value's name, as the API writes it.
            #[must_use]
            $vis const fn name(self) -> &'static str {
                match self {
                    $(Self::$value => $name,)+
                }
            }
        }

        impl ::std::fmt::Display for $type {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(self.name())
            }
        }

        impl ::std::str::FromStr for $type {
            type Err = $crate::UnknownNameError;

            fn from_str(name: &str) -> ::std::result::Result<Self, Self::Err> {
                Self::ALL
                    .into_iter()
                    .find(|value| value.name() == name)
                    .ok_or_else(|| $crate::UnknownNameError {
                        name: name.to_owned(),
                        what: $what,
                    })
            }
        }

        impl $crate::__private::serde::Serialize for $type {
            fn serialize<S: $crate::__private::serde::Serializer>(
                &self,
                serializer: S,
            ) -> ::std::result::Result<S::Ok, S::Error> {
                serializer.serialize_str(self.name())
            }
        }

        impl<'de> $crate::__private::serde::Deserialize<'de> for $type {
            fn deserialize<D: $crate::__private::serde::Deserializer<'de>>(
                deserializer: D,
            ) -> ::std::result::Result<Self, D::Error> {
                let name = <::std::borrow::Cow<'de, str> as $crate::__private::serde::Deserialize>::deserialize(
                    deserializer,
                )?;
                name.parse()
                    .map_err(<D::Error as $crate::__private::serde::de::Error>::custom)
            }
        }

        impl $crate::__private::utoipa::PartialSchema for $type {
            fn schema() -> $crate::__private::utoipa::openapi::RefOr<
                $crate::__private::utoipa::openapi::schema::Schema,
            > {
                $crate::__private::utoipa::openapi::schema::ObjectBuilder::new()
                    .schema_type($crate::__private::utoipa::openapi::schema::Type::String)
                    .enum_values(Some(Self::ALL.map(Self::name)))
                    .description(Some($crate::__private::with_meanings(
                        $description,
                        &[$(($name, &[$($meaning),*])),+],
                    )))
                    .into()
            }
        }

        impl $crate::__private::utoipa::ToSchema for $type {
            $(fn name() -> ::std::borrow::Cow<'static, str> {
                ::std::borrow::Cow::Borrowed($schema)
            })?
        }

        impl $crate::member::Enumeration for $type {}

        $crate::__held_by_name!($type);
    };
}

/// The `description` of an enumeration, followed by a list in Markdown of the
/// values that have a comment, whose lines each begin with a space.
#[doc(hidden)]
#[must_use]
pub fn with_meanings(description: &str, values: &[(&str, &[&str])]) -> String {
    let meanings: Vec<String> = values
        .iter()
        .filter(|(_, comment)| !comment.is_empty())
        .map(|(name, comment)| format!("- `{name}`:{}", comment.join("\n ")))
        .collect();
    if meanings.is_empty() {
        description.to_owned()
    } else {
        format!("{description}\n\n{}", meanings.join("\n"))
    }
}

/// Without the feature `sqlx`, nothing.
#[cfg(not(feature = "sqlx"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __held_by_name {
    ($type:ident) => {};
}

#[cfg(test)]
mod tests {
    use utoipa::PartialSchema;

    crate::named_values! {
        /// A locale of the interface.
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
        enum Locale("a locale", "A locale of the interface.") {
            #[default]
            English = "en",
            /// The language of most candidates, which
            /// the examinations are in.
            Indonesian = "id",
        }
    }

    #[test]
    fn a_value_is_written_read_and_described_by_its_name() {
        assert_eq!(Locale::ALL, [Locale::English, Locale::Indonesian]);
        assert_eq!(crate::member::values::<Locale>(), ["en", "id"]);
        let written = serde_json::to_string(&Locale::ALL).expect("JSON");
        assert_eq!(written, r#"["en","id"]"#);
        let read: Vec<Locale> = serde_json::from_str(&written).expect("the values");
        assert_eq!(read, Locale::ALL);
        let refused = "fr".parse::<Locale>().expect_err("no name of a locale");
        assert_eq!(refused.to_string(), "fr is not a locale");
        assert_eq!(Locale::default(), Locale::English);
    }

    #[test]
    fn the_comment_of_a_value_describes_it_in_the_api() {
        let schema = serde_json::to_value(Locale::schema()).expect("a schema");
        assert_eq!(
            schema["description"],
            "A locale of the interface.\n\n- `id`: The language of most candidates, which\n  the examinations are in."
        );
    }
}
