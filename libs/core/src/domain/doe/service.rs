use chrono::Utc;
use common::{CoreError, generate_uuid_v7};
use uuid::Uuid;

use crate::{
    Customer, DoeSummary, Organization, OrganizationId, Project, ProjectId,
    domain::{
        customer::ports::CustomerRepository,
        customer_context::ports::CustomerContextRepository,
        doe::{
            Doe, DoeFile, DoeId, DoeParty, DoeSection, DoeSectionContent, DoeSupply, PartyRole,
            PhotosPerPage, Revision, SupplierSnapshot,
            commands::{
                CreateDoeCommand, DraftSuppliesFromDoeCommand, DraftSupplyFromProductCommand,
                UpdateDoeCommand,
            },
            ports::DoeRepository,
            render::DoeDocument,
        },
        doe_model::{
            DoeModel, DoeModelSection, DoeModelSectionKind,
            ports::{DoeModelRepository, DoeSettingsRepository},
            service::inherited_style,
        },
        organization::ports::OrganizationRepository,
        product::ports::ProductRepository,
        project::ports::ProjectRepository,
        supplier_invoice::ports::SupplierRepository,
    },
};

pub const MAX_SECTIONS: usize = 30;

/// Distinct stored files one DOE may reference. A generous ceiling for a
/// real job (the reference DOE has about 40), and what bounds the PDF
/// route: every one of them is downloaded and laid out on each export.
pub const MAX_FILES: usize = 300;

pub const MAX_DRAFTED_SUPPLIES: usize = 100;

pub fn check_draft_batch(count: usize) -> Result<(), CoreError> {
    if count == 0 || count > MAX_DRAFTED_SUPPLIES {
        return Err(CoreError::Conflict(format!(
            "give 1 to {MAX_DRAFTED_SUPPLIES} items to copy"
        )));
    }
    Ok(())
}

fn find_supply(doe: &Doe, id: Uuid) -> Option<&DoeSupply> {
    doe.sections
        .iter()
        .filter_map(|section| match &section.content {
            DoeSectionContent::Supplies { supplies, .. } => Some(supplies),
            _ => None,
        })
        .flatten()
        .find(|supply| supply.id == id)
}

fn distinct_file_keys(doe: &Doe) -> usize {
    let mut keys = std::collections::HashSet::new();
    keys.extend(doe.cover_photo_key.as_deref());
    keys.extend(
        doe.parties
            .iter()
            .filter_map(|party| party.logo_key.as_deref()),
    );
    for section in &doe.sections {
        match &section.content {
            DoeSectionContent::Supplies { supplies, .. } => {
                for supply in supplies {
                    keys.extend(supply.photos.iter().map(|photo| photo.key.as_str()));
                    keys.extend(supply.datasheet_keys.iter().map(String::as_str));
                }
            }
            DoeSectionContent::Photos { photos, .. } => {
                keys.extend(photos.iter().map(|photo| photo.key.as_str()));
            }
            DoeSectionContent::Plans { plans, .. } => {
                keys.extend(plans.iter().map(|plan| plan.key.as_str()));
            }
            DoeSectionContent::BlankPages { .. } => {}
        }
    }
    keys.len()
}

fn blank_to_none(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

fn required(value: &str, what: &str) -> Result<String, CoreError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(CoreError::Conflict(format!("{what} cannot be blank")));
    }
    Ok(trimmed.to_owned())
}

fn clean_file(file: DoeFile) -> DoeFile {
    DoeFile {
        key: file.key,
        caption: blank_to_none(file.caption),
    }
}

fn clean_supply(supply: DoeSupply) -> Result<DoeSupply, CoreError> {
    Ok(DoeSupply {
        id: supply.id,
        source_product_id: supply.source_product_id,
        title: blank_to_none(supply.title),
        designation: required(&supply.designation, "a supply designation")?,
        dpgf_ref: blank_to_none(supply.dpgf_ref),
        destination: blank_to_none(supply.destination),
        supplier: match supply.supplier {
            Some(supplier) => Some(SupplierSnapshot {
                name: required(&supplier.name, "a supplier name")?,
                address: blank_to_none(supplier.address),
                phone: blank_to_none(supplier.phone),
                email: blank_to_none(supplier.email),
            }),
            None => None,
        },
        maker: blank_to_none(supply.maker),
        specs: blank_to_none(supply.specs),
        photos: supply.photos.into_iter().map(clean_file).collect(),
        photo_columns: supply.photo_columns,
        datasheet_keys: supply.datasheet_keys,
    })
}

fn clean_content(content: DoeSectionContent) -> Result<DoeSectionContent, CoreError> {
    Ok(match content {
        DoeSectionContent::Supplies {
            maker_label,
            supplies,
        } => DoeSectionContent::Supplies {
            maker_label,
            supplies: supplies
                .into_iter()
                .map(clean_supply)
                .collect::<Result<_, _>>()?,
        },
        DoeSectionContent::Photos { per_page, photos } => DoeSectionContent::Photos {
            per_page,
            photos: photos.into_iter().map(clean_file).collect(),
        },
        DoeSectionContent::Plans { plans, listed } => DoeSectionContent::Plans {
            plans: plans.into_iter().map(clean_file).collect(),
            listed: listed
                .into_iter()
                .filter_map(|name| blank_to_none(Some(name)))
                .collect(),
        },
        blank @ DoeSectionContent::BlankPages { .. } => blank,
    })
}

fn clean_section(section: DoeSection) -> Result<DoeSection, CoreError> {
    Ok(DoeSection {
        id: section.id,
        title: required(&section.title, "a section title")?,
        enabled: section.enabled,
        content: clean_content(section.content)?,
    })
}

fn clean_party(party: DoeParty) -> Result<DoeParty, CoreError> {
    Ok(DoeParty {
        role: party.role,
        name: required(&party.name, "a party name")?,
        address: blank_to_none(party.address),
        phone: blank_to_none(party.phone),
        email: blank_to_none(party.email),
        logo_key: blank_to_none(party.logo_key),
        contact_name: blank_to_none(party.contact_name),
        contact_role: blank_to_none(party.contact_role),
        contact_email: blank_to_none(party.contact_email),
        contact_phone: blank_to_none(party.contact_phone),
    })
}

fn section_from_model(section: &DoeModelSection) -> DoeSection {
    let content = match &section.kind {
        DoeModelSectionKind::Supplies { maker_label } => DoeSectionContent::Supplies {
            maker_label: *maker_label,
            supplies: Vec::new(),
        },
        DoeModelSectionKind::Photos { per_page } => DoeSectionContent::Photos {
            per_page: *per_page,
            photos: Vec::new(),
        },
        DoeModelSectionKind::Plans => DoeSectionContent::Plans {
            plans: Vec::new(),
            listed: Vec::new(),
        },
        DoeModelSectionKind::BlankPages { count } => {
            DoeSectionContent::BlankPages { count: *count }
        }
    };
    DoeSection {
        id: generate_uuid_v7(),
        title: section.title.clone(),
        enabled: section.enabled,
        content,
    }
}

fn join_lines(lines: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    let joined = lines
        .into_iter()
        .filter_map(blank_to_none)
        .collect::<Vec<_>>()
        .join("\n");
    (!joined.is_empty()).then_some(joined)
}

fn contractor_party(organization: &Organization) -> DoeParty {
    let locality = join_lines([
        organization.address_postal_code.clone(),
        organization.address_city.clone(),
    ])
    .map(|text| text.replace('\n', " "));
    DoeParty {
        role: PartyRole::Contractor,
        name: organization.name.clone(),
        address: join_lines([
            organization.address_line1.clone(),
            organization.address_line2.clone(),
            locality,
        ]),
        phone: blank_to_none(organization.contact_phone.clone()),
        email: blank_to_none(organization.contact_email.clone()),
        logo_key: None,
        contact_name: None,
        contact_role: None,
        contact_email: None,
        contact_phone: None,
    }
}

fn owner_party(customer: &Customer, address: Option<String>) -> DoeParty {
    DoeParty {
        role: PartyRole::ProjectOwner,
        name: customer.name.clone(),
        address,
        phone: blank_to_none(customer.phone.clone()),
        email: blank_to_none(customer.email.clone()),
        logo_key: None,
        contact_name: None,
        contact_role: None,
        contact_email: None,
        contact_phone: None,
    }
}

