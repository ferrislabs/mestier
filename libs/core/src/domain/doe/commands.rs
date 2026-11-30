use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

use crate::{
    DoeId, DoeModelId, OrganizationId, ProductId, ProjectId,
    domain::doe::{DoeParty, DoeSection, Revision},
};

#[derive(Debug, Clone)]
pub struct CreateDoeCommand {
    /// Authenticated actor. Built by the handler from the request `Identity`.
    pub actor: authz::Subject,
    pub organization_id: OrganizationId,
    pub project_id: ProjectId,
    pub model_id: DoeModelId,
}

/// The editor saves the whole document at once.
#[derive(Debug, Clone)]
pub struct UpdateDoeCommand {
    pub actor: authz::Subject,
    pub id: DoeId,
    pub title: String,
    pub place: Option<String>,
    pub lot: Option<String>,
    pub issued_on: NaiveDate,
    pub author: Option<String>,
    pub revision: Revision,
    pub cover_photo_key: Option<String>,
    pub parties: Vec<DoeParty>,
    pub sections: Vec<DoeSection>,
    /// The `updated_at` the caller last read. When given and no longer
    /// current, the replace is refused: someone else saved in between, and
    /// replacing the whole document would silently drop their change.
    pub expected_updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub struct DeleteDoeCommand {
    pub actor: authz::Subject,
    pub id: DoeId,
}

/// Copies a product's technical sheet into a supply the editor can insert.
/// Nothing is persisted.
#[derive(Debug, Clone)]
pub struct DraftSupplyFromProductCommand {
    pub actor: authz::Subject,
    pub doe_id: DoeId,
    pub product_id: ProductId,
}

#[derive(Debug, Clone)]
pub struct DraftSuppliesFromDoeCommand {
    pub actor: authz::Subject,
    pub doe_id: DoeId,
    pub source_doe_id: DoeId,
    pub supply_ids: Vec<Uuid>,
}
