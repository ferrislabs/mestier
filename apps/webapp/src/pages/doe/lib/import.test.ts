import { describe, expect, it } from 'vitest'
import type { Schemas } from '#/api/api.client'
import {
	dafRows,
	doeSources,
	projectSources,
	selectedInOrder,
	supplyRows,
	toggleSelection,
} from '#/pages/doe/lib/import'
import type { DoeSection, DoeSupply } from '#/pages/doe/types'

function supply(overrides: Partial<DoeSupply>): DoeSupply {
	return {
		id: 'supply-1',
		source_product_id: null,
		title: null,
		designation: 'Érable',
		dpgf_ref: null,
		destination: null,
		supplier: null,
		maker: null,
		specs: null,
		photos: [],
		photo_columns: 'three',
		datasheet_keys: [],
		...overrides,
	}
}

const SECTIONS: DoeSection[] = [
	{
		id: 'section-1',
		title: 'Végétaux',
		enabled: true,
		content: {
			kind: 'supplies',
			maker_label: 'nursery',
			supplies: [
				supply({
					id: 'a',
					title: 'Plantation d’arbres',
					photos: [{ key: 'p1', caption: null }],
					datasheet_keys: ['d1', 'd2'],
				}),
				supply({ id: 'b', designation: 'Tilleul' }),
			],
		},
	},
	{
		id: 'section-2',
		title: 'Photos',
		enabled: true,
		content: { kind: 'photos', per_page: 'two', photos: [] },
	},
]

describe('supplyRows', () => {
	it('lists the supplies of every supplies section with their files', () => {
		expect(supplyRows(SECTIONS)).toEqual([
			{
				id: 'a',
				label: 'Plantation d’arbres',
				detail: 'Végétaux · 1 photo · 2 fiches techniques',
			},
			{ id: 'b', label: 'Tilleul', detail: 'Végétaux' },
		])
	})
})

describe('dafRows', () => {
	it('labels a DAF by its number and shows the price reference', () => {
		const daf = {
			id: 'daf-5',
			number: 5,
			designation: 'Banc Athène',
			price_ref: '6.5.5',
		} as Schemas.DafSummaryResponse
		expect(dafRows([daf, { ...daf, id: 'daf-6', price_ref: null }])).toEqual([
			{
				id: 'daf-5',
				label: 'D.A.F n°05 · Banc Athène',
				detail: 'N° prix 6.5.5',
			},
			{ id: 'daf-6', label: 'D.A.F n°05 · Banc Athène', detail: null },
		])
	})
})

describe('sources', () => {
	it('leaves the current DOE out and names the others by project', () => {
		const does = [
			{ id: 'doe-1', project_name: 'La Malterie', title: 'La Malterie' },
			{ id: 'doe-2', project_name: 'Référence', title: 'Fiches végétaux' },
		] as Schemas.DoeSummaryResponse[]
		expect(doeSources(does, 'doe-1')).toEqual([
			{ id: 'doe-2', label: 'Référence · Fiches végétaux' },
		])
	})

	it('marks or drops the current project', () => {
		const projects = [
			{ id: 'p1', name: 'Montilly' },
			{ id: 'p2', name: 'La Malterie' },
		] as Schemas.ProjectResponse[]
		expect(projectSources(projects, 'p2', true)).toEqual([
			{ id: 'p1', label: 'Montilly' },
			{ id: 'p2', label: 'La Malterie (ce projet)' },
		])
		expect(projectSources(projects, 'p2', false)).toEqual([
			{ id: 'p1', label: 'Montilly' },
		])
	})
})

describe('selection', () => {
	it('is sent in the order of the list, not of the clicks', () => {
		const rows = supplyRows(SECTIONS)
		let selected: ReadonlySet<string> = new Set()
		selected = toggleSelection(selected, 'b', true)
		selected = toggleSelection(selected, 'a', true)
		expect(selectedInOrder(rows, selected)).toEqual(['a', 'b'])
		selected = toggleSelection(selected, 'a', false)
		expect(selectedInOrder(rows, selected)).toEqual(['b'])
	})
})
