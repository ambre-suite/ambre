//! A flag: a `bool` that crosses a store, a wire or a public struct, given an
//! `enum` of two named variants (`ai/ambre-rust-style.md`, the `bool` rule).
//!
//! A reader of `Flag::On` sees what the value picks; a reader of `true` does
//! not. The stored bytes and the wire bytes stay those of the `bool`. A field
//! thus moves from `bool` to a flag with no migration and no change to a frame.

/// A flag: an `enum` of two variants that a store or a wire writes as a
/// `bool`. `define_flag!` implements it; the two doors are written once
/// here, so a flag adds no site of its own. Bring the trait into scope to
/// call them.
pub trait Flag: Copy + PartialEq + 'static {
    /// The variant that was `false`.
    const OFF: Self;
    /// The variant that was `true`.
    const ON: Self;

    /// The variant a stored or wire `bool` reads as.
    #[must_use]
    fn from_bool(value: bool) -> Self {
        if value { Self::ON } else { Self::OFF }
    }

    /// The `bool` a store or a wire writes for the variant.
    #[must_use]
    fn as_bool(self) -> bool {
        self == Self::ON
    }
}

/// Defines one two-variant `enum` per item, the variant that was `false`
/// first.
///
/// Each type derives `Debug`, `Clone`, `Copy`, `PartialEq`, `Eq`,
/// `PartialOrd`, `Ord`, `Hash` and `Default`, the first variant. It
/// implements [`Flag`], whose `from_bool` and `as_bool` serve the one store
/// or wire call that needs the `bool`. No `From<bool>`: a `.into()` would hide the literal the flag
/// replaces, so `from_bool` is the one way in. Serde sees a plain `bool`, so
/// JSON reads `false` or `true` and postcard writes one byte. The `enum`
/// takes any visibility, `pub(crate)` and private included.
///
/// The `@sqlx` arm adds `sqlx::Type`, `Encode`, `Decode` and
/// `PgHasArrayType` for Postgres as `BOOLEAN`, so a `Vec` of flags binds as
/// `BOOLEAN[]`. Only a crate that depends on `sqlx` expands it, so no other
/// crate gains the dependency.
#[macro_export]
macro_rules! define_flag {
    ($(
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $(#[$off_meta:meta])* $off:ident,
            $(#[$on_meta:meta])* $on:ident $(,)?
        }
    )+) => {$(
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        $vis enum $name {
            $(#[$off_meta])*
            #[default]
            $off,
            $(#[$on_meta])*
            $on,
        }

        impl $crate::flag::Flag for $name {
            const OFF: Self = Self::$off;
            const ON: Self = Self::$on;
        }

        // Serde through core's own paths, so a crate that expands the macro
        // needs no serde dependency of its own.
        impl $crate::__serde::Serialize for $name {
            fn serialize<S: $crate::__serde::Serializer>(
                &self,
                serializer: S,
            ) -> Result<S::Ok, S::Error> {
                serializer.serialize_bool($crate::flag::Flag::as_bool(*self))
            }
        }

        impl<'de> $crate::__serde::Deserialize<'de> for $name {
            fn deserialize<D: $crate::__serde::Deserializer<'de>>(
                deserializer: D,
            ) -> Result<Self, D::Error> {
                <bool as $crate::__serde::Deserialize<'de>>::deserialize(deserializer)
                    .map(<Self as $crate::flag::Flag>::from_bool)
            }
        }
    )+};
    (@sqlx $($name:ident),+ $(,)?) => {$(
        impl ::sqlx::Type<::sqlx::Postgres> for $name {
            fn type_info() -> ::sqlx::postgres::PgTypeInfo {
                <bool as ::sqlx::Type<::sqlx::Postgres>>::type_info()
            }

            fn compatible(ty: &::sqlx::postgres::PgTypeInfo) -> bool {
                <bool as ::sqlx::Type<::sqlx::Postgres>>::compatible(ty)
            }
        }

        impl<'q> ::sqlx::Encode<'q, ::sqlx::Postgres> for $name {
            fn encode_by_ref(
                &self,
                buf: &mut ::sqlx::postgres::PgArgumentBuffer,
            ) -> ::core::result::Result<::sqlx::encode::IsNull, ::sqlx::error::BoxDynError> {
                <bool as ::sqlx::Encode<'q, ::sqlx::Postgres>>::encode_by_ref(&$crate::flag::Flag::as_bool(*self), buf)
            }
        }

        impl<'r> ::sqlx::Decode<'r, ::sqlx::Postgres> for $name {
            fn decode(
                value: ::sqlx::postgres::PgValueRef<'r>,
            ) -> ::core::result::Result<Self, ::sqlx::error::BoxDynError> {
                <bool as ::sqlx::Decode<'r, ::sqlx::Postgres>>::decode(value).map(<Self as $crate::flag::Flag>::from_bool)
            }
        }

        impl ::sqlx::postgres::PgHasArrayType for $name {
            fn array_type_info() -> ::sqlx::postgres::PgTypeInfo {
                <bool as ::sqlx::postgres::PgHasArrayType>::array_type_info()
            }
        }
    )+};
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "flag_tests.rs"]
mod tests;