pub struct DoeService<DR>
where
    DR: DoeRepository,
{
    doe_repository: DR,
}

impl<DR> DoeService<DR>
where
    DR: DoeRepository,
{
    pub fn new(doe_repository: DR) -> Self {
        Self { doe_repository }
    }

    pub async fn get_doe(&mut self, id: DoeId) -> Result<Doe, CoreError> {
        self.doe_repository
            .find_by_id(id)
            .await?
            .ok_or(CoreError::NotFound)
    }

    pub async fn list(
        &mut self,
        organization_id: OrganizationId,
        limit: u64,
        offset: u64,
    ) -> Result<(Vec<DoeSummary>, u64), CoreError> {
        self.doe_repository
            .list_by_organization(organization_id, limit, offset)
            .await
    }

    pub async fn get_project_doe(&mut self, project_id: ProjectId) -> Result<Doe, CoreError> {
        self.doe_repository
            .find_by_project(project_id)
            .await?
            .ok_or(CoreError::NotFound)
    }

    pub async fn create_from_model<MR, PR, CR, CCR, OR>(
        &mut self,
        command: CreateDoeCommand,
        models: &mut MR,
        projects: &mut PR,
        customers: &mut CR,
        contexts: &mut CCR,
        organizations: &mut OR,
    ) -> Result<Doe, CoreError>
    where
        MR: DoeModelRepository,
        PR: ProjectRepository,
        CR: CustomerRepository,
        CCR: CustomerContextRepository,
        OR: OrganizationRepository,
    {
        let project: Project = projects
            .find_by_id(command.project_id)
            .await?
            .filter(|project| project.organization_id == command.organization_id)
            .ok_or(CoreError::NotFound)?;

        let model: DoeModel = models
            .find_by_id(command.model_id)
            .await?
            .filter(|model| model.organization_id == command.organization_id)
            .ok_or(CoreError::NotFound)?;
        if model.is_archived() {
            return Err(CoreError::Conflict("the DOE model is archived".to_owned()));
        }

        if self
            .doe_repository
            .find_by_project(project.id)
            .await?
            .is_some()
        {
            return Err(CoreError::Conflict(
                "the project already has a DOE".to_owned(),
            ));
        }

        let organization = organizations
            .find_by_id(command.organization_id)
            .await?
            .ok_or(CoreError::NotFound)?;
        let mut parties = vec![contractor_party(&organization)];
        if let Some(customer_id) = project.customer_id
            && let Some(customer) = customers
                .find_by_id(customer_id)
                .await?
                .filter(|customer| customer.organization_id == command.organization_id)
        {
            let address = match project.customer_context_id {
                Some(context_id) => contexts
                    .find_by_id(context_id)
                    .await?
                    .filter(|context| context.customer_id == customer.id)
                    .and_then(|context| context.address_line),
                None => None,
            };
            parties.push(owner_party(&customer, blank_to_none(address)));
        }

        let now = Utc::now();
        let doe = Doe {
            id: DoeId(generate_uuid_v7()),
            organization_id: command.organization_id,
            project_id: project.id,
            model_id: Some(model.id),
            title: project.name.clone(),
            place: None,
            lot: None,
            issued_on: now.date_naive(),
            author: None,
            revision: Revision::try_from("A".to_owned())?,
            cover_photo_key: None,
            parties,
            sections: model.sections.iter().map(section_from_model).collect(),
            created_at: now,
            updated_at: now,
        };

        self.doe_repository.insert(&doe).await
    }

    pub async fn replace(&mut self, command: UpdateDoeCommand) -> Result<Doe, CoreError> {
        let existing = self.get_doe(command.id).await?;

        if command
            .expected_updated_at
            .is_some_and(|expected| expected != existing.updated_at)
        {
            return Err(CoreError::Conflict(
                "le DOE a été modifié entre-temps, relis-le avant de l'enregistrer".to_owned(),
            ));
        }

        if command.sections.len() > MAX_SECTIONS {
            return Err(CoreError::Conflict(format!(
                "a DOE holds at most {MAX_SECTIONS} sections"
            )));
        }

        let doe = Doe {
            title: required(&command.title, "the DOE title")?,
            place: blank_to_none(command.place),
            lot: blank_to_none(command.lot),
            issued_on: command.issued_on,
            author: blank_to_none(command.author),
            revision: command.revision,
            cover_photo_key: blank_to_none(command.cover_photo_key),
            parties: command
                .parties
                .into_iter()
                .map(clean_party)
                .collect::<Result<_, _>>()?,
            sections: command
                .sections
                .into_iter()
                .map(clean_section)
                .collect::<Result<_, _>>()?,
            updated_at: Utc::now(),
            ..existing
        };

        if distinct_file_keys(&doe) > MAX_FILES {
            return Err(CoreError::Conflict(format!(
                "a DOE references at most {MAX_FILES} files"
            )));
        }

        self.doe_repository.update(&doe).await
    }

    /// Removes the DOE for good. The files it references stay in storage.
    pub async fn delete(&mut self, id: DoeId) -> Result<(), CoreError> {
        self.doe_repository.delete(id).await
    }

    pub async fn draft_supply_from_product<PR, SR>(
        &mut self,
        command: DraftSupplyFromProductCommand,
        products: &mut PR,
        suppliers: &mut SR,
    ) -> Result<DoeSupply, CoreError>
    where
        PR: ProductRepository,
        SR: SupplierRepository,
    {
        let doe = self.get_doe(command.doe_id).await?;

        let product = products
            .find_by_id(command.product_id)
            .await?
            .filter(|product| {
                product.organization_id == doe.organization_id && product.deleted_at.is_none()
            })
            .ok_or(CoreError::NotFound)?;

        let supplier = match product.supplier_id {
            Some(supplier_id) => suppliers
                .find_by_id(supplier_id)
                .await?
                .filter(|supplier| supplier.organization_id == doe.organization_id),
            None => None,
        };

        Ok(DoeSupply {
            id: generate_uuid_v7(),
            source_product_id: Some(product.id),
            title: None,
            designation: product.name,
            dpgf_ref: None,
            destination: None,
            supplier: supplier.map(|supplier| SupplierSnapshot {
                name: supplier.name,
                address: supplier.address,
                phone: supplier.phone,
                email: supplier.email,
            }),
            maker: product.manufacturer,
            specs: product.technical_specs,
            photos: product
                .photo_keys
                .into_iter()
                .map(|key| DoeFile { key, caption: None })
                .collect(),
            photo_columns: Default::default(),
            datasheet_keys: product.datasheet_keys,
        })
    }

    pub async fn draft_supplies_from_doe(
        &mut self,
        command: DraftSuppliesFromDoeCommand,
    ) -> Result<Vec<DoeSupply>, CoreError> {
        check_draft_batch(command.supply_ids.len())?;
        let target = self.get_doe(command.doe_id).await?;
        let source = self.get_doe(command.source_doe_id).await?;
        if source.organization_id != target.organization_id {
            return Err(CoreError::NotFound);
        }

        command
            .supply_ids
            .iter()
            .map(|id| {
                find_supply(&source, *id)
                    .map(|supply| DoeSupply {
                        id: generate_uuid_v7(),
                        ..supply.clone()
                    })
                    .ok_or_else(|| {
                        CoreError::Conflict(format!("supply {id} is not in the source DOE"))
                    })
            })
            .collect()
    }

    /// The DOE as it will be printed, in its project's style if it has one,
    /// else its model's, else the organization's, else the default.
    pub async fn document<MR, SR>(
        &mut self,
        id: DoeId,
        models: &mut MR,
        settings: &mut SR,
    ) -> Result<DoeDocument, CoreError>
    where
        MR: DoeModelRepository,
        SR: DoeSettingsRepository,
    {
        let doe = self.get_doe(id).await?;
        let style = match settings
            .find_project_style(doe.organization_id, doe.project_id)
            .await?
        {
            Some(style) => style,
            None => inherited_style(models, settings, doe.organization_id, doe.model_id).await?,
        };
        Ok(DoeDocument::from_doe(&doe, &style))
    }
}

