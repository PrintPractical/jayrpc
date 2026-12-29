/// Gives the enum for any message what its kinds have: the traits of this part,
/// and `From` for each kind. Each variant has the name of the type inside.
macro_rules! impl_any_message {
    ($any:ident { $($kind:ident),+ }) => {
        impl $crate::envelope::RootMessage for $any {
            fn extra(&self) -> &$crate::extension::Extra {
                match self {
                    $($any::$kind(message) => message.extra(),)+
                }
            }

            fn extra_mut(&mut self) -> &mut $crate::extension::Extra {
                match self {
                    $($any::$kind(message) => message.extra_mut(),)+
                }
            }
        }

        impl $crate::envelope::WriteMessage for $any {
            fn check(&self) -> Result<(), $crate::Error> {
                match self {
                    $($any::$kind(message) => message.check(),)+
                }
            }

            fn write_fields<M: serde::ser::SerializeMap>(
                &self,
                map: &mut M,
            ) -> Result<(), M::Error> {
                match self {
                    $($any::$kind(message) => message.write_fields(map),)+
                }
            }
        }

        $(
            impl From<$kind> for $any {
                fn from(message: $kind) -> Self {
                    $any::$kind(message)
                }
            }
        )+
    };
}

pub(crate) use impl_any_message;
