import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { DoeSupplyImportFeature } from '#/pages/doe/feature/doe-supply-import-feature'

const PROJECT_DAFS_PATH =
	'/api/v1/organizations/{organization_id}/projects/{project_id}/dafs'
const PROJECTS_PATH = '/api/v1/organizations/{organization_id}/projects'
const DRAFT_FROM_DAFS_PATH =
	'/api/v1/organizations/{organization_id}/does/{doe_id}/supplies/draft-from-dafs'

const DRAFT = { id: 'supply-1', designation: 'Banc Athène' }

function install(mutationFn: (variables: unknown) => Promise<unknown>) {
	// biome-ignore lint/suspicious/noExplicitAny: test-only fake, shape matches TanstackQueryApiClient's used surface
	;(window as any).tanstackApi = {
		get(path: string) {
			const queryKey = [{ _id: path }]
			return {
				queryKey,
				queryOptions: {
					queryKey,
					queryFn: async () => {
						if (path === PROJECTS_PATH) {
							return {
								data: [{ id: 'project-1', name: 'La Malterie' }],
								pagination: null,
							}
						}
						if (path === PROJECT_DAFS_PATH) {
							return {
								data: {
									dossier: {},
									dafs: [
										{ id: 'daf-4', number: 4, designation: 'Corbeille' },
										{ id: 'daf-5', number: 5, designation: 'Banc Athène' },
									],
								},
								pagination: null,
							}
						}
						return { data: [], pagination: null }
					},
				},
			}
		},
		mutation(method: string, path: string) {
			return {
				mutationOptions: {
					mutationKey: [{ method, path }],
					mutationFn: async (variables: unknown) => {
						if (path === DRAFT_FROM_DAFS_PATH) return mutationFn(variables)
						throw new Error('unmocked')
					},
				},
			}
		},
	}
}

describe('DoeSupplyImportFeature', () => {
	it('turns the ticked DAF of the project into supplies of the DOE', async () => {
		const mutationFn = vi.fn(async () => ({ data: [DRAFT] }))
		const onImported = vi.fn()
		const onClose = vi.fn()
		install(mutationFn)
		const queryClient = new QueryClient({
			defaultOptions: {
				queries: { retry: false },
				mutations: { retry: false },
			},
		})
		render(
			<QueryClientProvider client={queryClient}>
				<DoeSupplyImportFeature
					source="daf"
					organizationId="org-1"
					doeId="doe-1"
					projectId="project-1"
					onImported={onImported}
					onClose={onClose}
				/>
			</QueryClientProvider>,
		)

		const confirm = screen.getByRole('button', { name: 'Ajouter au DOE' })
		expect(confirm).toHaveProperty('disabled', true)
		await userEvent.click(
			await screen.findByLabelText(/D\.A\.F n°05 · Banc Athène/),
		)
		await userEvent.click(confirm)

		await waitFor(() => expect(onClose).toHaveBeenCalled())
		expect(mutationFn).toHaveBeenCalledWith({
			path: { organization_id: 'org-1', doe_id: 'doe-1' },
			body: { daf_ids: ['daf-5'] },
		})
		expect(onImported).toHaveBeenCalledWith([DRAFT])
	})

	it('renders nothing while no source is chosen', () => {
		install(async () => ({ data: [] }))
		const { container } = render(
			<DoeSupplyImportFeature
				source={null}
				organizationId="org-1"
				doeId="doe-1"
				projectId="project-1"
				onImported={() => {}}
				onClose={() => {}}
			/>,
		)
		expect(container.innerHTML).toBe('')
	})
})
