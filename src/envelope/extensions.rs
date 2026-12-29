use crate::extension::Extra;

/// A message with a root object, whose extra fields can be reached whatever
/// its version. `impl_extensions` makes the public methods out of it.
pub trait RootMessage {
    /// The root fields that are not in the specification.
    fn extra(&self) -> &Extra;

    /// The same, to add one.
    fn extra_mut(&mut self) -> &mut Extra;
}

/// Gives a type that is `RootMessage` its methods for extensions.
macro_rules! impl_extensions {
    ($type:ty) => {
        impl $type {
            /// The same message with an [`Extension`](crate::Extension) next to
            /// the fields of the specification.
            ///
            /// It is an error, which names the field, if the message has a
            /// field of that name already, if the name belongs to the
            /// specification, or if the value cannot become JSON.
            pub fn with_extension<E: $crate::Extension>(
                mut self,
                extension: E,
            ) -> Result<Self, $crate::Error> {
                $crate::envelope::RootMessage::extra_mut(&mut self).add(extension)?;
                Ok(self)
            }

            /// Reads an [`Extension`](crate::Extension) as its own type, or
            /// gives `None` if the message does not have it.
            ///
            /// It is an error if the field does not fit the type. Reading the
            /// message does not check that.
            pub fn extension<E: $crate::Extension>(&self) -> Result<Option<E>, $crate::Error> {
                $crate::envelope::RootMessage::extra(self).get()
            }

            /// Checks that the message has only the fields of the
            /// specification. The error names a field that is too much.
            ///
            /// To check this while reading, read a [`Strict`](crate::Strict).
            pub fn deny_extensions(&self) -> Result<(), $crate::Error> {
                self.deny_extensions_except::<()>()
            }

            /// Checks that the message has no extra fields other than the
            /// allowed ones: one [`Extension`](crate::Extension), or a tuple of
            /// up to eight. None of them has to be there.
            pub fn deny_extensions_except<A: $crate::extension::AllowedExtensions>(
                &self,
            ) -> Result<(), $crate::Error> {
                $crate::envelope::RootMessage::extra(self).deny_except::<A>()
            }
        }
    };
}

pub(crate) use impl_extensions;
