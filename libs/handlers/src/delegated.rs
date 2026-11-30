//! What a delegated token may reach.
//!
//! A token carrying `act` was obtained by the MCP gateway on behalf of a
//! user. It only ever needs the routes the MCP server calls, so it gets
//! those and nothing else: no member, role or file route, and no way to
//! change an organization's settings, including the switch that lets MCP in.
//! The list is the boundary even if the gateway or the server misbehaves.

use http::Method;

const DELEGATED_ROUTES: &[(Method, &str)] = &[
    (Method::GET, "/api/v1/users/@me/organizations"),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/projects",
    ),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/projects/{project_id}",
    ),
    (
        Method::POST,
        "/api/v1/organizations/{organization_id}/projects/{project_id}/doe",
    ),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/projects/{project_id}/dafs",
    ),
    (
        Method::PUT,
        "/api/v1/organizations/{organization_id}/projects/{project_id}/daf-dossier",
    ),
    (
        Method::POST,
        "/api/v1/organizations/{organization_id}/projects/{project_id}/dafs",
    ),
    (
        Method::POST,
        "/api/v1/organizations/{organization_id}/projects/{project_id}/dafs/copy",
    ),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/projects/{project_id}/dafs/pdf",
    ),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/dafs/{daf_id}",
    ),
    (
        Method::PUT,
        "/api/v1/organizations/{organization_id}/dafs/{daf_id}",
    ),
    (
        Method::POST,
        "/api/v1/organizations/{organization_id}/dafs/{daf_id}/photo/place",
    ),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/dafs/{daf_id}/pdf",
    ),
    (Method::GET, "/api/v1/organizations/{organization_id}/does"),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/does/{doe_id}",
    ),
    (
        Method::PUT,
        "/api/v1/organizations/{organization_id}/does/{doe_id}",
    ),
    (
        Method::POST,
        "/api/v1/organizations/{organization_id}/does/{doe_id}/supplies/draft",
    ),
    (
        Method::POST,
        "/api/v1/organizations/{organization_id}/does/{doe_id}/supplies/draft-from-doe",
    ),
    (
        Method::POST,
        "/api/v1/organizations/{organization_id}/does/{doe_id}/supplies/draft-from-dafs",
    ),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/does/{doe_id}/pdf",
    ),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/doe-models",
    ),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/products",
    ),
    (Method::GET, "/api/v1/products/{product_id}"),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/quotes",
    ),
    (Method::GET, "/api/v1/quotes/{quote_id}"),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/invoices",
    ),
    (Method::GET, "/api/v1/invoices/{invoice_id}"),
    (Method::POST, "/api/v1/files"),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/photo-library/photos",
    ),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/photo-library/photos/{photo_id}",
    ),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/photo-library/photos/{photo_id}/thumbnail",
    ),
    (
        Method::PATCH,
        "/api/v1/organizations/{organization_id}/photo-library/photos/{photo_id}",
    ),
    (
        Method::POST,
        "/api/v1/organizations/{organization_id}/does/{doe_id}/photos/place",
    ),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/knowledge/articles",
    ),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/knowledge/articles/{article_id}",
    ),
    (
        Method::POST,
        "/api/v1/organizations/{organization_id}/knowledge/notes",
    ),
    (
        Method::PATCH,
        "/api/v1/organizations/{organization_id}/knowledge/articles/{article_id}",
    ),
    (
        Method::POST,
        "/api/v1/organizations/{organization_id}/knowledge/articles/{article_id}/links",
    ),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/knowledge/folders",
    ),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/knowledge/folders/{folder_id}",
    ),
    (
        Method::POST,
        "/api/v1/organizations/{organization_id}/knowledge/folders",
    ),
    (
        Method::POST,
        "/api/v1/organizations/{organization_id}/knowledge/articles/move",
    ),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/maintenance/recap",
    ),
    (
        Method::GET,
        "/api/v1/organizations/{organization_id}/maintenance/contracts/{contract_id}",
    ),
    (
        Method::POST,
        "/api/v1/organizations/{organization_id}/maintenance/contracts",
    ),
];