pub const PHOTOS_SECTION_TITLE: &str = "Photos générales du chantier";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileTarget<'a> {
    Section {
        id: Option<Uuid>,
        title: Option<&'a str>,
    },
    Supply {
        id: Uuid,
    },
    Cover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementRefusal {
    SectionNotFound,
    SectionAmbiguous,
    SectionLimit,
    SupplyNotFound,
    FileLimit,
}

impl std::fmt::Display for PlacementRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SectionNotFound => f.write_str("photo section not found"),
            Self::SectionAmbiguous => {
                f.write_str("several photo sections: name one by section_id or section_title")
            }
            Self::SectionLimit => write!(f, "a DOE holds at most {MAX_SECTIONS} sections"),
            Self::SupplyNotFound => f.write_str("supply not found"),
            Self::FileLimit => write!(f, "a DOE references at most {MAX_FILES} files"),
        }
    }
}

pub fn place_file(
    doe: &Doe,
    target: FileTarget<'_>,
    key: String,
    caption: Option<String>,
) -> Result<Doe, PlacementRefusal> {
    let mut placed = doe.clone();
    let file = clean_file(DoeFile { key, caption });

    match target {
        FileTarget::Cover => placed.cover_photo_key = Some(file.key),
        FileTarget::Supply { id } => {
            let supply = placed
                .sections
                .iter_mut()
                .find_map(|section| match &mut section.content {
                    DoeSectionContent::Supplies { supplies, .. } => {
                        supplies.iter_mut().find(|supply| supply.id == id)
                    }
                    _ => None,
                })
                .ok_or(PlacementRefusal::SupplyNotFound)?;
            supply.photos.push(file);
        }
        FileTarget::Section { id, title } => {
            let index = photos_section_index(&mut placed, id, title)?;
            if let DoeSectionContent::Photos { photos, .. } = &mut placed.sections[index].content {
                photos.push(file);
            }
        }
    }

    if distinct_file_keys(&placed) > MAX_FILES {
        return Err(PlacementRefusal::FileLimit);
    }
    Ok(placed)
}

