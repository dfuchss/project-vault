//! The enum that only the vault stores. The others are domain enums of `vault-protocol`.

/// What an import batch created. The names are part of the file format, so they are frozen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BatchKind {
    Transactions,
    /// A snapshot from a Depot statement.
    Depot,
    /// A snapshot repriced with live quotes.
    Live,
}

impl BatchKind {
    const ALL: [Self; 3] = [Self::Transactions, Self::Depot, Self::Live];

    /// The stored name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Transactions => "TRANSACTIONS",
            Self::Depot => "DEPOT",
            Self::Live => "LIVE",
        }
    }

    /// The value with the stored `name`.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}