/// Whether a delegated token may call `method` on the route template
/// `matched_path` (axum's `MatchedPath`, not the concrete URL).
pub fn delegated_route_allowed(method: &Method, matched_path: &str) -> bool {
    DELEGATED_ROUTES
        .iter()
        .any(|(allowed_method, template)| allowed_method == method && *template == matched_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAINTENANCE_PREFIX: &str = "/api/v1/organizations/{organization_id}/maintenance";

    #[test]
    fn the_routes_the_mcp_server_calls_are_open() {
        assert!(delegated_route_allowed(
            &Method::GET,
            "/api/v1/organizations/{organization_id}/does"
        ));
        assert!(delegated_route_allowed(&Method::POST, "/api/v1/files"));
        assert!(delegated_route_allowed(
            &Method::PUT,
            "/api/v1/organizations/{organization_id}/does/{doe_id}"
        ));
    }

    #[test]
    fn the_assistant_works_the_daf_but_never_deletes_one() {
        const ORG: &str = "/api/v1/organizations/{organization_id}";
        for (method, path) in [
            (Method::GET, "/projects/{project_id}/dafs"),
            (Method::POST, "/projects/{project_id}/dafs"),
            (Method::POST, "/projects/{project_id}/dafs/copy"),
            (Method::PUT, "/projects/{project_id}/daf-dossier"),
            (Method::GET, "/projects/{project_id}/dafs/pdf"),
            (Method::GET, "/dafs/{daf_id}"),
            (Method::PUT, "/dafs/{daf_id}"),
            (Method::POST, "/dafs/{daf_id}/photo/place"),
            (Method::GET, "/dafs/{daf_id}/pdf"),
        ] {
            assert!(
                delegated_route_allowed(&method, &format!("{ORG}{path}")),
                "{method} {path}"
            );
        }
        assert!(!delegated_route_allowed(
            &Method::DELETE,
            &format!("{ORG}/dafs/{{daf_id}}")
        ));
    }

    #[test]
    fn the_assistant_copies_supplies_from_a_doe_or_from_dafs() {
        for path in ["draft-from-doe", "draft-from-dafs"] {
            assert!(
                delegated_route_allowed(
                    &Method::POST,
                    &format!(
                        "/api/v1/organizations/{{organization_id}}/does/{{doe_id}}/supplies/{path}"
                    )
                ),
                "{path}"
            );
        }
    }

    #[test]
    fn everything_else_is_closed() {
        assert!(!delegated_route_allowed(
            &Method::PATCH,
            "/api/v1/organizations/{organization_id}"
        ));
        assert!(!delegated_route_allowed(
            &Method::DELETE,
            "/api/v1/organizations/{organization_id}/does/{doe_id}"
        ));
        assert!(!delegated_route_allowed(&Method::GET, "/api/v1/files/url"));
        assert!(
            DELEGATED_ROUTES
                .iter()
                .all(|(method, _)| *method != Method::DELETE),
            "no delegated route may delete anything"
        );
    }

    #[test]
    fn maintenance_opens_the_recap_a_contract_read_and_a_contract_creation_only() {
        let mut open: Vec<(String, &str)> = DELEGATED_ROUTES
            .iter()
            .filter(|(_, template)| template.starts_with(MAINTENANCE_PREFIX))
            .map(|(method, template)| (method.to_string(), *template))
            .collect();
        open.sort();

        let mut expected = vec![
            (
                "GET".to_owned(),
                "/api/v1/organizations/{organization_id}/maintenance/contracts/{contract_id}",
            ),
            (
                "GET".to_owned(),
                "/api/v1/organizations/{organization_id}/maintenance/recap",
            ),
            (
                "POST".to_owned(),
                "/api/v1/organizations/{organization_id}/maintenance/contracts",
            ),
        ];
        expected.sort();
        assert_eq!(open, expected);
    }

    #[test]
    fn the_assistant_can_neither_activate_a_contract_nor_validate_a_visit() {
        let closed = [
            (Method::PUT, "/maintenance/contracts/{contract_id}"),
            (Method::PATCH, "/maintenance/contracts/{contract_id}"),
            (Method::DELETE, "/maintenance/contracts/{contract_id}"),
            (Method::POST, "/maintenance/contracts/{contract_id}/archive"),
            (
                Method::POST,
                "/maintenance/contracts/{contract_id}/duplicate",
            ),
            (Method::GET, "/maintenance/contracts"),
            (Method::GET, "/maintenance/grid"),
            (Method::GET, "/maintenance/recap.pdf"),
            (Method::POST, "/maintenance/recap/plan"),
            (Method::POST, "/maintenance/lines/{line_id}/interventions"),
            (Method::GET, "/maintenance/interventions"),
            (
                Method::POST,
                "/maintenance/interventions/{intervention_id}/validate",
            ),
            (
                Method::POST,
                "/maintenance/interventions/{intervention_id}/reject",
            ),
        ];
        for (method, suffix) in closed {
            let path = format!("{MAINTENANCE_PREFIX}{suffix}");
            assert!(!delegated_route_allowed(&method, &path), "{method} {path}");
        }
    }

    #[test]
    fn the_photo_library_opens_reads_one_patch_and_the_placement_only() {
        const LIBRARY: &str = "/api/v1/organizations/{organization_id}/photo-library";
        let mut open: Vec<(String, &str)> = DELEGATED_ROUTES
            .iter()
            .filter(|(_, template)| {
                template.starts_with(LIBRARY) || template.ends_with("/photos/place")
            })
            .map(|(method, template)| (method.to_string(), *template))
            .collect();
        open.sort();

        let mut expected = vec![
            (
                "GET".to_owned(),
                "/api/v1/organizations/{organization_id}/photo-library/photos",
            ),
            (
                "GET".to_owned(),
                "/api/v1/organizations/{organization_id}/photo-library/photos/{photo_id}",
            ),
            (
                "GET".to_owned(),
                "/api/v1/organizations/{organization_id}/photo-library/photos/{photo_id}/thumbnail",
            ),
            (
                "PATCH".to_owned(),
                "/api/v1/organizations/{organization_id}/photo-library/photos/{photo_id}",
            ),
            (
                "POST".to_owned(),
                "/api/v1/organizations/{organization_id}/does/{doe_id}/photos/place",
            ),
        ];
        expected.sort();
        assert_eq!(open, expected);
    }

    #[test]
    fn the_assistant_can_neither_upload_nor_delete_a_library_photo() {
        const PHOTOS: &str = "/api/v1/organizations/{organization_id}/photo-library/photos";
        assert!(!delegated_route_allowed(&Method::POST, PHOTOS));
        assert!(!delegated_route_allowed(
            &Method::DELETE,
            &format!("{PHOTOS}/{{photo_id}}")
        ));
        assert!(!delegated_route_allowed(
            &Method::PUT,
            &format!("{PHOTOS}/{{photo_id}}")
        ));
    }

    #[test]
    fn the_assistant_reads_writes_notes_and_links_but_never_uploads_deletes_or_unlinks_knowledge() {
        const KNOWLEDGE: &str = "/api/v1/organizations/{organization_id}/knowledge";
        let article = format!("{KNOWLEDGE}/articles/{{article_id}}");
        for (method, path) in [
            (Method::GET, format!("{KNOWLEDGE}/articles")),
            (Method::GET, article.clone()),
            (Method::POST, format!("{KNOWLEDGE}/notes")),
            (Method::PATCH, article.clone()),
            (Method::POST, format!("{article}/links")),
            (Method::GET, format!("{KNOWLEDGE}/folders")),
            (Method::GET, format!("{KNOWLEDGE}/folders/{{folder_id}}")),
            (Method::POST, format!("{KNOWLEDGE}/folders")),
            (Method::POST, format!("{KNOWLEDGE}/articles/move")),
        ] {
            assert!(delegated_route_allowed(&method, &path), "{method} {path}");
        }
        for (method, path) in [
            (Method::POST, format!("{KNOWLEDGE}/articles")),
            (Method::DELETE, article.clone()),
            (
                Method::DELETE,
                format!("{article}/links/project/{{resource_id}}"),
            ),
            (Method::GET, format!("{article}/download")),
            (Method::DELETE, format!("{KNOWLEDGE}/folders/{{folder_id}}")),
            (Method::PATCH, format!("{KNOWLEDGE}/folders/{{folder_id}}")),
        ] {
            assert!(!delegated_route_allowed(&method, &path), "{method} {path}");
        }
    }
}
