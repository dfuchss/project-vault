use rusqlite::Row;

use crate::{
    StoreError, Vault,
    vault::{new_id, now},
};

/// A person of the household.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
    pub created_at: i64,
}

impl Profile {
    fn read(row: &Row<'_>) -> Result<Self, StoreError> {
        Ok(Self {
            id: row.get("id")?,
            name: row.get("name")?,
            color: row.get("color")?,
            created_at: row.get("createdAt")?,
        })
    }
}

/// One owner of an account; a joint account has several.
#[derive(Debug, Clone, PartialEq)]
pub struct AccountOwner {
    pub account_id: String,
    pub profile_id: String,
    pub share: f64,
}

impl Vault {
    /// Every profile, by name.
    pub fn profiles(&self) -> Result<Vec<Profile>, StoreError> {
        self.query(
            "SELECT * FROM profile ORDER BY name, rowid",
            [],
            Profile::read,
        )
    }

    /// Adds a profile and returns its id.
    pub fn add_profile(&self, name: &str, color: Option<&str>) -> Result<String, StoreError> {
        let id = new_id();
        self.execute(
            "INSERT INTO profile(id, name, color, createdAt) VALUES (?, ?, ?, ?)",
            (&id, name, color, now()),
        )?;
        Ok(id)
    }

    pub fn update_profile(
        &self,
        id: &str,
        name: &str,
        color: Option<&str>,
    ) -> Result<(), StoreError> {
        self.execute(
            "UPDATE profile SET name = ?, color = ? WHERE id = ?",
            (name, color, id),
        )?;
        Ok(())
    }

    /// Deletes a profile. Its accounts stay and lose this owner.
    pub fn delete_profile(&self, id: &str) -> Result<(), StoreError> {
        self.in_transaction(|| {
            self.execute("DELETE FROM accountOwner WHERE profileId = ?", [id])?;
            self.execute("DELETE FROM profile WHERE id = ?", [id])?;
            Ok(())
        })
    }

    /// The owners of an account, by name.
    pub fn profiles_for_account(&self, account_id: &str) -> Result<Vec<Profile>, StoreError> {
        self.query(
            "SELECT profile.* FROM profile
             JOIN accountOwner ON profile.id = accountOwner.profileId
             WHERE accountOwner.accountId = ?
             ORDER BY profile.name, profile.rowid",
            [account_id],
            Profile::read,
        )
    }

    /// The owners of an account with their shares, by profile id.
    pub fn account_owners(&self, account_id: &str) -> Result<Vec<AccountOwner>, StoreError> {
        self.query(
            "SELECT * FROM accountOwner WHERE accountId = ? ORDER BY profileId",
            [account_id],
            |row| {
                Ok(AccountOwner {
                    account_id: row.get("accountId")?,
                    profile_id: row.get("profileId")?,
                    share: row.get("share")?,
                })
            },
        )
    }

    /// Replaces the owners of an account; each gets the same share.
    pub fn set_account_owners(
        &self,
        account_id: &str,
        profile_ids: &[&str],
    ) -> Result<(), StoreError> {
        self.in_transaction(|| {
            self.execute("DELETE FROM accountOwner WHERE accountId = ?", [account_id])?;
            for profile_id in profile_ids {
                self.execute(
                    "INSERT OR REPLACE INTO accountOwner(accountId, profileId, share)
                     VALUES (?1, ?2, 1.0 / ?3)",
                    (
                        account_id,
                        profile_id,
                        i64::try_from(profile_ids.len()).unwrap_or(i64::MAX),
                    ),
                )?;
            }
            Ok(())
        })
    }
}
