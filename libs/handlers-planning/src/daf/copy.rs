use auth::Identity;
use axum::{Extension, Json, extract::State};
use handlers::{ApiError, AppState, DataEnvelope, Response, resolve_actor};
use mestier_core::CopyDafsCommand;

use crate::{
    daf::{ProjectDafsCopyPath, request::CopyDafsRequest, response::DafResponse},
    require_org_membership,
};

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{organization_id}/projects/{project_id}/dafs/copy",
    operation_id = "copyDafs",
    tag = super::super::TAG,
    params(
        ("organization_id" = mestier_core::OrganizationId, Path, description = "Organization identifier"),
        ("project_id" = mestier_core::ProjectId, Path, description = "Project that receives the copies"),
    ),
    request_body = CopyDafsRequest,
    responses(
        (status = 201, description = "The copies, numbered after the project's last DAF, in the order asked", body = inline(DataEnvelope<Vec<DafResponse>>)),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Forbidden"),
        (status = 404, description = "Project or source DAF not found"),
        (status = 409, description = "No DAF given, or the limit of 200 DAF per project"),
    ),
    security(("bearer_auth" = []))
)]
pub async fn handler(
    ProjectDafsCopyPath {
        organization_id,
        project_id,
    }: ProjectDafsCopyPath,
    State(state): State<AppState>,
    Extension(identity): Extension<Identity>,
    Json(payload): Json<CopyDafsRequest>,
) -> Result<Response<Vec<DafResponse>>, ApiError> {
    require_org_membership(&state, &identity, organization_id).await?;
    let (_, actor) = resolve_actor(&state, &identity).await?;

    let copies = state
        .usecase
        .copy_dafs(CopyDafsCommand {
            actor,
            organization_id,
            project_id,
            daf_ids: payload.daf_ids,
        })
        .await?;

    Ok(Response::Created(
        copies.into_iter().map(DafResponse::from).collect(),
    ))
}
