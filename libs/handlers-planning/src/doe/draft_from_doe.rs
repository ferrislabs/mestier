use auth::Identity;
use axum::{Extension, Json, extract::State};
use handlers::{ApiError, AppState, DataEnvelope, Response, resolve_actor};
use mestier_core::{DoeId, DoeSupply, DraftSuppliesFromDoeCommand};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::doe::{DoeDraftFromDoePath, require_doe};

#[derive(Debug, Deserialize, ToSchema)]
pub struct DraftSuppliesFromDoeRequest {
    pub source_doe_id: DoeId,
    pub supply_ids: Vec<Uuid>,
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{organization_id}/does/{doe_id}/supplies/draft-from-doe",
    operation_id = "draftDoeSuppliesFromDoe",
    tag = super::super::TAG,
    params(
        ("organization_id" = mestier_core::OrganizationId, Path, description = "Organization identifier"),
        ("doe_id" = mestier_core::DoeId, Path, description = "DOE that will receive the supplies"),
    ),
    request_body = DraftSuppliesFromDoeRequest,
    responses(
        (status = 200, description = "Copies of the supplies of another DOE, with their photos and datasheets, in the order asked, not saved", body = inline(DataEnvelope<Vec<DoeSupply>>)),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Forbidden"),
        (status = 404, description = "DOE or source DOE not found"),
        (status = 409, description = "No supply given, more than 100, or a supply that is not in the source DOE"),
    ),
    security(("bearer_auth" = []))
)]
pub async fn handler(
    DoeDraftFromDoePath {
        organization_id,
        doe_id,
    }: DoeDraftFromDoePath,
    State(state): State<AppState>,
    Extension(identity): Extension<Identity>,
    Json(payload): Json<DraftSuppliesFromDoeRequest>,
) -> Result<Response<Vec<DoeSupply>>, ApiError> {
    require_doe(&state, &identity, organization_id, doe_id).await?;
    let (_, actor) = resolve_actor(&state, &identity).await?;

    let supplies = state
        .usecase
        .draft_doe_supplies_from_doe(DraftSuppliesFromDoeCommand {
            actor,
            doe_id,
            source_doe_id: payload.source_doe_id,
            supply_ids: payload.supply_ids,
        })
        .await?;

    Ok(Response::OK(supplies))
}
