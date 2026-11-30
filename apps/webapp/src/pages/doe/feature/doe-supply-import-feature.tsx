import { useState } from 'react'
import { useProjectDafs } from '#/hooks/use-daf'
import {
	useDoe,
	useDoes,
	useDraftDoeSuppliesFromDafs,
	useDraftDoeSuppliesFromDoe,
} from '#/hooks/use-doe'
import { useProjects } from '#/hooks/use-projects'
import { mutationErrorMessage } from '#/lib/api-error'
import {
	dafRows,
	doeSources,
	projectSources,
	selectedInOrder,
	supplyRows,
	toggleSelection,
} from '#/pages/doe/lib/import'
import type { DoeSupply } from '#/pages/doe/types'
import { ImportPickerDialog } from '#/pages/doe/ui/import-picker-dialog'

export type SupplyImportSource = 'doe' | 'daf'

interface SupplyImportProps {
	organizationId: string
	doeId: string
	projectId: string
	onImported: (supplies: DoeSupply[]) => void
	onClose: () => void
}

export function DoeSupplyImportFeature({
	source,
	...props
}: SupplyImportProps & { source: SupplyImportSource | null }) {
	if (source === 'doe') return <SuppliesFromDoeFeature {...props} />
	if (source === 'daf') return <SuppliesFromDafsFeature {...props} />
	return null
}

function SuppliesFromDoeFeature({
	organizationId,
	doeId,
	onImported,
	onClose,
}: SupplyImportProps) {
	const [sourceDoeId, setSourceDoeId] = useState<string | null>(null)
	const [selected, setSelected] = useState<ReadonlySet<string>>(new Set())
	const does = useDoes(organizationId)
	const sourceDoe = useDoe(organizationId, sourceDoeId ?? '')
	const draft = useDraftDoeSuppliesFromDoe()

	const rows = sourceDoe.data ? supplyRows(sourceDoe.data.data.sections) : []

	const confirm = async () => {
		if (!sourceDoeId) return
		try {
			const response = await draft.mutateAsync({
				path: { organization_id: organizationId, doe_id: doeId },
				body: {
					source_doe_id: sourceDoeId,
					supply_ids: selectedInOrder(rows, selected),
				},
			})
			onImported(response.data)
			onClose()
		} catch {}
	}

	return (
		<ImportPickerDialog
			open
			title="Reprendre d’un autre DOE"
			description="Les fournitures cochées sont copiées dans ce thème avec leurs photos et leurs fiches techniques. Le DOE d’origine n’est pas modifié."
			sourceLabel="DOE d’origine"
			sourcePlaceholder="Choisis un DOE"
			sources={doeSources(does.data?.data ?? [], doeId)}
			sourceId={sourceDoeId}
			rows={rows}
			isLoading={
				does.isLoading || (sourceDoeId !== null && sourceDoe.isLoading)
			}
			emptyText="Ce DOE n’a aucune fourniture."
			selectedIds={selected}
			isPending={draft.isPending}
			confirmLabel="Ajouter au DOE"
			error={
				mutationErrorMessage(draft.error) ??
				mutationErrorMessage(sourceDoe.error) ??
				mutationErrorMessage(does.error)
			}
			onSourceChange={(id) => {
				setSourceDoeId(id)
				setSelected(new Set())
			}}
			onToggle={(id, checked) =>
				setSelected((current) => toggleSelection(current, id, checked))
			}
			onConfirm={() => {
				void confirm()
			}}
			onOpenChange={(next) => {
				if (!next) onClose()
			}}
		/>
	)
}

function SuppliesFromDafsFeature({
	organizationId,
	doeId,
	projectId,
	onImported,
	onClose,
}: SupplyImportProps) {
	const [sourceProjectId, setSourceProjectId] = useState(projectId)
	const [selected, setSelected] = useState<ReadonlySet<string>>(new Set())
	const projects = useProjects(organizationId, { includeArchived: true })
	const listing = useProjectDafs(organizationId, sourceProjectId)
	const draft = useDraftDoeSuppliesFromDafs()

	const rows = dafRows(listing.data?.data.dafs ?? [])

	const confirm = async () => {
		try {
			const response = await draft.mutateAsync({
				path: { organization_id: organizationId, doe_id: doeId },
				body: { daf_ids: selectedInOrder(rows, selected) },
			})
			onImported(response.data)
			onClose()
		} catch {}
	}

	return (
		<ImportPickerDialog
			open
			title="Reprendre des DAF"
			description="Chaque DAF cochée devient une fourniture de ce thème : désignation, N° prix en référence DPGF, fournisseur, caractéristiques, image et pièces jointes. Les DAF ne sont pas modifiées."
			sourceLabel="Projet des DAF"
			sourcePlaceholder="Choisis un projet"
			sources={projectSources(projects.data?.data ?? [], projectId, true)}
			sourceId={sourceProjectId}
			rows={rows}
			isLoading={projects.isLoading || listing.isLoading}
			emptyText="Ce projet n’a aucune DAF."
			selectedIds={selected}
			isPending={draft.isPending}
			confirmLabel="Ajouter au DOE"
			error={
				mutationErrorMessage(draft.error) ??
				mutationErrorMessage(listing.error) ??
				mutationErrorMessage(projects.error)
			}
			onSourceChange={(id) => {
				setSourceProjectId(id)
				setSelected(new Set())
			}}
			onToggle={(id, checked) =>
				setSelected((current) => toggleSelection(current, id, checked))
			}
			onConfirm={() => {
				void confirm()
			}}
			onOpenChange={(next) => {
				if (!next) onClose()
			}}
		/>
	)
}
