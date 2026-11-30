import { useNavigate } from '@tanstack/react-router'
import { useEffect, useMemo, useState } from 'react'
import { useUploadFile } from '#/hooks/use-customers'
import { useDirtyBaseline } from '#/hooks/use-dirty'
import {
	type Doe,
	downloadDoeDocx,
	downloadDoePdf,
	useUpdateDoe,
} from '#/hooks/use-doe'
import { useFileUrls } from '#/hooks/use-file-url'
import type { PlacementResponse } from '#/hooks/use-photo-library'
import { mutationErrorMessage } from '#/lib/api-error'
import { buildOrgPath } from '#/modules/org-path'
import { DeleteDoeFeature } from '#/pages/doe/feature/delete-doe-feature'
import { DoeLayoutFeature } from '#/pages/doe/feature/doe-layout-feature'
import { DoePhotoLibraryPickerFeature } from '#/pages/doe/feature/doe-photo-library-picker-feature'
import {
	DoeSupplyImportFeature,
	type SupplyImportSource,
} from '#/pages/doe/feature/doe-supply-import-feature'
import { DoeSupplyPickerFeature } from '#/pages/doe/feature/doe-supply-picker-feature'
import {
	type LibraryTarget,
	mergePhotos,
} from '#/pages/doe/lib/library-placement'
import {
	buildUpdatePayload,
	canSave,
	doeToForm,
	formErrors,
} from '#/pages/doe/lib/payload'
import { resolveTab, rubriques } from '#/pages/doe/lib/rubriques'
import {
	isSectionEmpty,
	moveItem,
	newSection,
	suppliesOf,
	updateContent,
	updateSection,
	upsertSupply,
	withSupplies,
} from '#/pages/doe/lib/sections'
import {
	canSubmitSupply,
	EMPTY_SUPPLY_FORM,
	formToSupply,
	type SupplyFormValues,
	supplyToForm,
} from '#/pages/doe/lib/supply-form'
import type {
	DoeFile,
	DoeForm,
	DoeSupply,
	MakerLabel,
	PartyForm,
	PartyRole,
	SectionKind,
} from '#/pages/doe/types'
import { DoeEditorUI } from '#/pages/doe/ui/doe-editor-ui'
import type { SectionActions } from '#/pages/doe/ui/doe-section-tab'
import { DoeSupplySheet } from '#/pages/doe/ui/doe-supply-sheet'
import { LeaveGuardDialog } from '#/pages/doe/ui/leave-guard-dialog'

interface DoeEditorFeatureProps {
	doe: Doe
	organizationId: string
	organizationSlug: string
	projectId: string
	projectName: string
	tab: string | undefined
	onTabChange: (tab: string) => void
}

interface SheetState {
	sectionId: string
	supplyId: string
	sourceProductId: string | null
	isNew: boolean
	values: SupplyFormValues
}

function fileName(file: File): string {
	return file.name.replace(/\.[^.]+$/, '')
}

