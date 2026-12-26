//! Each call's name and what it is asked, from the one table, for `Remote` and what is saved to share.

macro_rules! make_arguments {
    ($($(#[$doc:meta])* $kind:ident $name:ident($($argument:ident: $type:ty),*) -> $answer:ty;)*) => {
        $(
            pub(crate) mod $name {
                #[allow(unused_imports, reason = "not every call is asked something of the wire's own types")]
                use roci_wire::*;

                pub(crate) const NAME: &str = stringify!($name);

                #[derive(serde::Serialize, serde::Deserialize)]
                pub(crate) struct Arguments {
                    $(pub(crate) $argument: $type),*
                }
            }
        )*
    };
}

roci_wire::with_calls!(make_arguments);
