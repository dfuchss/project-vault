use rusqlite::Row;
use vault_protocol::CategoryKind;

use crate::{StoreError, Vault, column::read_name, vault::new_id};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub id: String,
    pub parent_id: Option<String>,
    pub name: String,
    pub kind: CategoryKind,
    pub icon: Option<String>,
    pub color: Option<String>,
    /// Built in, so the user cannot delete it.
    pub is_system: bool,
    /// Disabled categories are neither offered nor suggested.
    pub enabled: bool,
}

impl Category {
    fn read(row: &Row<'_>) -> Result<Self, StoreError> {
        Ok(Self {
            id: row.get("id")?,
            parent_id: row.get("parentId")?,
            name: row.get("name")?,
            kind: read_name(row, "kind", CategoryKind::from_name)?,
            icon: row.get("icon")?,
            color: row.get("color")?,
            is_system: row.get("isSystem")?,
            enabled: row.get("enabled")?,
        })
    }
}

/// A category to add under a given id.
#[derive(Debug, Clone, Copy)]
pub struct NewCategory<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub kind: CategoryKind,
    pub color: Option<&'a str>,
    pub is_system: bool,
}

impl Vault {
    /// Every category, by name.
    pub fn categories(&self) -> Result<Vec<Category>, StoreError> {
        self.query(
            "SELECT * FROM category ORDER BY name, rowid",
            [],
            Category::read,
        )
    }

    pub fn insert_category(&self, category: &NewCategory<'_>) -> Result<(), StoreError> {
        self.execute(
            "INSERT INTO category(id, name, kind, color, isSystem) VALUES (?, ?, ?, ?, ?)",
            (
                category.id,
                category.name,
                category.kind.name(),
                category.color,
                category.is_system,
            ),
        )?;
        Ok(())
    }

    /// Adds a category of the user and returns its id.
    pub fn add_category(
        &self,
        name: &str,
        kind: CategoryKind,
        color: &str,
    ) -> Result<String, StoreError> {
        let id = new_id();
        self.insert_category(&NewCategory {
            id: &id,
            name,
            kind,
            color: Some(color),
            is_system: false,
        })?;
        Ok(id)
    }

    /// Changes the name and colour of a category.
    pub fn update_category_meta(
        &self,
        id: &str,
        name: &str,
        color: Option<&str>,
    ) -> Result<(), StoreError> {
        self.execute(
            "UPDATE category SET name = ?, color = ? WHERE id = ?",
            (name, color, id),
        )?;
        Ok(())
    }

    /// How many transactions have this category.
    pub fn category_transaction_count(&self, id: &str) -> Result<i64, StoreError> {
        self.query_number("SELECT COUNT(*) FROM txn WHERE categoryId = ?", id)
    }

    pub fn enable_category(&self, id: &str) -> Result<(), StoreError> {
        self.execute("UPDATE category SET enabled = 1 WHERE id = ?", [id])?;
        Ok(())
    }

    /// Disables a category, moves its transactions away and clears suggestions of it.
    ///
    /// Credits move to `income_fallback_id`, everything else to `fallback_id`: older vaults hold
    /// credits in expense categories, and those must not end up as expenses again. A zero amount
    /// has no direction, so it does not count as income. Its rules stay for a later re-enabling.
    pub fn disable_category(
        &self,
        id: &str,
        fallback_id: &str,
        income_fallback_id: &str,
    ) -> Result<(), StoreError> {
        self.in_transaction(|| {
            self.execute(
                "UPDATE txn SET categoryId = ? WHERE categoryId = ? AND amountCents <= 0",
                [fallback_id, id],
            )?;
            self.execute(
                "UPDATE txn SET categoryId = ? WHERE categoryId = ? AND amountCents > 0",
                [income_fallback_id, id],
            )?;
            self.clear_suggestions_of(id)?;
            self.execute("UPDATE category SET enabled = 0 WHERE id = ?", [id])?;
            Ok(())
        })
    }

    /// Deletes a category and its rules, and clears every other reference to it. The caller must
    /// not pass a built-in category.
    pub fn delete_category(&self, id: &str) -> Result<(), StoreError> {
        self.in_transaction(|| {
            self.execute(
                "UPDATE txn SET categoryId = NULL, categorySource = NULL WHERE categoryId = ?",
                [id],
            )?;
            self.clear_suggestions_of(id)?;
            self.delete_rules_by_category(id)?;
            self.execute(
                "UPDATE recurringManual SET categoryId = NULL WHERE categoryId = ?",
                [id],
            )?;
            self.execute(
                "UPDATE category SET parentId = NULL WHERE parentId = ?",
                [id],
            )?;
            self.execute("DELETE FROM category WHERE id = ?", [id])?;
            Ok(())
        })
    }

    fn clear_suggestions_of(&self, category_id: &str) -> Result<(), StoreError> {
        self.execute(
            "UPDATE txn SET suggestedCategoryId = NULL WHERE suggestedCategoryId = ?",
            [category_id],
        )?;
        Ok(())
    }
}
