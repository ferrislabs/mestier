import { useState } from 'react'
import { useCopyDafs, useProjectDafs } from '#/hooks/use-daf'
import { useProjects } from '#/hooks/use-projects'
import { mutationErrorMessage } from '#/lib/api-error'
import {
	dafRows,
	projectSources,
	selectedInOrder,
	toggleSelection,
} from '#/pages/doe/lib/import'
import { ImportPickerDialog } from '#/pages/doe/ui/import-picker-dialog'

export function DafCopyFeature({
	organizationId,
	projectId,
	onClose,
}: {
	organizationId: string
	projectId: string
	onClose: () => void
}) {
	const [sourceProjectId, setSourceProjectId] = useState<string | null>(null)
	const [selected, setSelected] = useState<ReadonlySet<string>>(new Set())
	const projects = useProjects(organizationId, { includeArchived: true })
	const listing = useProjectDafs(organizationId, sourceProjectId ?? '')
	const copy = useCopyDafs()

	const rows = dafRows(listing.data?.data.dafs ?? [])

	const confirm = async () => {
		try {
			await copy.mutateAsync({
				path: { organization_id: organizationId, project_id: projectId },
				body: { daf_ids: selectedInOrder(rows, selected) },
			})
			onClose()
		} catch {}
	}

	return (
		<ImportPickerDialog
			open
			title="Copier des DAF d’un autre projet"
			description="Les DAF cochées sont copiées ici avec les numéros suivants : fiche, image et pièces jointes sont reprises. Le statut repart à « En attente » et les dates de suivi sont vidées."
			sourceLabel="Projet d’origine"
			sourcePlaceholder="Choisis un projet"
			sources={projectSources(projects.data?.data ?? [], projectId, false)}
			sourceId={sourceProjectId}
			rows={rows}
			isLoading={
				projects.isLoading || (sourceProjectId !== null && listing.isLoading)
			}
			emptyText="Ce projet n’a aucune DAF."
			selectedIds={selected}
			isPending={copy.isPending}
			confirmLabel="Copier dans ce projet"
			error={
				mutationErrorMessage(copy.error) ??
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
