//! The open vault as every screen sees it: accounts, profiles, categories, the profile filter and
//! the signal that something changed. A screen gets it with `expect_context::<VaultData>()`.

use crate::api;
use crate::state::Shell;
use leptos::prelude::*;
use leptos::task::spawn_local;
use vault_protocol::VaultOverview;

#[derive(Clone, Copy)]
pub(crate) struct VaultData {
    /// None until it has arrived.
    pub overview: RwSignal<Option<VaultOverview>>,
    /// The profile whose accounts are shown; None shows all.
    pub profile: RwSignal<Option<String>>,
    /// Grows with every change to the vault. A screen tracks it to fetch its data again, and
    /// keeps showing the old data until the new has arrived.
    pub version: RwSignal<u32>,
    shell: Shell,
}

impl VaultData {
    /// Provides the data as a context and fetches it.
    pub(crate) fn provide(shell: Shell) -> Self {
        let data = Self {
            overview: RwSignal::new(None),
            profile: RwSignal::new(None),
            version: RwSignal::new(0),
            shell,
        };
        provide_context(data);
        data.fetch_overview();
        data
    }

    /// To be called after every command that changed the vault: updates the overview and tells
    /// the open screen to fetch its data again.
    pub(crate) fn changed(self) {
        self.version.update(|version| *version += 1);
        self.fetch_overview();
    }

    fn fetch_overview(self) {
        let requested = self.version.get_untracked();
        spawn_local(async move {
            let overview = self.shell.report(api::overview().await);
            // The vault may be closed by now, or a newer request on its way.
            if self.version.try_get_untracked() != Some(requested) {
                return;
            }
            if let Some(overview) = overview {
                self.overview.set(Some(overview));
            }
        });
    }

    /// How many transactions of the shown accounts wait in the review inbox.
    pub(crate) fn pending_reviews(self) -> usize {
        self.overview.with(|overview| {
            overview.as_ref().map_or(0, |overview| {
                self.profile
                    .with(|profile| overview.review_count(profile.as_deref()))
            })
        })
    }
}
