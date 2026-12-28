//! The domain enums. Vaults store most of them by [`name`](AccountType::name), so the names are
//! frozen.

use serde::{Deserialize, Serialize};

/// Defines an enum that is stored and serialised by its upper-case name.
macro_rules! named_enum {
    ($(#[$meta:meta])* $enum_name:ident { $($(#[$variant_meta:meta])* $variant:ident = $name:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum $enum_name { $($(#[$variant_meta])* #[serde(rename = $name)] $variant),+ }

        impl $enum_name {
            /// Every value, in declaration order.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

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

named_enum! {
    /// The kinds of accounts a user can track.
    AccountType {
        /// Girokonto (checking).
        Giro = "GIRO",
        /// Instant-access savings.
        Tagesgeld = "TAGESGELD",
        /// Securities account.
        Depot = "DEPOT",
        /// Credit card.
        Kreditkarte = "KREDITKARTE",
    }
}

named_enum! {
    /// The banks whose statements can be parsed. Together with the [`AccountType`] the bank
    /// decides which import template applies, so it is not free text.
    Bank { Dkb = "DKB", Ing = "ING" }
}

named_enum! {
    /// Top-level nature of a category, used by analytics and forecasting.
    CategoryKind {
        Income = "INCOME",
        Expense = "EXPENSE",
        /// Movements between the user's own accounts (net-zero for analysis).
        Transfer = "TRANSFER",
    }
}

named_enum! {
    /// What kind of statement a file holds.
    StatementKind {
        /// A current or savings account.
        Giro = "GIRO",
        CreditCard = "CREDIT_CARD",
        Depot = "DEPOT",
    }
}

named_enum! {
    /// Where a keyword rule came from.
    RuleSource {
        /// Built in.
        Seed = "SEED",
        /// Learned from a correction, or written by the user.
        User = "USER",
    }
}

named_enum! {
    /// How the category of a transaction was set.
    CategorySource {
        /// Picked by the user, so no automatic step may change it.
        Manual = "MANUAL",
        UserRule = "USER_RULE",
        SeedRule = "SEED_RULE",
    }
}

named_enum! {
    /// How often a series recurs.
    Cadence {
        Monthly = "MONTHLY",
        Quarterly = "QUARTERLY",
        Yearly = "YEARLY",
    }
}

impl Cadence {
    /// The value with the stored `name`; an unknown name counts as monthly.
    pub fn from_stored(name: &str) -> Self {
        Self::from_name(name).unwrap_or(Self::Monthly)
    }

    pub const fn months(self) -> i32 {
        match self {
            Self::Monthly => 1,
            Self::Quarterly => 3,
            Self::Yearly => 12,
        }
    }
}

impl Bank {
    pub const fn display_name(self) -> &'static str {
        self.name()
    }

    /// Resolves a stored or parsed institution text to a bank. Older vaults hold hand-typed
    /// values and statements name their bank in prose, so the match is lenient.
    pub fn from_institution(text: Option<&str>) -> Option<Self> {
        let institution = text?.trim().to_uppercase();
        Self::from_name(&institution).or_else(|| {
            Self::ALL
                .iter()
                .copied()
                .find(|bank| institution.contains(bank.name()))
        })
    }
}

/// Which kinds a transaction of a signed amount may carry: a credit is income or a transfer, a
/// debit an expense or a transfer. The category picker and every classifier tier consult this
/// one rule. A zero amount carries no direction, so nothing is ruled out.
pub fn allowed_kinds_for_amount(amount_cents: i64) -> &'static [CategoryKind] {
    match amount_cents.signum() {
        1 => &[CategoryKind::Income, CategoryKind::Transfer],
        -1 => &[CategoryKind::Expense, CategoryKind::Transfer],
        _ => CategoryKind::ALL,
    }
}

/// Whether a category of `kind` may be assigned to a transaction of `amount_cents`.
pub fn category_allowed_for_amount(amount_cents: i64, kind: CategoryKind) -> bool {
    allowed_kinds_for_amount(amount_cents).contains(&kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn institutions_resolve_leniently() {
        assert_eq!(Bank::from_institution(Some(" dkb ")), Some(Bank::Dkb));
        assert_eq!(Bank::from_institution(Some("ING-DiBa AG")), Some(Bank::Ing));
        assert_eq!(Bank::from_institution(Some("Musterbank")), None);
        assert_eq!(Bank::from_institution(Some("  ")), None);
        assert_eq!(Bank::from_institution(None), None);
    }

    #[test]
    fn the_sign_limits_the_kinds() {
        assert!(!category_allowed_for_amount(1, CategoryKind::Expense));
        assert!(category_allowed_for_amount(1, CategoryKind::Transfer));
        assert!(!category_allowed_for_amount(-1, CategoryKind::Income));
        assert_eq!(allowed_kinds_for_amount(0), CategoryKind::ALL);
    }

    #[test]
    fn names_round_trip() {
        for kind in AccountType::ALL {
            assert_eq!(AccountType::from_name(kind.name()), Some(*kind));
        }
    }
}
