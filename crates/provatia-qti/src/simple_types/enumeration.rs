//! The definition of enumerations written as tokens.

/// Defines an enumeration whose values are written as tokens, as those of
/// the QTI 3.0.1 XSD and of the content package schema are: the enum, its
/// constants `ALL` and `EXPECTED`, its methods `token` and `from_token`, and
/// `Display`, which writes the token. The enum and its items have the
/// visibility written before its name; a private enumeration may leave some
/// of them unused.
///
/// ```
/// provatia_qti::enumeration! {
///     /// The kind of a planet.
///     pub PlanetKind {
///         /// A rocky planet.
///         Terrestrial = "terrestrial",
///         /// A gas giant.
///         GasGiant = "gasGiant",
///     }
/// }
///
/// assert_eq!(PlanetKind::from_token("gasGiant"), Some(PlanetKind::GasGiant));
/// assert_eq!(PlanetKind::Terrestrial.to_string(), "terrestrial");
/// assert_eq!(PlanetKind::ALL, [PlanetKind::Terrestrial, PlanetKind::GasGiant]);
/// assert_eq!(PlanetKind::EXPECTED, "one of terrestrial or gasGiant");
/// ```
#[macro_export]
macro_rules! enumeration {
    (
        $(#[$meta:meta])*
        $vis:vis $name:ident {
            $($(#[$variant_meta:meta])* $variant:ident = $token:literal,)+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        $vis enum $name {
            $($(#[$variant_meta])* $variant,)+
        }

        #[allow(dead_code, reason = "a private enumeration may use only part of what is defined")]
        impl $name {
            /// Every value, in the order the definition lists them.
            $vis const ALL: &'static [$name] = &[$($name::$variant,)+];

            /// The tokens, as a message names them where another was written.
            $vis const EXPECTED: &'static str =
                concat!("one of ", $crate::enumeration!(@series $($token),+));

            /// The token that represents the value.
            #[must_use]
            $vis const fn token(self) -> &'static str {
                match self {
                    $($name::$variant => $token,)+
                }
            }

            /// The value `token` represents, if it represents one.
            #[must_use]
            $vis fn from_token(token: &str) -> Option<Self> {
                $name::ALL.iter().copied().find(|value| value.token() == token)
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(self.token())
            }
        }
    };
    // The tokens as a series: `a or b`, or `a, b, or c`.
    (@series $only:literal) => { $only };
    (@series $first:literal, $second:literal) => { concat!($first, " or ", $second) };
    (@series $($token:literal),+) => { $crate::enumeration!(@list $($token),+) };
    (@list $last_but_one:literal, $last:literal) => { concat!($last_but_one, ", or ", $last) };
    (@list $first:literal, $($rest:literal),+) => {
        concat!($first, ", ", $crate::enumeration!(@list $($rest),+))
    };
}

/// Defines an enumeration of the QTI 3.0.1 XSD or the PNP profile with
/// [`enumeration!`](crate::enumeration), read from its token exactly: each
/// type restricts `xs:string`, whose whitespace is part of the value, so a
/// token written with whitespace around it matches none.
macro_rules! qti_enumeration {
    (
        $(#[$meta:meta])*
        $name:ident { $($(#[$variant_meta:meta])* $variant:ident = $token:literal,)+ }
    ) => {
        $crate::enumeration! {
            $(#[$meta])* pub $name { $($(#[$variant_meta])* $variant = $token,)+ }
        }

        impl $crate::simple_types::FromText for $name {
            const EXPECTED: &'static str = $name::EXPECTED;

            fn from_text(text: &str) -> Option<Self> {
                $name::from_token(text)
            }
        }
    };
}

pub(crate) use qti_enumeration;
