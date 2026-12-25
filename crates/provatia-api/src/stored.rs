//! Identifiers and values of enumerations as PostgreSQL holds them.
//!
//! An [`Id`] is held as a `uuid`, and is read from its written form in a
//! `text` too, as a service holds the identifiers that another gave out.
//! A value of an enumeration that [`named_values!`](crate::named_values)
//! defines is held as the `text` of its name. What a column holds and the
//! type does not know is an error of the statement, which names the column
//! and the value.

use std::str::FromStr;

use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::postgres::{PgArgumentBuffer, PgHasArrayType, PgTypeInfo, PgValueRef};
use sqlx::{Decode, Encode, Postgres, Type, ValueRef};
use uuid::Uuid;

use crate::identifier::{Id, Resource};

impl<R> Type<Postgres> for Id<R> {
    fn type_info() -> PgTypeInfo {
        <Uuid as Type<Postgres>>::type_info()
    }

    fn compatible(column: &PgTypeInfo) -> bool {
        <Uuid as Type<Postgres>>::compatible(column) || <str as Type<Postgres>>::compatible(column)
    }
}

impl<R> PgHasArrayType for Id<R> {
    fn array_type_info() -> PgTypeInfo {
        Uuid::array_type_info()
    }

    fn array_compatible(column: &PgTypeInfo) -> bool {
        Uuid::array_compatible(column) || <String as PgHasArrayType>::array_compatible(column)
    }
}

impl<R: Resource> Encode<'_, Postgres> for Id<R> {
    fn encode_by_ref(&self, buffer: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        self.uuid().encode_by_ref(buffer)
    }
}

impl<'r, R: Resource> Decode<'r, Postgres> for Id<R> {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        if <Uuid as Type<Postgres>>::compatible(&value.type_info()) {
            Uuid::decode(value).map(Self::from)
        } else {
            decode_text(value)
        }
    }
}

/// The value whose written form a `text` holds.
///
/// # Errors
///
/// Returns the error of text that is none.
#[doc(hidden)]
pub fn decode_text<T>(value: PgValueRef<'_>) -> Result<T, BoxDynError>
where
    T: FromStr<Err: std::error::Error + Send + Sync + 'static>,
{
    Ok(<&str as Decode<Postgres>>::decode(value)?.parse()?)
}

/// Lets PostgreSQL hold the enumeration `$type` by the names of its values.
#[doc(hidden)]
#[macro_export]
macro_rules! __held_by_name {
    ($type:ident) => {
        impl $crate::__private::sqlx::Type<$crate::__private::sqlx::Postgres> for $type {
            fn type_info() -> $crate::__private::sqlx::postgres::PgTypeInfo {
                <str as $crate::__private::sqlx::Type<$crate::__private::sqlx::Postgres>>::type_info()
            }

            fn compatible(column: &$crate::__private::sqlx::postgres::PgTypeInfo) -> bool {
                <str as $crate::__private::sqlx::Type<$crate::__private::sqlx::Postgres>>::compatible(
                    column,
                )
            }
        }

        impl $crate::__private::sqlx::postgres::PgHasArrayType for $type {
            fn array_type_info() -> $crate::__private::sqlx::postgres::PgTypeInfo {
                <&str as $crate::__private::sqlx::postgres::PgHasArrayType>::array_type_info()
            }
        }

        impl $crate::__private::sqlx::Encode<'_, $crate::__private::sqlx::Postgres> for $type {
            fn encode_by_ref(
                &self,
                buffer: &mut $crate::__private::sqlx::postgres::PgArgumentBuffer,
            ) -> ::std::result::Result<
                $crate::__private::sqlx::encode::IsNull,
                $crate::__private::sqlx::error::BoxDynError,
            > {
                <&str as $crate::__private::sqlx::Encode<$crate::__private::sqlx::Postgres>>::encode_by_ref(
                    &self.name(),
                    buffer,
                )
            }
        }

        impl<'r> $crate::__private::sqlx::Decode<'r, $crate::__private::sqlx::Postgres> for $type {
            fn decode(
                value: $crate::__private::sqlx::postgres::PgValueRef<'r>,
            ) -> ::std::result::Result<Self, $crate::__private::sqlx::error::BoxDynError> {
                $crate::__private::decode_text(value)
            }
        }
    };
}
