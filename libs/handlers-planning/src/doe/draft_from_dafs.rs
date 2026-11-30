use auth::Identity;
use axum::{Extension, Json, extract::State};
use handlers::{ApiError, AppState, DataEnvelope, Response, resolve_actor};
use mestier_core::{DafId, DoeSupply, DraftDoeSuppliesFromDafsCommand};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::doe::{DoeDraftFromDafsPath, require_doe};

#[derive(Debug, Deserialize, ToSchema)]
pub struct DraftSuppliesFromDafsRequest {
    pub daf_ids: Vec<DafId>,
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{organization_id}/does/{doe_id}/supplies/draft-from-dafs",
    operation_id = "draftDoeSuppliesFromDafs",
    tag = super::super::TAG,
    params(
        ("organization_id" = mestier_core::OrganizationId, Path, description = "Organization identifier"),
        ("doe_id" = mestier_core::DoeId, Path, description = "DOE that will receive the supplies"),
    ),
    request_body = DraftSuppliesFromDafsRequest,
    responses(
        (status = 200, description = "One supply per DAF, in the order asked, not saved: designation, price reference as DPGF line, supplier, specs, image as photo, attachments as datasheets", body = inline(DataEnvelope<Vec<DoeSupply>>)),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Forbidden"),
        (status = 404, description = "DOE or DAF not found"),
        (status = 409, description = "No DAF given, or more than 100"),
    ),
    security(("bearer_auth" = []))
)]
pub async fn handler(
    DoeDraftFromDafsPath {
        organization_id,
        doe_id,
    }: DoeDraftFromDafsPath,
    State(state): State<AppState>,
    Extension(identity): Extension<Identity>,
    Json(payload): Json<DraftSuppliesFromDafsRequest>,
) -> Result<Response<Vec<DoeSupply>>, ApiError> {
    require_doe(&state, &identity, organization_id, doe_id).await?;
    let (_, actor) = resolve_actor(&state, &identity).await?;

    let supplies = state
        .usecase
        .draft_doe_supplies_from_dafs(DraftDoeSuppliesFromDafsCommand {
            actor,
            organization_id,
            daf_ids: payload.daf_ids,
        })
        .await?;

    Ok(Response::OK(supplies))
}
