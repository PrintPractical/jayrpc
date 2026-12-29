use super::{Extension, is_reserved};

/// Which extensions a message may have: `()` for none, one [`Extension`], or a
/// tuple of up to eight.
pub trait AllowedExtensions {
    /// The names that the types claim.
    const NAMES: &'static [&'static str];
}

impl AllowedExtensions for () {
    const NAMES: &'static [&'static str] = &[];
}

impl<E: Extension> AllowedExtensions for E {
    const NAMES: &'static [&'static str] = &[E::NAME];
}

macro_rules! impl_tuples {
    ($(($($extension:ident)+))+) => {$(
        impl<$($extension: Extension),+> AllowedExtensions for ($($extension,)+) {
            const NAMES: &'static [&'static str] = &[$($extension::NAME),+];
        }
    )+};
}

impl_tuples! {
    (A)
    (A B)
    (A B C)
    (A B C D)
    (A B C D E)
    (A B C D E F)
    (A B C D E F G)
    (A B C D E F G H)
}

/// A name of the specification is never allowed, even if a type claims it.
pub(super) fn is_allowed<A: AllowedExtensions>(name: &str) -> bool {
    A::NAMES.contains(&name) && !is_reserved(name)
}