fn photos_section_index(
    doe: &mut Doe,
    id: Option<Uuid>,
    title: Option<&str>,
) -> Result<usize, PlacementRefusal> {
    let photo_sections: Vec<usize> = doe
        .sections
        .iter()
        .enumerate()
        .filter(|(_, section)| matches!(section.content, DoeSectionContent::Photos { .. }))
        .map(|(index, _)| index)
        .collect();

    if let Some(id) = id {
        return photo_sections
            .into_iter()
            .find(|index| doe.sections[*index].id == id)
            .ok_or(PlacementRefusal::SectionNotFound);
    }

    let wanted = title.map(str::trim).filter(|title| !title.is_empty());
    if photo_sections.is_empty() {
        if doe.sections.len() >= MAX_SECTIONS {
            return Err(PlacementRefusal::SectionLimit);
        }
        doe.sections.push(DoeSection {
            id: generate_uuid_v7(),
            title: wanted.unwrap_or(PHOTOS_SECTION_TITLE).to_owned(),
            enabled: true,
            content: DoeSectionContent::Photos {
                per_page: PhotosPerPage::Two,
                photos: Vec::new(),
            },
        });
        return Ok(doe.sections.len() - 1);
    }

    let candidates: Vec<usize> = match wanted {
        Some(wanted) => photo_sections
            .into_iter()
            .filter(|index| {
                doe.sections[*index].title.trim().to_lowercase() == wanted.to_lowercase()
            })
            .collect(),
        None => {
            let enabled: Vec<usize> = photo_sections
                .iter()
                .copied()
                .filter(|index| doe.sections[*index].enabled)
                .collect();
            if photo_sections.len() == 1 || enabled.is_empty() {
                photo_sections
            } else {
                enabled
            }
        }
    };
    match candidates.as_slice() {
        [] => Err(PlacementRefusal::SectionNotFound),
        [only] => Ok(*only),
        _ => Err(PlacementRefusal::SectionAmbiguous),
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use uuid::Uuid;

    use super::*;
    use crate::{
        CustomerContext, CustomerContextId, CustomerId, DoeModelId, DoeSettings, DoeStyle,
        HexColor, OrganizationId, Product, ProductId, Supplier, SupplierId,
        domain::{
            customer::ports::MockCustomerRepository,
            customer_context::ports::MockCustomerContextRepository,
            doe::{BlankPageCount, MakerLabel, PhotosPerPage, ports::MockDoeRepository},
            doe_model::ports::{MockDoeModelRepository, MockDoeSettingsRepository},
            organization::ports::MockOrganizationRepository,
            product::ports::MockProductRepository,
            project::ports::MockProjectRepository,
            supplier_invoice::ports::MockSupplierRepository,
        },
    };

    fn actor() -> authz::Subject {
        authz::Subject::system()
    }

    fn existing_doe(organization_id: OrganizationId) -> Doe {
        let now = Utc::now();
        Doe {
            id: DoeId(Uuid::new_v4()),
            organization_id,
            project_id: ProjectId(Uuid::new_v4()),
            model_id: None,
            title: "Avenue".to_owned(),
            place: None,
            lot: None,
            issued_on: NaiveDate::from_ymd_opt(2026, 10, 7).unwrap(),
            author: None,
            revision: Revision::try_from("A".to_owned()).unwrap(),
            cover_photo_key: None,
            parties: Vec::new(),
            sections: Vec::new(),
            created_at: now,
            updated_at: now,
        }
    }

    fn doe_repository_returning(doe: Doe) -> MockDoeRepository {
        let mut repository = MockDoeRepository::new();
        repository.expect_find_by_id().returning(move |_| {
            let doe = doe.clone();
            Box::pin(async move { Ok(Some(doe)) })
        });
        repository.expect_update().returning(|doe| {
            let doe = doe.clone();
            Box::pin(async move { Ok(doe) })
        });
        repository
    }

    fn update_command(doe: &Doe) -> UpdateDoeCommand {
        UpdateDoeCommand {
            actor: actor(),
            id: doe.id,
            title: "Avenue du 8 mai".to_owned(),
            place: None,
            lot: None,
            issued_on: doe.issued_on,
            author: None,
            revision: doe.revision.clone(),
            cover_photo_key: None,
            parties: Vec::new(),
            sections: Vec::new(),
            expected_updated_at: None,
        }
    }

    fn supply(designation: &str) -> DoeSupply {
        DoeSupply {
            id: Uuid::new_v4(),
            source_product_id: None,
            title: None,
            designation: designation.to_owned(),
            dpgf_ref: None,
            destination: None,
            supplier: None,
            maker: None,
            specs: None,
            photos: Vec::new(),
            photo_columns: Default::default(),
            datasheet_keys: Vec::new(),
        }
    }

    fn section(title: &str, content: DoeSectionContent) -> DoeSection {
        DoeSection {
            id: Uuid::new_v4(),
            title: title.to_owned(),
            enabled: true,
            content,
        }
    }

    fn supplies_section(title: &str, supplies: Vec<DoeSupply>) -> DoeSection {
        section(
            title,
            DoeSectionContent::Supplies {
                maker_label: MakerLabel::Manufacturer,
                supplies,
            },
        )
    }

    async fn replace_with(command: UpdateDoeCommand, doe: Doe) -> Result<Doe, CoreError> {
        DoeService::new(doe_repository_returning(doe))
            .replace(command)
            .await
    }

    #[tokio::test]
    async fn replace_refuses_a_stale_expected_updated_at() {
        let doe = existing_doe(OrganizationId(Uuid::new_v4()));
        let mut command = update_command(&doe);
        command.expected_updated_at = Some(doe.updated_at - chrono::Duration::seconds(1));

        let err = replace_with(command, doe).await.unwrap_err();

        assert!(matches!(err, CoreError::Conflict(_)));
    }

    #[tokio::test]
    async fn replace_accepts_the_current_expected_updated_at() {
        let doe = existing_doe(OrganizationId(Uuid::new_v4()));
        let mut command = update_command(&doe);
        command.expected_updated_at = Some(doe.updated_at);

        replace_with(command, doe)
            .await
            .expect("current version is accepted");
    }

    #[tokio::test]
    async fn replace_rejects_a_blank_title() {
        let doe = existing_doe(OrganizationId(Uuid::new_v4()));
        let mut command = update_command(&doe);
        command.title = "   ".to_owned();

        let err = replace_with(command, doe).await.unwrap_err();

        assert!(matches!(err, CoreError::Conflict(_)));
    }

    #[tokio::test]
    async fn replace_rejects_more_than_thirty_sections() {
        let doe = existing_doe(OrganizationId(Uuid::new_v4()));
        let mut command = update_command(&doe);
        command.sections = (0..31)
            .map(|index| {
                section(
                    &format!("Thème {index}"),
                    DoeSectionContent::Plans {
                        plans: Vec::new(),
                        listed: Vec::new(),
                    },
                )
            })
            .collect();

        let err = replace_with(command, doe).await.unwrap_err();

        assert!(matches!(err, CoreError::Conflict(_)));
    }

    #[tokio::test]
    async fn replace_rejects_a_blank_section_title() {
        let doe = existing_doe(OrganizationId(Uuid::new_v4()));
        let mut command = update_command(&doe);
        command.sections = vec![supplies_section(" ", vec![])];

        let err = replace_with(command, doe).await.unwrap_err();

        assert!(matches!(err, CoreError::Conflict(_)));
    }

    #[tokio::test]
    async fn replace_rejects_a_blank_designation() {
        let doe = existing_doe(OrganizationId(Uuid::new_v4()));
        let mut command = update_command(&doe);
        command.sections = vec![supplies_section("Végétaux", vec![supply("  ")])];

        let err = replace_with(command, doe).await.unwrap_err();

        assert!(matches!(err, CoreError::Conflict(_)));
    }

    #[tokio::test]
    async fn replace_rejects_a_blank_party_name() {
        let doe = existing_doe(OrganizationId(Uuid::new_v4()));
        let mut command = update_command(&doe);
        command.parties = vec![DoeParty {
            role: PartyRole::ProjectManager,
            name: String::new(),
            address: None,
            phone: None,
            email: None,
            logo_key: None,
            contact_name: None,
            contact_role: None,
            contact_email: None,
            contact_phone: None,
        }];

        let err = replace_with(command, doe).await.unwrap_err();

        assert!(matches!(err, CoreError::Conflict(_)));
    }

    #[tokio::test]
    async fn replace_trims_text_and_keeps_identity() {
        let doe = existing_doe(OrganizationId(Uuid::new_v4()));
        let mut command = update_command(&doe);
        command.title = "  Avenue du 8 mai ".to_owned();
        command.place = Some("   ".to_owned());
        command.author = Some(" Erwan ".to_owned());
        let mut item = supply(" Arbres ");
        item.specs = Some("  ".to_owned());
        command.sections = vec![
            supplies_section("Végétaux", vec![item]),
            section(
                "Photos",
                DoeSectionContent::Photos {
                    per_page: PhotosPerPage::Two,
                    photos: vec![DoeFile {
                        key: "k".to_owned(),
                        caption: Some("  ".to_owned()),
                    }],
                },
            ),
            section(
                "Libre",
                DoeSectionContent::BlankPages {
                    count: BlankPageCount::try_from(2).unwrap(),
                },
            ),
        ];

        let saved = replace_with(command, doe.clone()).await.unwrap();

        assert_eq!(saved.id, doe.id);
        assert_eq!(saved.organization_id, doe.organization_id);
        assert_eq!(saved.project_id, doe.project_id);
        assert_eq!(saved.created_at, doe.created_at);
        assert_eq!(saved.title, "Avenue du 8 mai");
        assert_eq!(saved.place, None);
        assert_eq!(saved.author.as_deref(), Some("Erwan"));
        let DoeSectionContent::Supplies { supplies, .. } = &saved.sections[0].content else {
            panic!("expected supplies");
        };
        assert_eq!(supplies[0].designation, "Arbres");
        assert_eq!(supplies[0].specs, None);
        let DoeSectionContent::Photos { photos, .. } = &saved.sections[1].content else {
            panic!("expected photos");
        };
        assert_eq!(photos[0].caption, None);
    }

    fn product(organization_id: OrganizationId, supplier_id: Option<SupplierId>) -> Product {
        let now = Utc::now();
        Product {
            id: ProductId(Uuid::new_v4()),
            organization_id,
            name: "Banc Garden".to_owned(),
            sku: None,
            unit: "u".to_owned(),
            unit_price_cents: 1000,
            default_vat_rate_bp: None,
            description: None,
            photo_keys: vec!["photo-1".to_owned()],
            supplier_id,
            manufacturer: Some("PLAS ECO".to_owned()),
            technical_specs: Some("Plastique recyclé".to_owned()),
            datasheet_keys: vec!["sheet-1".to_owned(), "sheet-2".to_owned()],
            catalog: Default::default(),
            usage: Default::default(),
            deleted_at: None,
            created_at: now,
            updated_at: now,
        }
    }

    fn supplier(organization_id: OrganizationId) -> Supplier {
        let now = Utc::now();
        Supplier {
            id: SupplierId(Uuid::new_v4()),
            organization_id,
            name: "PLAS ECO".to_owned(),
            registration_number: None,
            vat_number: None,
            address: Some("1 rue du Parc".to_owned()),
            phone: Some("0102030405".to_owned()),
            email: None,
            profile: Default::default(),
            deleted_at: None,
            created_at: now,
            updated_at: now,
        }
    }

    fn products_returning(product: Product) -> MockProductRepository {
        let mut repository = MockProductRepository::new();
        repository.expect_find_by_id().returning(move |_| {
            let product = product.clone();
            Box::pin(async move { Ok(Some(product)) })
        });
        repository
    }

    fn suppliers_returning(supplier: Supplier) -> MockSupplierRepository {
        let mut repository = MockSupplierRepository::new();
        repository.expect_find_by_id().returning(move |_| {
            let supplier = supplier.clone();
            Box::pin(async move { Ok(Some(supplier)) })
        });
        repository
    }

    #[tokio::test]
    async fn draft_copies_the_technical_sheet() {
        let organization_id = OrganizationId(Uuid::new_v4());
        let doe = existing_doe(organization_id);
        let supplier = supplier(organization_id);
        let product = product(organization_id, Some(supplier.id));
        let command = DraftSupplyFromProductCommand {
            actor: actor(),
            doe_id: doe.id,
            product_id: product.id,
        };
        let product_id = product.id;
        let mut service = DoeService::new(doe_repository_returning(doe));

        let draft = service
            .draft_supply_from_product(
                command,
                &mut products_returning(product),
                &mut suppliers_returning(supplier),
            )
            .await
            .unwrap();

        assert_eq!(draft.source_product_id, Some(product_id));
        assert_eq!(draft.designation, "Banc Garden");
        assert_eq!(draft.maker.as_deref(), Some("PLAS ECO"));
        assert_eq!(draft.specs.as_deref(), Some("Plastique recyclé"));
        assert_eq!(draft.datasheet_keys, vec!["sheet-1", "sheet-2"]);
        assert_eq!(draft.photos.len(), 1);
        assert_eq!(draft.photos[0].key, "photo-1");
        assert_eq!(draft.photos[0].caption, None);
        assert_eq!(draft.title, None);
        assert_eq!(draft.dpgf_ref, None);
        assert_eq!(draft.destination, None);
        let snapshot = draft.supplier.unwrap();
        assert_eq!(snapshot.name, "PLAS ECO");
        assert_eq!(snapshot.address.as_deref(), Some("1 rue du Parc"));
        assert_eq!(snapshot.phone.as_deref(), Some("0102030405"));
        assert_eq!(snapshot.email, None);
    }

    #[tokio::test]
    async fn draft_without_supplier_has_no_snapshot() {
        let organization_id = OrganizationId(Uuid::new_v4());
        let doe = existing_doe(organization_id);
        let product = product(organization_id, None);
        let command = DraftSupplyFromProductCommand {
            actor: actor(),
            doe_id: doe.id,
            product_id: product.id,
        };
        let mut service = DoeService::new(doe_repository_returning(doe));

        let draft = service
            .draft_supply_from_product(
                command,
                &mut products_returning(product),
                &mut MockSupplierRepository::new(),
            )
            .await
            .unwrap();

        assert_eq!(draft.supplier, None);
    }

    #[tokio::test]
    async fn draft_refuses_a_product_of_another_organization() {
        let doe = existing_doe(OrganizationId(Uuid::new_v4()));
        let product = product(OrganizationId(Uuid::new_v4()), None);
        let command = DraftSupplyFromProductCommand {
            actor: actor(),
            doe_id: doe.id,
            product_id: product.id,
        };
        let mut service = DoeService::new(doe_repository_returning(doe));

        let err = service
            .draft_supply_from_product(
                command,
                &mut products_returning(product),
                &mut MockSupplierRepository::new(),
            )
            .await
            .unwrap_err();

        assert!(matches!(err, CoreError::NotFound));
    }

    #[tokio::test]
    async fn draft_refuses_a_deleted_product() {
        let organization_id = OrganizationId(Uuid::new_v4());
        let doe = existing_doe(organization_id);
        let mut product = product(organization_id, None);
        product.deleted_at = Some(Utc::now());
        let command = DraftSupplyFromProductCommand {
            actor: actor(),
            doe_id: doe.id,
            product_id: product.id,
        };
        let mut service = DoeService::new(doe_repository_returning(doe));

        let err = service
            .draft_supply_from_product(
                command,
                &mut products_returning(product),
                &mut MockSupplierRepository::new(),
            )
            .await
            .unwrap_err();

        assert!(matches!(err, CoreError::NotFound));
    }

    fn styled(primary: &str) -> DoeStyle {
        DoeStyle {
            primary: HexColor::try_from(primary.to_owned()).unwrap(),
            ..DoeStyle::default()
        }
    }

    fn settings_with(style: Option<DoeStyle>) -> MockDoeSettingsRepository {
        settings_with_project(style, None)
    }

    fn settings_with_project(
        style: Option<DoeStyle>,
        project: Option<(OrganizationId, ProjectId, DoeStyle)>,
    ) -> MockDoeSettingsRepository {
        let mut settings = MockDoeSettingsRepository::new();
        settings
            .expect_find_project_style()
            .returning(move |organization_id, project_id| {
                let found = project
                    .clone()
                    .filter(|(org, project, _)| *org == organization_id && *project == project_id)
                    .map(|(_, _, style)| style);
                Box::pin(async move { Ok(found) })
            });
        settings.expect_find().returning(move |organization_id| {
            let found = style.clone().map(|style| DoeSettings {
                organization_id,
                style,
            });
            Box::pin(async move { Ok(found) })
        });
        settings
    }

    fn models_with(model: Option<DoeModel>) -> MockDoeModelRepository {
        let mut models = MockDoeModelRepository::new();
        models.expect_find_by_id().returning(move |_| {
            let model = model.clone();
            Box::pin(async move { Ok(model) })
        });
        models
    }

    async fn document_style(
        doe: Doe,
        model: Option<DoeModel>,
        organization: Option<DoeStyle>,
    ) -> String {
        let id = doe.id;
        let mut service = DoeService::new(doe_repository_returning(doe));
        let document = service
            .document(
                id,
                &mut models_with(model),
                &mut settings_with(organization),
            )
            .await
            .unwrap();
        document.style.primary.as_str().to_owned()
    }

    #[tokio::test]
    async fn document_falls_back_to_default_style() {
        let doe = existing_doe(OrganizationId(Uuid::new_v4()));

        assert_eq!(document_style(doe, None, None).await, "#0f3d36");
    }

    #[tokio::test]
    async fn spec_style_4_model_style_replaces_the_organization_style() {
        let mut fixture = fixture();
        fixture.model.style = Some(styled("#aa0000"));
        let mut doe = existing_doe(fixture.organization_id);
        doe.model_id = Some(fixture.model.id);

        let primary = document_style(doe, Some(fixture.model), Some(styled("#00aa00"))).await;

        assert_eq!(primary, "#aa0000");
    }

    #[tokio::test]
    async fn spec_style_4_model_without_style_or_no_model_uses_the_organization_style() {
        let fixture = fixture();
        let mut from_model = existing_doe(fixture.organization_id);
        from_model.model_id = Some(fixture.model.id);
        let without_model = existing_doe(fixture.organization_id);

        assert_eq!(
            document_style(from_model, Some(fixture.model), Some(styled("#00aa00"))).await,
            "#00aa00"
        );
        assert_eq!(
            document_style(without_model, None, Some(styled("#00aa00"))).await,
            "#00aa00"
        );
    }

    #[tokio::test]
    async fn spec_style_4_a_model_of_another_organization_is_ignored() {
        let mut fixture = fixture();
        fixture.model.style = Some(styled("#aa0000"));
        let mut doe = existing_doe(OrganizationId(Uuid::new_v4()));
        doe.model_id = Some(fixture.model.id);

        assert_eq!(
            document_style(doe, Some(fixture.model), Some(styled("#00aa00"))).await,
            "#00aa00"
        );
    }

    #[tokio::test]
    async fn spec_layout_editor_10_the_project_style_replaces_the_model_and_the_organization() {
        let mut fixture = fixture();
        fixture.model.style = Some(styled("#aa0000"));
        let mut doe = existing_doe(fixture.organization_id);
        doe.model_id = Some(fixture.model.id);
        let project = (doe.organization_id, doe.project_id, styled("#0000aa"));
        let id = doe.id;

        let document = DoeService::new(doe_repository_returning(doe))
            .document(
                id,
                &mut models_with(Some(fixture.model)),
                &mut settings_with_project(Some(styled("#00aa00")), Some(project)),
            )
            .await
            .unwrap();

        assert_eq!(document.style.primary.as_str(), "#0000aa");
    }

    #[tokio::test]
    async fn spec_layout_editor_10_another_project_style_is_not_applied() {
        let fixture = fixture();
        let doe = existing_doe(fixture.organization_id);
        let other = (
            doe.organization_id,
            ProjectId(Uuid::new_v4()),
            styled("#0000aa"),
        );
        let id = doe.id;

        let document = DoeService::new(doe_repository_returning(doe))
            .document(
                id,
                &mut models_with(None),
                &mut settings_with_project(Some(styled("#00aa00")), Some(other)),
            )
            .await
            .unwrap();

        assert_eq!(document.style.primary.as_str(), "#00aa00");
    }

    #[tokio::test]
    async fn spec_style_6_cover_photo_counts_toward_the_file_limit() {
        let doe = existing_doe(OrganizationId(Uuid::new_v4()));
        let mut command = update_command(&doe);
        command.cover_photo_key = Some("cover".to_owned());
        command.sections = vec![DoeSection {
            id: Uuid::new_v4(),
            title: "Photos".to_owned(),
            enabled: true,
            content: DoeSectionContent::Photos {
                per_page: crate::PhotosPerPage::One,
                photos: (0..MAX_FILES)
                    .map(|i| DoeFile {
                        key: format!("p{i}"),
                        caption: None,
                    })
                    .collect(),
            },
        }];
        let mut service = DoeService::new(doe_repository_returning(doe));

        assert!(matches!(
            service.replace(command).await,
            Err(CoreError::Conflict(_))
        ));
    }

    #[tokio::test]
    async fn spec_style_6_cover_photo_is_saved_and_blank_means_none() {
        let doe = existing_doe(OrganizationId(Uuid::new_v4()));
        let mut service = DoeService::new(doe_repository_returning(doe.clone()));

        let mut command = update_command(&doe);
        command.cover_photo_key = Some(" doe/cover ".to_owned());
        let saved = service.replace(command).await.unwrap();
        assert_eq!(saved.cover_photo_key.as_deref(), Some("doe/cover"));

        let mut command = update_command(&doe);
        command.cover_photo_key = Some("  ".to_owned());
        let saved = service.replace(command).await.unwrap();
        assert_eq!(saved.cover_photo_key, None);
    }

    struct Fixture {
        organization_id: OrganizationId,
        project: Project,
        model: DoeModel,
        customer: Customer,
    }

    fn fixture() -> Fixture {
        let now = Utc::now();
        let organization_id = OrganizationId(Uuid::new_v4());
        let customer = Customer {
            id: CustomerId(Uuid::new_v4()),
            organization_id,
            status: crate::CustomerStatus::Client,
            name: "Commune de Lapalisse".to_owned(),
            registration_number: None,
            phone: Some("0400000000".to_owned()),
            email: None,
            profile: crate::CustomerProfile::default(),
            converted_at: None,
            archived_at: None,
            deleted_at: None,
            created_at: now,
            updated_at: now,
        };
        let project = Project {
            id: ProjectId(Uuid::new_v4()),
            organization_id,
            name: "Avenue du 8 mai".to_owned(),
            customer_id: Some(customer.id),
            customer_context_id: Some(CustomerContextId(Uuid::new_v4())),
            quote_id: None,
            archived_at: None,
            created_at: now,
            updated_at: now,
        };
        let model = DoeModel {
            id: DoeModelId(Uuid::new_v4()),
            organization_id,
            name: "Paysagiste".to_owned(),
            description: None,
            style: None,
            sections: vec![
                DoeModelSection {
                    title: "Végétaux".to_owned(),
                    enabled: true,
                    kind: DoeModelSectionKind::Supplies {
                        maker_label: MakerLabel::Nursery,
                    },
                },
                DoeModelSection {
                    title: "Jeux".to_owned(),
                    enabled: false,
                    kind: DoeModelSectionKind::Supplies {
                        maker_label: MakerLabel::Manufacturer,
                    },
                },
                DoeModelSection {
                    title: "Photos".to_owned(),
                    enabled: true,
                    kind: DoeModelSectionKind::Photos {
                        per_page: PhotosPerPage::Four,
                    },
                },
            ],
            archived_at: None,
            created_at: now,
            updated_at: now,
        };
        Fixture {
            organization_id,
            project,
            model,
            customer,
        }
    }

    fn organization(id: OrganizationId) -> Organization {
        let now = Utc::now();
        Organization {
            id,
            name: "Treyve Paysages".to_owned(),
            slug: "treyve".to_owned(),
            owner_id: crate::UserId(Uuid::new_v4()),
            legal_name: None,
            legal_form: None,
            registration_number: None,
            vat_status: None,
            share_capital_cents: None,
            address_line1: Some("3 chemin des Vignes".to_owned()),
            address_line2: None,
            address_postal_code: Some("03120".to_owned()),
            address_city: Some("Lapalisse".to_owned()),
            address_country: None,
            contact_email: Some("contact@treyve.test".to_owned()),
            contact_phone: None,
            insurance_mention: None,
            quote_number_prefix: "DEV".to_owned(),
            invoice_number_prefix: "FAC".to_owned(),
            field_clock_enabled: false,
            vat_on_debits: false,
            mcp_enabled: false,
            deleted_at: None,
            created_at: now,
            updated_at: now,
        }
    }

    struct Mocks {
        models: MockDoeModelRepository,
        projects: MockProjectRepository,
        customers: MockCustomerRepository,
        contexts: MockCustomerContextRepository,
        organizations: MockOrganizationRepository,
    }

    fn mocks(fixture: &Fixture) -> Mocks {
        let model = fixture.model.clone();
        let mut models = MockDoeModelRepository::new();
        models.expect_find_by_id().returning(move |_| {
            let model = model.clone();
            Box::pin(async move { Ok(Some(model)) })
        });
        let project = fixture.project.clone();
        let mut projects = MockProjectRepository::new();
        projects.expect_find_by_id().returning(move |_| {
            let project = project.clone();
            Box::pin(async move { Ok(Some(project)) })
        });
        let customer = fixture.customer.clone();
        let mut customers = MockCustomerRepository::new();
        customers.expect_find_by_id().returning(move |_| {
            let customer = customer.clone();
            Box::pin(async move { Ok(Some(customer)) })
        });
        let customer_id = fixture.customer.id;
        let mut contexts = MockCustomerContextRepository::new();
        contexts.expect_find_by_id().returning(move |id| {
            let now = Utc::now();
            let context = CustomerContext {
                id,
                customer_id,
                label: "Chantier".to_owned(),
                kind: crate::AddressKind::Site,
                address_line: Some("Avenue du 8 mai".to_owned()),
                address_line2: None,
                postal_code: None,
                city: None,
                country: "FR".to_owned(),
                photo_key: None,
                deleted_at: None,
                created_at: now,
                updated_at: now,
            };
            Box::pin(async move { Ok(Some(context)) })
        });
        let organization = organization(fixture.organization_id);
        let mut organizations = MockOrganizationRepository::new();
        organizations.expect_find_by_id().returning(move |_| {
            let organization = organization.clone();
            Box::pin(async move { Ok(Some(organization)) })
        });
        Mocks {
            models,
            projects,
            customers,
            contexts,
            organizations,
        }
    }

    fn create_command(fixture: &Fixture) -> CreateDoeCommand {
        CreateDoeCommand {
            actor: actor(),
            organization_id: fixture.organization_id,
            project_id: fixture.project.id,
            model_id: fixture.model.id,
        }
    }

    #[tokio::test]
    async fn create_builds_sections_and_parties_from_the_project() {
        let fixture = fixture();
        let mut mocks = mocks(&fixture);
        let mut repository = MockDoeRepository::new();
        repository
            .expect_find_by_project()
            .returning(|_| Box::pin(async { Ok(None) }));
        repository.expect_insert().returning(|doe| {
            let doe = doe.clone();
            Box::pin(async move { Ok(doe) })
        });
        let mut service = DoeService::new(repository);

        let doe = service
            .create_from_model(
                create_command(&fixture),
                &mut mocks.models,
                &mut mocks.projects,
                &mut mocks.customers,
                &mut mocks.contexts,
                &mut mocks.organizations,
            )
            .await
            .unwrap();

        assert_eq!(doe.title, "Avenue du 8 mai");
        assert_eq!(doe.revision.as_str(), "A");
        let titles: Vec<(&str, bool)> = doe
            .sections
            .iter()
            .map(|section| (section.title.as_str(), section.enabled))
            .collect();
        assert_eq!(
            titles,
            vec![("Végétaux", true), ("Jeux", false), ("Photos", true)]
        );
        assert!(matches!(
            &doe.sections[1].content,
            DoeSectionContent::Supplies { supplies, .. } if supplies.is_empty()
        ));
        assert_ne!(doe.sections[0].id, doe.sections[1].id);
        assert_eq!(doe.parties.len(), 2);
        assert_eq!(doe.parties[1].role, PartyRole::ProjectOwner);
        assert_eq!(doe.parties[1].name, "Commune de Lapalisse");
        assert_eq!(doe.parties[1].address.as_deref(), Some("Avenue du 8 mai"));
        assert_eq!(doe.parties[1].phone.as_deref(), Some("0400000000"));
        assert_eq!(doe.parties[0].role, PartyRole::Contractor);
        assert_eq!(doe.parties[0].name, "Treyve Paysages");
        assert_eq!(
            doe.parties[0].address.as_deref(),
            Some("3 chemin des Vignes\n03120 Lapalisse")
        );
        assert_eq!(doe.parties[0].email.as_deref(), Some("contact@treyve.test"));
    }

    #[tokio::test]
    async fn create_refuses_when_the_project_has_a_doe() {
        let fixture = fixture();
        let mut mocks = mocks(&fixture);
        let existing = existing_doe(fixture.organization_id);
        let mut repository = MockDoeRepository::new();
        repository.expect_find_by_project().returning(move |_| {
            let existing = existing.clone();
            Box::pin(async move { Ok(Some(existing)) })
        });
        let mut service = DoeService::new(repository);

        let err = service
            .create_from_model(
                create_command(&fixture),
                &mut mocks.models,
                &mut mocks.projects,
                &mut mocks.customers,
                &mut mocks.contexts,
                &mut mocks.organizations,
            )
            .await
            .unwrap_err();

        assert!(matches!(err, CoreError::Conflict(_)));
    }

    #[tokio::test]
    async fn create_refuses_an_archived_model() {
        let mut fixture = fixture();
        fixture.model.archived_at = Some(Utc::now());
        let mut mocks = mocks(&fixture);
        let mut service = DoeService::new(MockDoeRepository::new());

        let err = service
            .create_from_model(
                create_command(&fixture),
                &mut mocks.models,
                &mut mocks.projects,
                &mut mocks.customers,
                &mut mocks.contexts,
                &mut mocks.organizations,
            )
            .await
            .unwrap_err();

        assert!(matches!(err, CoreError::Conflict(_)));
    }

    #[tokio::test]
    async fn create_refuses_a_project_of_another_organization() {
        let mut fixture = fixture();
        fixture.project.organization_id = OrganizationId(Uuid::new_v4());
        let mut mocks = mocks(&fixture);
        let mut service = DoeService::new(MockDoeRepository::new());

        let err = service
            .create_from_model(
                create_command(&fixture),
                &mut mocks.models,
                &mut mocks.projects,
                &mut mocks.customers,
                &mut mocks.contexts,
                &mut mocks.organizations,
            )
            .await
            .unwrap_err();

        assert!(matches!(err, CoreError::NotFound));
    }

    #[tokio::test]
    async fn create_refuses_a_model_of_another_organization() {
        let mut fixture = fixture();
        fixture.model.organization_id = OrganizationId(Uuid::new_v4());
        let mut mocks = mocks(&fixture);
        let mut service = DoeService::new(MockDoeRepository::new());

        let err = service
            .create_from_model(
                create_command(&fixture),
                &mut mocks.models,
                &mut mocks.projects,
                &mut mocks.customers,
                &mut mocks.contexts,
                &mut mocks.organizations,
            )
            .await
            .unwrap_err();

        assert!(matches!(err, CoreError::NotFound));
    }

    #[test]
    fn file_keys_are_counted_once_across_the_whole_doe() {
        let shared = DoeFile {
            key: "photos/massif".to_owned(),
            caption: None,
        };
        let mut doe = existing_doe(OrganizationId(Uuid::new_v4()));
        doe.parties = vec![DoeParty {
            role: crate::PartyRole::Contractor,
            name: "Treyve".to_owned(),
            address: None,
            phone: None,
            email: None,
            logo_key: Some("logos/treyve".to_owned()),
            contact_name: None,
            contact_role: None,
            contact_email: None,
            contact_phone: None,
        }];
        doe.sections = vec![
            DoeSection {
                id: Uuid::new_v4(),
                title: "Photos".to_owned(),
                enabled: true,
                content: DoeSectionContent::Photos {
                    per_page: crate::PhotosPerPage::Two,
                    photos: vec![shared.clone(), shared.clone()],
                },
            },
            DoeSection {
                id: Uuid::new_v4(),
                title: "Plans".to_owned(),
                enabled: false,
                content: DoeSectionContent::Plans {
                    plans: vec![
                        shared,
                        DoeFile {
                            key: "plans/a1".to_owned(),
                            caption: None,
                        },
                    ],
                    listed: Vec::new(),
                },
            },
        ];

        assert_eq!(distinct_file_keys(&doe), 3);
    }
}

#[cfg(test)]
mod placement_tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::{OrganizationId, ProjectId, domain::doe::MakerLabel};

    fn doe_with(sections: Vec<DoeSection>) -> Doe {
        let now = chrono::Utc::now();
        Doe {
            id: DoeId(Uuid::new_v4()),
            organization_id: OrganizationId(Uuid::new_v4()),
            project_id: ProjectId(Uuid::new_v4()),
            model_id: None,
            title: "Avenue".to_owned(),
            place: None,
            lot: None,
            issued_on: NaiveDate::from_ymd_opt(2026, 11, 9).unwrap(),
            author: None,
            revision: Revision::try_from("A".to_owned()).unwrap(),
            cover_photo_key: None,
            parties: Vec::new(),
            sections,
            created_at: now,
            updated_at: now,
        }
    }

    fn photos_section(title: &str, enabled: bool, keys: &[&str]) -> DoeSection {
        DoeSection {
            id: Uuid::new_v4(),
            title: title.to_owned(),
            enabled,
            content: DoeSectionContent::Photos {
                per_page: PhotosPerPage::Two,
                photos: keys
                    .iter()
                    .map(|key| DoeFile {
                        key: (*key).to_owned(),
                        caption: None,
                    })
                    .collect(),
            },
        }
    }

    fn supply_section(supply_id: Uuid) -> DoeSection {
        DoeSection {
            id: Uuid::new_v4(),
            title: "Végétaux".to_owned(),
            enabled: true,
            content: DoeSectionContent::Supplies {
                maker_label: MakerLabel::Nursery,
                supplies: vec![DoeSupply {
                    id: supply_id,
                    source_product_id: None,
                    title: None,
                    designation: "Rosier".to_owned(),
                    dpgf_ref: None,
                    destination: None,
                    supplier: None,
                    maker: None,
                    specs: None,
                    photos: Vec::new(),
                    photo_columns: Default::default(),
                    datasheet_keys: Vec::new(),
                }],
            },
        }
    }

    fn any_section() -> FileTarget<'static> {
        FileTarget::Section {
            id: None,
            title: None,
        }
    }

    fn photos_of(doe: &Doe, index: usize) -> &[DoeFile] {
        match &doe.sections[index].content {
            DoeSectionContent::Photos { photos, .. } => photos,
            other => panic!("not a photos section: {other:?}"),
        }
    }

    #[test]
    fn a_doe_without_photo_section_gets_the_general_one() {
        let doe = doe_with(vec![supply_section(Uuid::new_v4())]);

        let placed = place_file(&doe, any_section(), "doe/a".to_owned(), None).unwrap();

        assert_eq!(placed.sections.len(), 2);
        assert_eq!(placed.sections[1].title, PHOTOS_SECTION_TITLE);
        assert_eq!(photos_of(&placed, 1)[0].key, "doe/a");
        assert_eq!(doe.sections.len(), 1);
    }

    #[test]
    fn the_only_photo_section_is_chosen_without_naming_it() {
        let doe = doe_with(vec![photos_section("Réception", true, &[])]);

        let placed = place_file(
            &doe,
            any_section(),
            "doe/a".to_owned(),
            Some("  Massif  ".to_owned()),
        )
        .unwrap();

        assert_eq!(placed.sections.len(), 1);
        assert_eq!(photos_of(&placed, 0)[0].caption.as_deref(), Some("Massif"));
    }

    #[test]
    fn several_photo_sections_need_a_name_unless_only_one_is_enabled() {
        let doe = doe_with(vec![
            photos_section("Avant", true, &[]),
            photos_section("Après", true, &[]),
        ]);
        assert_eq!(
            place_file(&doe, any_section(), "doe/a".to_owned(), None),
            Err(PlacementRefusal::SectionAmbiguous)
        );

        let doe = doe_with(vec![
            photos_section("Avant", false, &[]),
            photos_section("Après", true, &[]),
        ]);
        let placed = place_file(&doe, any_section(), "doe/a".to_owned(), None).unwrap();
        assert_eq!(photos_of(&placed, 1).len(), 1);
    }

    #[test]
    fn a_section_is_found_by_id_or_by_title() {
        let doe = doe_with(vec![
            photos_section("Avant", true, &[]),
            photos_section("Après", true, &[]),
        ]);
        let second = doe.sections[1].id;

        let by_id = place_file(
            &doe,
            FileTarget::Section {
                id: Some(second),
                title: None,
            },
            "doe/a".to_owned(),
            None,
        )
        .unwrap();
        assert_eq!(photos_of(&by_id, 1).len(), 1);

        let by_title = place_file(
            &doe,
            FileTarget::Section {
                id: None,
                title: Some(" avant "),
            },
            "doe/a".to_owned(),
            None,
        )
        .unwrap();
        assert_eq!(photos_of(&by_title, 0).len(), 1);

        assert_eq!(
            place_file(
                &doe,
                FileTarget::Section {
                    id: Some(Uuid::new_v4()),
                    title: None,
                },
                "doe/a".to_owned(),
                None,
            ),
            Err(PlacementRefusal::SectionNotFound)
        );
        assert_eq!(
            place_file(
                &doe,
                FileTarget::Section {
                    id: None,
                    title: Some("Inconnue"),
                },
                "doe/a".to_owned(),
                None,
            ),
            Err(PlacementRefusal::SectionNotFound)
        );
    }

    #[test]
    fn a_supply_receives_the_photo() {
        let supply_id = Uuid::new_v4();
        let doe = doe_with(vec![supply_section(supply_id)]);

        let placed = place_file(
            &doe,
            FileTarget::Supply { id: supply_id },
            "doe/a".to_owned(),
            None,
        )
        .unwrap();

        match &placed.sections[0].content {
            DoeSectionContent::Supplies { supplies, .. } => {
                assert_eq!(supplies[0].photos[0].key, "doe/a");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            place_file(
                &doe,
                FileTarget::Supply { id: Uuid::new_v4() },
                "doe/a".to_owned(),
                None,
            ),
            Err(PlacementRefusal::SupplyNotFound)
        );
    }

    #[test]
    fn the_cover_replaces_the_previous_one() {
        let mut doe = doe_with(Vec::new());
        doe.cover_photo_key = Some("doe/old".to_owned());

        let placed = place_file(&doe, FileTarget::Cover, "doe/new".to_owned(), None).unwrap();

        assert_eq!(placed.cover_photo_key.as_deref(), Some("doe/new"));
    }

    #[test]
    fn the_file_ceiling_is_enforced() {
        let keys: Vec<String> = (0..MAX_FILES).map(|n| format!("doe/{n}")).collect();
        let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
        let doe = doe_with(vec![photos_section("Photos", true, &refs)]);

        assert_eq!(
            place_file(&doe, any_section(), "doe/extra".to_owned(), None),
            Err(PlacementRefusal::FileLimit)
        );
    }

    #[test]
    fn replacing_the_cover_at_the_ceiling_stays_within_it() {
        let keys: Vec<String> = (0..MAX_FILES - 1).map(|n| format!("doe/{n}")).collect();
        let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
        let mut doe = doe_with(vec![photos_section("Photos", true, &refs)]);
        doe.cover_photo_key = Some("doe/cover".to_owned());

        assert!(place_file(&doe, FileTarget::Cover, "doe/new".to_owned(), None).is_ok());
    }

    #[test]
    fn the_section_ceiling_is_enforced_when_creating_the_general_section() {
        let sections = (0..MAX_SECTIONS)
            .map(|_| supply_section(Uuid::new_v4()))
            .collect();
        let doe = doe_with(sections);

        assert_eq!(
            place_file(&doe, any_section(), "doe/a".to_owned(), None),
            Err(PlacementRefusal::SectionLimit)
        );
    }
}

