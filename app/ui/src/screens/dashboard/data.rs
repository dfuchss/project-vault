//! Fetching the dashboard.

use crate::api;
use crate::state::Shell;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use leptos::task::spawn_local;
use vault_protocol::{DashboardView, Period};

#[derive(Clone, Copy)]
pub(super) struct DashboardData {
    /// The latest answer, which stays until the next one is there.
    pub view: RwSignal<Option<DashboardView>>,
    /// The period the user chose; None leaves it to the backend: the latest month.
    pub period: RwSignal<Option<Period>>,
    /// Whether the latest request failed, which a toast has reported.
    pub failed: RwSignal<bool>,
    vault: VaultData,
    shell: Shell,
    /// Tells a late answer from the one of the latest request.
    latest: StoredValue<u32>,
}

impl DashboardData {
    /// Fetches now, and again whenever the vault, the profile or the period changes.
    pub(super) fn new(vault: VaultData) -> Self {
        let data = Self {
            view: RwSignal::new(None),
            period: RwSignal::new(None),
            failed: RwSignal::new(false),
            vault,
            shell: expect_context(),
            latest: StoredValue::new(0),
        };
        Effect::new(move |_| {
            vault.version.track();
            data.fetch(vault.profile.get(), data.period.get());
        });
        data
    }

    pub(super) fn retry(self) {
        let profile = self.vault.profile.get_untracked();
        self.fetch(profile, self.period.get_untracked());
    }

    fn fetch(self, profile: Option<String>, period: Option<Period>) {
        let request = self.latest.get_value().wrapping_add(1);
        self.latest.set_value(request);
        self.failed.set(false);
        spawn_local(async move {
            let answer = api::dashboard(profile.as_deref(), period).await;
            // The screen may be gone by now, or a newer request on its way.
            if self.latest.try_get_value() != Some(request) {
                return;
            }
            match self.shell.report(answer) {
                Some(view) => self.view.set(Some(view)),
                None => self.failed.set(true),
            }
        });
    }
}
