//! How an account and its owners are shown everywhere.

use crate::components::chip::Dot;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use vault_protocol::{AccountSummary, AccountType, ProfileView};

pub(super) const fn account_icon(account_type: AccountType) -> icondata::Icon {
    match account_type {
        AccountType::Giro => icondata::LuLandmark,
        AccountType::Tagesgeld => icondata::LuPiggyBank,
        AccountType::Depot => icondata::LuChartLine,
        AccountType::Kreditkarte => icondata::LuCreditCard,
    }
}

/// The dot of a profile; one without a colour gets a grey one.
pub(super) fn profile_color(profile: &ProfileView) -> String {
    let color = profile.color.clone();
    color.unwrap_or_else(|| "var(--outline)".to_owned())
}

/// The owners of an account, each with the dot of the profile.
#[component]
pub(super) fn OwnerNames(#[prop(into)] account: Signal<Option<AccountSummary>>) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let owners = Memo::new(move |_| {
        account.with(|account| {
            data.overview.with(|overview| {
                let (Some(account), Some(overview)) = (account, overview) else {
                    return Vec::new();
                };
                let profiles = overview.profiles.iter();
                profiles
                    .filter(|profile| account.owner_ids.contains(&profile.id))
                    .cloned()
                    .collect()
            })
        })
    });
    move || {
        let owners = owners.get().into_iter();
        owners
            .map(|owner| {
                view! {
                    <span class="owner">
                        <Dot color=profile_color(&owner) />
                        <span class="ellipsis">{owner.name}</span>
                    </span>
                }
            })
            .collect_view()
    }
}

/// An IBAN in groups of four, as it is printed; other texts stay as they are.
pub(super) fn iban(text: &str) -> String {
    let characters: Vec<char> = text.chars().collect();
    if !characters.iter().all(char::is_ascii_alphanumeric) {
        return text.to_owned();
    }
    let groups: Vec<String> = characters.chunks(4).map(String::from_iter).collect();
    groups.join(" ")
}

/// A stored quantity in German notation: imports store "12.500", older vaults "12,500" or
/// "1.234,5". Prices with a unit, such as "95,50 EUR", stay as they are.
pub(super) fn german_decimal(text: &str, min_decimals: usize) -> String {
    let trimmed = text.trim();
    let normalized = if trimmed.contains(',') {
        trimmed.replace('.', "").replace(',', ".")
    } else {
        trimmed.to_owned()
    };
    let (whole, decimals) = normalized.split_once('.').unwrap_or((&normalized, ""));
    let digits = whole.strip_prefix('-').unwrap_or(whole);
    let is_number = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if digits.is_empty() || !is_number(digits) || !is_number(decimals) {
        return text.to_owned();
    }
    let mut result = whole[..whole.len() - digits.len()].to_owned();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            result.push('.');
        }
        result.push(digit);
    }
    let decimals = format!("{:0<min_decimals$}", decimals.trim_end_matches('0'));
    if !decimals.is_empty() {
        result.push(',');
        result.push_str(&decimals);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_iban_is_grouped() {
        assert_eq!(
            iban("DE02120300000000202051"),
            "DE02 1203 0000 0000 2020 51"
        );
        assert_eq!(iban("DE02 1203 0000"), "DE02 1203 0000");
    }

    #[test]
    fn stored_decimals_are_shown_in_german_notation() {
        for (text, min_decimals, shown) in [
            ("120", 0, "120"),
            ("2.50000", 0, "2,5"),
            ("2,50000", 0, "2,5"),
            ("12500.0", 0, "12.500"),
            ("1.234,5", 0, "1.234,5"),
            ("177.9", 2, "177,90"),
            ("109.2466", 2, "109,2466"),
            ("95,50 EUR", 2, "95,50 EUR"),
            ("", 0, ""),
        ] {
            assert_eq!(german_decimal(text, min_decimals), shown, "{text}");
        }
    }
}
