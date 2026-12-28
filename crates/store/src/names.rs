//! Enums that only the vault stores. Their names are part of the file format, so they are frozen.
//!
//! `RuleSource` and `Cadence` have counterparts in the classification and analytics crates, which
//! do not know the store; the stored name converts between them.

/// Defines an enum that is stored by its upper-case name.
macro_rules! stored_enum {
    ($(#[$meta:meta])* $enum_name:ident { $($(#[$variant_meta:meta])* $variant:ident = $name:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $enum_name { $($(#[$variant_meta])* $variant),+ }

        impl $enum_name {
            /// The stored name.
            pub const fn name(self) -> &'static str {
                match self { $(Self::$variant => $name),+ }
            }

            /// The value with the stored `name`.
            pub fn from_name(name: &str) -> Option<Self> {
                match name { $($name => Some(Self::$variant),)+ _ => None }
            }
        }
    };
}

stored_enum! {
    /// Where a keyword rule came from.
    RuleSource {
        /// Built in.
        Seed = "SEED",
        /// Learned from a correction, or written by the user.
        User = "USER",
    }
}

stored_enum! {
    /// How the category of a transaction was set.
    CategorySource {
        /// Picked by the user, so no automatic step may change it.
        Manual = "MANUAL",
        UserRule = "USER_RULE",
        SeedRule = "SEED_RULE",
    }
}

stored_enum! {
    /// What an import batch created.
    BatchKind {
        Transactions = "TRANSACTIONS",
        /// A snapshot from a Depot statement.
        Depot = "DEPOT",
        /// A snapshot repriced with live quotes.
        Live = "LIVE",
    }
}

stored_enum! {
    /// How often a series recurs.
    Cadence {
        Monthly = "MONTHLY",
        Quarterly = "QUARTERLY",
        Yearly = "YEARLY",
    }
}
