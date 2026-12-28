//! Which statements can be parsed, derived from the registered templates. Accounts can only be
//! created for these combinations.

use vault_protocol::Bank;

use crate::{StatementKind, templates};

/// The banks with at least one template, in declaration order.
pub fn supported_banks() -> Vec<Bank> {
    Bank::ALL
        .iter()
        .copied()
        .filter(|&bank| !supported_kinds(bank).is_empty())
        .collect()
}

/// The kinds of statements that can be imported for the bank.
pub fn supported_kinds(bank: Bank) -> Vec<StatementKind> {
    StatementKind::ALL
        .iter()
        .copied()
        .filter(|&kind| is_supported(bank, kind))
        .collect()
}

pub fn is_supported(bank: Bank, kind: StatementKind) -> bool {
    let depots = templates::DEPOTS
        .iter()
        .map(|template| (template.bank, StatementKind::Depot));
    templates::STATEMENTS
        .iter()
        .map(|template| (template.bank, template.kind))
        .chain(depots)
        .any(|supported| supported == (bank, kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_reflects_the_templates() {
        assert_eq!(supported_banks(), [Bank::Dkb, Bank::Ing]);
        assert_eq!(
            supported_kinds(Bank::Dkb),
            [StatementKind::Giro, StatementKind::CreditCard]
        );
        assert_eq!(supported_kinds(Bank::Ing), [StatementKind::Depot]);
        assert!(!is_supported(Bank::Ing, StatementKind::Giro));
    }
}
