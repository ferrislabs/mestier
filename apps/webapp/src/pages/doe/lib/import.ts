import type { Schemas } from '#/api/api.client'
import type { DoeSection } from '#/pages/doe/types'

export interface ImportSource {
	id: string
	label: string
}

export interface ImportRow {
	id: string
	label: string
	detail: string | null
}

function countLabel(count: number, singular: string, plural: string): string {
	return `${count} ${count > 1 ? plural : singular}`
}

export function supplyRows(sections: DoeSection[]): ImportRow[] {
	return sections.flatMap((section) => {
		if (section.content.kind !== 'supplies') return []
		return section.content.supplies.map((supply) => {
			const files = [
				supply.photos.length > 0
					? countLabel(supply.photos.length, 'photo', 'photos')
					: null,
				supply.datasheet_keys.length > 0
					? countLabel(
							supply.datasheet_keys.length,
							'fiche technique',
							'fiches techniques',
						)
					: null,
			].filter((part) => part !== null)
			return {
				id: supply.id,
				label: supply.title?.trim() || supply.designation,
				detail: [section.title, ...files].join(' · '),
			}
		})
	})
}

export function dafRows(dafs: Schemas.DafSummaryResponse[]): ImportRow[] {
	return dafs.map((daf) => ({
		id: daf.id,
		label: `D.A.F n°${String(daf.number).padStart(2, '0')} · ${daf.designation}`,
		detail: daf.price_ref?.trim() ? `N° prix ${daf.price_ref}` : null,
	}))
}

export function doeSources(
	does: Schemas.DoeSummaryResponse[],
	currentDoeId: string,
): ImportSource[] {
	return does
		.filter((doe) => doe.id !== currentDoeId)
		.map((doe) => ({
			id: doe.id,
			label:
				doe.title === doe.project_name
					? doe.project_name
					: `${doe.project_name} · ${doe.title}`,
		}))
}

export function projectSources(
	projects: Schemas.ProjectResponse[],
	currentProjectId: string,
	includeCurrent: boolean,
): ImportSource[] {
	return projects
		.filter((project) => includeCurrent || project.id !== currentProjectId)
		.map((project) => ({
			id: project.id,
			label:
				project.id === currentProjectId
					? `${project.name} (ce projet)`
					: project.name,
		}))
}

export function toggleSelection(
	selected: ReadonlySet<string>,
	id: string,
	checked: boolean,
): ReadonlySet<string> {
	const next = new Set(selected)
	if (checked) next.add(id)
	else next.delete(id)
	return next
}

export function selectedInOrder(
	rows: ImportRow[],
	selected: ReadonlySet<string>,
): string[] {
	return rows.filter((row) => selected.has(row.id)).map((row) => row.id)
}
