//! Settings that travel with the vault. The caller parses the values, so a new setting needs no
//! change of the file format.

use std::collections::BTreeMap;

use crate::{StoreError, Vault};

impl Vault {
    pub fn settings(&self) -> Result<BTreeMap<String, String>, StoreError> {
        let settings = self.query("SELECT key, value FROM vaultSetting", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
        Ok(settings.into_iter().collect())
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.execute(
            "INSERT OR REPLACE INTO vaultSetting(key, value) VALUES (?, ?)",
            [key, value],
        )?;
        Ok(())
    }

    pub fn clear_setting(&self, key: &str) -> Result<(), StoreError> {
        self.execute("DELETE FROM vaultSetting WHERE key = ?", [key])?;
        Ok(())
    }
}