#[cfg(test)]
mod copy_tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::{
        OrganizationId, ProjectId,
        domain::doe::{MakerLabel, ports::MockDoeRepository},
    };

    fn supply(designation: &str) -> DoeSupply {
        DoeSupply {
            id: Uuid::new_v4(),
            source_product_id: None,
            title: Some("Plantation d'arbres".to_owned()),
            designation: designation.to_owned(),
            dpgf_ref: Some("4.2.1".to_owned()),
            destination: Some("Parvis".to_owned()),
            supplier: Some(SupplierSnapshot {
                name: "Pépinières Soupe".to_owned(),
                address: Some("Châtillon".to_owned()),
                phone: None,
                email: None,
            }),
            maker: Some("Soupe".to_owned()),
            specs: Some("Tige 18/20".to_owned()),
            photos: vec![DoeFile {
                key: "doe/photo".to_owned(),
                caption: Some("Sujet".to_owned()),
            }],
            photo_columns: Default::default(),
            datasheet_keys: vec!["doe/fiche.pdf".to_owned()],
        }
    }

    fn doe(organization_id: OrganizationId, supplies: Vec<DoeSupply>) -> Doe {
        let now = Utc::now();
        Doe {
            id: DoeId(Uuid::new_v4()),
            organization_id,
            project_id: ProjectId(Uuid::new_v4()),
            model_id: None,
            title: "Référence".to_owned(),
            place: None,
            lot: None,
            issued_on: NaiveDate::from_ymd_opt(2026, 11, 30).unwrap(),
            author: None,
            revision: Revision::try_from("A".to_owned()).unwrap(),
            cover_photo_key: None,
            parties: Vec::new(),
            sections: vec![DoeSection {
                id: Uuid::new_v4(),
                title: "Végétaux".to_owned(),
                enabled: true,
                content: DoeSectionContent::Supplies {
                    maker_label: MakerLabel::Nursery,
                    supplies,
                },
            }],
            created_at: now,
            updated_at: now,
        }
    }

    fn repository(does: Vec<Doe>) -> MockDoeRepository {
        let mut repository = MockDoeRepository::new();
        repository.expect_find_by_id().returning(move |id| {
            let found = does.iter().find(|doe| doe.id == id).cloned();
            Box::pin(async move { Ok(found) })
        });
        repository
    }

    fn command(target: &Doe, source: &Doe, supply_ids: Vec<Uuid>) -> DraftSuppliesFromDoeCommand {
        DraftSuppliesFromDoeCommand {
            actor: authz::Subject::system(),
            doe_id: target.id,
            source_doe_id: source.id,
            supply_ids,
        }
    }

    #[tokio::test]
    async fn supplies_are_copied_with_their_files_in_the_asked_order() {
        let organization_id = OrganizationId(Uuid::new_v4());
        let first = supply("Érable");
        let second = supply("Tilleul");
        let source = doe(organization_id, vec![first.clone(), second.clone()]);
        let target = doe(organization_id, Vec::new());
        let command = command(&target, &source, vec![second.id, first.id]);

        let drafts = DoeService::new(repository(vec![source, target]))
            .draft_supplies_from_doe(command)
            .await
            .unwrap();

        assert_eq!(drafts.len(), 2);
        assert_eq!(drafts[0].designation, "Tilleul");
        assert_eq!(drafts[1].designation, "Érable");
        assert_ne!(drafts[1].id, first.id);
        assert_eq!(
            drafts[1],
            DoeSupply {
                id: drafts[1].id,
                ..first
            }
        );
    }

    #[tokio::test]
    async fn a_source_of_another_organization_is_not_found() {
        let source = doe(OrganizationId(Uuid::new_v4()), vec![supply("Érable")]);
        let target = doe(OrganizationId(Uuid::new_v4()), Vec::new());
        let supply_id = match &source.sections[0].content {
            DoeSectionContent::Supplies { supplies, .. } => supplies[0].id,
            other => panic!("not a supplies section: {other:?}"),
        };
        let command = command(&target, &source, vec![supply_id]);

        let error = DoeService::new(repository(vec![source, target]))
            .draft_supplies_from_doe(command)
            .await
            .unwrap_err();

        assert!(matches!(error, CoreError::NotFound));
    }

    #[tokio::test]
    async fn a_supply_missing_from_the_source_is_refused() {
        let organization_id = OrganizationId(Uuid::new_v4());
        let source = doe(organization_id, vec![supply("Érable")]);
        let target = doe(organization_id, Vec::new());
        let command = command(&target, &source, vec![Uuid::new_v4()]);

        let error = DoeService::new(repository(vec![source, target]))
            .draft_supplies_from_doe(command)
            .await
            .unwrap_err();

        assert!(matches!(error, CoreError::Conflict(_)));
    }

    #[tokio::test]
    async fn an_empty_or_oversized_batch_is_refused() {
        let organization_id = OrganizationId(Uuid::new_v4());
        let source = doe(organization_id, Vec::new());
        let target = doe(organization_id, Vec::new());

        for supply_ids in [Vec::new(), vec![Uuid::new_v4(); MAX_DRAFTED_SUPPLIES + 1]] {
            let command = command(&target, &source, supply_ids);
            let error = DoeService::new(repository(vec![source.clone(), target.clone()]))
                .draft_supplies_from_doe(command)
                .await
                .unwrap_err();

            assert!(matches!(error, CoreError::Conflict(_)));
        }
    }
}