export function DoeEditorFeature({
	doe,
	organizationId,
	organizationSlug,
	projectId,
	projectName,
	tab,
	onTabChange,
}: DoeEditorFeatureProps) {
	const initial = useMemo(() => doeToForm(doe), [doe])
	const [form, setForm] = useState<DoeForm>(initial)
	const dirty = useDirtyBaseline(initial, form)
	const [sheet, setSheet] = useState<SheetState | null>(null)
	const [pickerSectionId, setPickerSectionId] = useState<string | null>(null)
	const [importTarget, setImportTarget] = useState<{
		sectionId: string
		source: SupplyImportSource
	} | null>(null)
	const [libraryTarget, setLibraryTarget] = useState<LibraryTarget | null>(null)
	const [notice, setNotice] = useState<string | null>(null)
	const [layoutOpen, setLayoutOpen] = useState(false)
	const [pdfError, setPdfError] = useState<string | null>(null)
	const [isDownloading, setIsDownloading] = useState(false)
	const [uploadError, setUploadError] = useState<string | null>(null)
	const [uploadingSectionId, setUploadingSectionId] = useState<string | null>(
		null,
	)
	const [uploadingLogo, setUploadingLogo] = useState<PartyRole | null>(null)
	const [uploadingCover, setUploadingCover] = useState(false)
	const [sheetUploading, setSheetUploading] = useState<
		'photos' | 'datasheets' | null
	>(null)

	const updateDoe = useUpdateDoe()
	const navigate = useNavigate()
	const [deleteOpen, setDeleteOpen] = useState(false)
	const uploadFile = useUploadFile()

	useEffect(() => {
		if (!notice) return
		const timer = setTimeout(() => setNotice(null), 4000)
		return () => clearTimeout(timer)
	}, [notice])

	const activeTab = resolveTab(tab, form.sections)
	const items = useMemo(() => rubriques(form), [form])

	useEffect(() => {
		if (tab !== undefined && tab !== activeTab) onTabChange(activeTab)
	}, [tab, activeTab, onTabChange])

	const urlKeys = useMemo(() => {
		const keys = new Set<string>()
		if (form.coverPhotoKey) keys.add(form.coverPhotoKey)
		for (const party of form.parties) {
			if (party.logoKey) keys.add(party.logoKey)
		}
		for (const section of form.sections) {
			if (section.content.kind === 'photos') {
				for (const photo of section.content.photos) keys.add(photo.key)
			}
		}
		if (sheet) {
			for (const photo of sheet.values.photos) keys.add(photo.key)
			for (const key of sheet.values.datasheetKeys) keys.add(key)
		}
		return [...keys]
	}, [form.coverPhotoKey, form.parties, form.sections, sheet])
	const previews = useFileUrls(urlKeys)
	const fileUrls = useMemo(() => {
		const urls: Record<string, string | undefined> = {}
		for (const preview of previews) urls[preview.key] = preview.url
		return urls
	}, [previews])

	const setSections = (
		update: (sections: DoeForm['sections']) => DoeForm['sections'],
	) =>
		setForm((current) => ({ ...current, sections: update(current.sections) }))

	const uploadAll = async (files: File[]) => {
		setUploadError(null)
		const uploaded: Array<{ key: string; name: string }> = []
		try {
			for (const file of files) {
				const response = await uploadFile.mutateAsync(file)
				uploaded.push({ key: response.data.key, name: fileName(file) })
			}
		} catch (error) {
			setUploadError(mutationErrorMessage(error))
		}
		return uploaded
	}

	const save = async () => {
		setNotice(null)
		await updateDoe.mutateAsync({
			path: { organization_id: organizationId, doe_id: doe.id },
			body: buildUpdatePayload(form, doe.updated_at),
		})
		dirty.commit(form)
		setNotice('Enregistré')
	}

	const runPdf = async (action: () => Promise<void>) => {
		setPdfError(null)
		setIsDownloading(true)
		try {
			await action()
		} catch (error) {
			setPdfError(mutationErrorMessage(error))
		} finally {
			setIsDownloading(false)
		}
	}

	const libraryBlockedReason = dirty.isDirty
		? 'Enregistre tes modifications avant de choisir dans la photothèque.'
		: null
	const sheetLibraryBlockedReason = sheet?.isNew
		? 'Ajoute d’abord la fourniture au DOE et enregistre.'
		: libraryBlockedReason

	const applyPlacement = ({ doe: placed }: PlacementResponse) => {
		const next = doeToForm(placed)
		setForm(next)
		dirty.commit(next)
		const supplyId =
			libraryTarget?.kind === 'supply' ? libraryTarget.supplyId : null
		if (!supplyId) return
		const saved = placed.sections
			.flatMap((section) =>
				section.content.kind === 'supplies' ? section.content.supplies : [],
			)
			.find((supply) => supply.id === supplyId)
		if (!saved) return
		const savedPhotos = supplyToForm(saved).photos
		setSheet((current) =>
			current
				? {
						...current,
						values: {
							...current.values,
							photos: mergePhotos(current.values.photos, savedPhotos),
						},
					}
				: current,
		)
	}

	const sectionActions: SectionActions = {
		uploadingSectionId,
		libraryBlockedReason,
		onPickPhotosFromLibrary: (sectionId) =>
			setLibraryTarget({ kind: 'section', sectionId }),
		onMakerLabelChange: (sectionId: string, label: MakerLabel) =>
			setSections((sections) =>
				updateContent(sections, sectionId, (content) =>
					content.kind === 'supplies'
						? { ...content, maker_label: label }
						: content,
				),
			),
		onPickFromCatalog: (sectionId) => setPickerSectionId(sectionId),
		onImportSupplies: (sectionId, source) =>
			setImportTarget({ sectionId, source }),
		onCreateSupply: (sectionId) =>
			setSheet({
				sectionId,
				supplyId: crypto.randomUUID(),
				sourceProductId: null,
				isNew: true,
				values: EMPTY_SUPPLY_FORM,
			}),
		onEditSupply: (sectionId, supply) =>
			setSheet({
				sectionId,
				supplyId: supply.id,
				sourceProductId: supply.source_product_id ?? null,
				isNew: false,
				values: supplyToForm(supply),
			}),
		onMoveSupply: (sectionId, index, delta) =>
			setSections((sections) =>
				withSupplies(
					sections,
					sectionId,
					moveItem(suppliesOf(sections, sectionId), index, delta),
				),
			),
		onRemoveSupply: (sectionId, supply) =>
			setSections((sections) =>
				withSupplies(
					sections,
					sectionId,
					suppliesOf(sections, sectionId).filter(
						(entry) => entry.id !== supply.id,
					),
				),
			),
		onPerPageChange: (sectionId, perPage) =>
			setSections((sections) =>
				updateContent(sections, sectionId, (content) =>
					content.kind === 'photos'
						? { ...content, per_page: perPage }
						: content,
				),
			),
		onUploadPhotos: async (sectionId, files) => {
			setUploadingSectionId(sectionId)
			const uploaded = await uploadAll(files)
			setUploadingSectionId(null)
			const added: DoeFile[] = uploaded.map(({ key }) => ({
				key,
				caption: null,
			}))
			setSections((sections) =>
				updateContent(sections, sectionId, (content) =>
					content.kind === 'photos'
						? { ...content, photos: [...content.photos, ...added] }
						: content,
				),
			)
		},
		onPhotoCaptionChange: (sectionId, index, caption) =>
			setSections((sections) =>
				updateContent(sections, sectionId, (content) =>
					content.kind === 'photos'
						? {
								...content,
								photos: content.photos.map((photo, position) =>
									position === index ? { ...photo, caption } : photo,
								),
							}
						: content,
				),
			),
		onRemovePhoto: (sectionId, index) =>
			setSections((sections) =>
				updateContent(sections, sectionId, (content) =>
					content.kind === 'photos'
						? {
								...content,
								photos: content.photos.filter(
									(_, position) => position !== index,
								),
							}
						: content,
				),
			),
		onPlanListedChange: (sectionId, names) =>
			setSections((sections) =>
				updateContent(sections, sectionId, (content) =>
					content.kind === 'plans' ? { ...content, listed: names } : content,
				),
			),
		onUploadPlans: async (sectionId, files) => {
			setUploadingSectionId(sectionId)
			const uploaded = await uploadAll(files)
			setUploadingSectionId(null)
			const added: DoeFile[] = uploaded.map(({ key, name }) => ({
				key,
				caption: name,
			}))
			setSections((sections) =>
				updateContent(sections, sectionId, (content) =>
					content.kind === 'plans'
						? { ...content, plans: [...content.plans, ...added] }
						: content,
				),
			)
		},
		onPlanCaptionChange: (sectionId, index, caption) =>
			setSections((sections) =>
				updateContent(sections, sectionId, (content) =>
					content.kind === 'plans'
						? {
								...content,
								plans: content.plans.map((plan, position) =>
									position === index ? { ...plan, caption } : plan,
								),
							}
						: content,
				),
			),
		onMovePlan: (sectionId, index, delta) =>
			setSections((sections) =>
				updateContent(sections, sectionId, (content) =>
					content.kind === 'plans'
						? { ...content, plans: moveItem(content.plans, index, delta) }
						: content,
				),
			),
		onRemovePlan: (sectionId, index) =>
			setSections((sections) =>
				updateContent(sections, sectionId, (content) =>
					content.kind === 'plans'
						? {
								...content,
								plans: content.plans.filter(
									(_, position) => position !== index,
								),
							}
						: content,
				),
			),
		onBlankCountChange: (sectionId, count) =>
			setSections((sections) =>
				updateContent(sections, sectionId, (content) =>
					content.kind === 'blank_pages'
						? { ...content, count: Math.min(20, Math.max(1, count)) }
						: content,
				),
			),
	}

	const submitSheet = () => {
		if (!sheet || !canSubmitSupply(sheet.values)) return
		const supply = formToSupply(
			{ id: sheet.supplyId, source_product_id: sheet.sourceProductId },
			sheet.values,
		)
		setSections((sections) =>
			withSupplies(
				sections,
				sheet.sectionId,
				upsertSupply(suppliesOf(sections, sheet.sectionId), supply),
			),
		)
		setSheet(null)
	}

	const sheetSection = sheet
		? form.sections.find((section) => section.id === sheet.sectionId)
		: undefined
	const sheetMakerLabel: MakerLabel =
		sheetSection?.content.kind === 'supplies'
			? sheetSection.content.maker_label
			: 'manufacturer'

	const pickerSupplies: DoeSupply[] = pickerSectionId
		? suppliesOf(form.sections, pickerSectionId)
		: []

	return (
		<>
			<DoeEditorUI
				sidebar={{
					organizationSlug,
					projectId,
					projectName,
					title: form.title,
					revision: form.revision,
					lot: form.lot,
					isDirty: dirty.isDirty,
					isSaving: updateDoe.isPending,
					isDownloading,
					canSave: canSave(form),
					notice,
					errors: formErrors(form),
					onSave: () => {
						void save().catch(() => {})
					},
					onDownload: () =>
						void runPdf(() =>
							downloadDoePdf(organizationId, doe.id, `DOE-${form.title}.pdf`),
						),
					onDownloadWord: () =>
						void runPdf(() =>
							downloadDoeDocx(organizationId, doe.id, `DOE-${form.title}.docx`),
						),
					onOpenLayout: () => setLayoutOpen(true),
					onDelete: () => setDeleteOpen(true),
				}}
				items={items}
				form={form}
				activeTab={activeTab}
				error={mutationErrorMessage(updateDoe.error) ?? pdfError ?? uploadError}
				fileUrls={fileUrls}
				info={{
					isUploadingLogo: uploadingLogo,
					isUploadingCover: uploadingCover,
					onCoverPhotoUpload: async (file) => {
						setUploadingCover(true)
						const [uploaded] = await uploadAll([file])
						setUploadingCover(false)
						if (!uploaded) return
						setForm((current) => ({ ...current, coverPhotoKey: uploaded.key }))
					},
					onFieldChange: (patch) =>
						setForm((current) => ({ ...current, ...patch })),
					onPartyChange: (role: PartyRole, patch: Partial<PartyForm>) =>
						setForm((current) => ({
							...current,
							parties: current.parties.map((party) =>
								party.role === role ? { ...party, ...patch } : party,
							),
						})),
					onLogoUpload: async (role, file) => {
						setUploadingLogo(role)
						const [uploaded] = await uploadAll([file])
						setUploadingLogo(null)
						if (!uploaded) return
						setForm((current) => ({
							...current,
							parties: current.parties.map((party) =>
								party.role === role
									? { ...party, logoKey: uploaded.key }
									: party,
							),
						}))
					},
				}}
				plan={{
					removableSectionIds: new Set(
						form.sections.filter(isSectionEmpty).map((section) => section.id),
					),
					onToggle: (id, isEnabled) =>
						setSections((sections) =>
							updateSection(sections, id, { enabled: isEnabled }),
						),
					onRename: (id, title) =>
						setSections((sections) => updateSection(sections, id, { title })),
					onMove: (index, delta) =>
						setSections((sections) => moveItem(sections, index, delta)),
					onRemove: (id) => {
						setSections((sections) =>
							sections.filter((section) => section.id !== id),
						)
					},
					onAdd: (title: string, kind: SectionKind) => {
						const id = crypto.randomUUID()
						setSections((sections) => [
							...sections,
							newSection(id, title, kind),
						])
					},
				}}
				sectionActions={sectionActions}
			/>

			<DoeSupplySheet
				open={sheet !== null}
				isNew={sheet?.isNew ?? true}
				values={sheet?.values ?? EMPTY_SUPPLY_FORM}
				makerLabel={sheetMakerLabel}
				fileUrls={fileUrls}
				isUploadingPhotos={sheetUploading === 'photos'}
				isUploadingDatasheets={sheetUploading === 'datasheets'}
				error={uploadError}
				libraryBlockedReason={sheetLibraryBlockedReason}
				onPickFromLibrary={() => {
					if (sheet)
						setLibraryTarget({ kind: 'supply', supplyId: sheet.supplyId })
				}}
				onOpenChange={(open) => {
					if (!open) setSheet(null)
				}}
				onChange={(patch) =>
					setSheet((current) =>
						current
							? { ...current, values: { ...current.values, ...patch } }
							: current,
					)
				}
				onUploadPhotos={async (files) => {
					setSheetUploading('photos')
					const uploaded = await uploadAll(files)
					setSheetUploading(null)
					setSheet((current) =>
						current
							? {
									...current,
									values: {
										...current.values,
										photos: [
											...current.values.photos,
											...uploaded.map(({ key }) => ({ key, caption: null })),
										],
									},
								}
							: current,
					)
				}}
				onUploadDatasheets={async (files) => {
					setSheetUploading('datasheets')
					const uploaded = await uploadAll(files)
					setSheetUploading(null)
					setSheet((current) =>
						current
							? {
									...current,
									values: {
										...current.values,
										datasheetKeys: [
											...current.values.datasheetKeys,
											...uploaded.map(({ key }) => key),
										],
									},
								}
							: current,
					)
				}}
				onSubmit={submitSheet}
			/>

			<LeaveGuardDialog active={dirty.isDirty} />

			{layoutOpen ? (
				<DoeLayoutFeature
					organizationId={organizationId}
					projectId={projectId}
					onSaved={() => setNotice('Mise en page enregistrée')}
					onFailed={setNotice}
					onClose={() => setLayoutOpen(false)}
				/>
			) : null}

			<DeleteDoeFeature
				open={deleteOpen}
				organizationId={organizationId}
				doeId={doe.id}
				title={form.title}
				onOpenChange={setDeleteOpen}
				onDeleted={() => {
					void navigate({
						to: buildOrgPath(organizationSlug, '/projet/$projectId'),
						params: { projectId },
					})
				}}
			/>

			<DoePhotoLibraryPickerFeature
				open={libraryTarget !== null}
				organizationId={organizationId}
				doeId={doe.id}
				target={libraryTarget}
				onPlaced={applyPlacement}
				onClose={() => setLibraryTarget(null)}
			/>

			<DoeSupplyPickerFeature
				open={pickerSectionId !== null}
				organizationId={organizationId}
				doeId={doe.id}
				supplies={pickerSupplies}
				onSuppliesChange={(supplies) => {
					if (pickerSectionId) {
						setSections((sections) =>
							withSupplies(sections, pickerSectionId, supplies),
						)
					}
				}}
				onClose={() => setPickerSectionId(null)}
			/>

			<DoeSupplyImportFeature
				source={importTarget?.source ?? null}
				organizationId={organizationId}
				doeId={doe.id}
				projectId={projectId}
				onImported={(supplies) => {
					if (!importTarget) return
					const { sectionId } = importTarget
					setSections((sections) =>
						withSupplies(sections, sectionId, [
							...suppliesOf(sections, sectionId),
							...supplies,
						]),
					)
					setNotice(
						supplies.length > 1
							? `${supplies.length} fournitures ajoutées, à enregistrer`
							: 'Fourniture ajoutée, à enregistrer',
					)
				}}
				onClose={() => setImportTarget(null)}
			/>
		</>
	)
}
