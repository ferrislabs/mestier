import { Loader2 } from 'lucide-react'
import { useId } from 'react'
import { Button } from '#/components/ui/button'
import {
	Dialog,
	DialogContent,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from '#/components/ui/dialog'
import { Label } from '#/components/ui/label'
import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
} from '#/components/ui/select'
import type { ImportRow, ImportSource } from '#/pages/doe/lib/import'

interface ImportPickerDialogProps {
	open: boolean
	title: string
	description: string
	sourceLabel: string
	sourcePlaceholder: string
	sources: ImportSource[]
	sourceId: string | null
	rows: ImportRow[]
	isLoading: boolean
	emptyText: string
	selectedIds: ReadonlySet<string>
	isPending: boolean
	confirmLabel: string
	error: string | null
	onSourceChange: (sourceId: string) => void
	onToggle: (rowId: string, checked: boolean) => void
	onConfirm: () => void
	onOpenChange: (open: boolean) => void
}

export function ImportPickerDialog({
	open,
	title,
	description,
	sourceLabel,
	sourcePlaceholder,
	sources,
	sourceId,
	rows,
	isLoading,
	emptyText,
	selectedIds,
	isPending,
	confirmLabel,
	error,
	onSourceChange,
	onToggle,
	onConfirm,
	onOpenChange,
}: ImportPickerDialogProps) {
	const baseId = useId()
	return (
		<Dialog open={open} onOpenChange={onOpenChange}>
			<DialogContent className="flex max-h-[85dvh] flex-col gap-0 p-0 sm:max-w-xl">
				<DialogHeader className="border-b px-6 py-4 pr-12">
					<DialogTitle>{title}</DialogTitle>
					<DialogDescription>{description}</DialogDescription>
				</DialogHeader>
				<div className="grid gap-2 px-6 py-4">
					<Label htmlFor={`${baseId}-source`}>{sourceLabel}</Label>
					<Select
						value={sourceId ?? ''}
						onValueChange={onSourceChange}
						disabled={isPending || sources.length === 0}
					>
						<SelectTrigger id={`${baseId}-source`} className="w-full">
							<SelectValue placeholder={sourcePlaceholder} />
						</SelectTrigger>
						<SelectContent>
							{sources.map((source) => (
								<SelectItem key={source.id} value={source.id}>
									{source.label}
								</SelectItem>
							))}
						</SelectContent>
					</Select>
					{error ? (
						<p role="alert" className="text-[13px] text-state-alert">
							{error}
						</p>
					) : null}
				</div>
				<div className="min-h-0 flex-1 overflow-y-auto border-t">
					{isLoading ? (
						<div className="flex items-center justify-center gap-2 px-6 py-10 text-muted-foreground text-sm">
							<Loader2 className="size-4 animate-spin" aria-hidden />
							Chargement…
						</div>
					) : rows.length === 0 ? (
						<p className="px-6 py-10 text-center text-muted-foreground text-sm">
							{sourceId ? emptyText : sourcePlaceholder}
						</p>
					) : (
						<ul className="divide-y">
							{rows.map((row) => {
								const inputId = `${baseId}-${row.id}`
								return (
									<li key={row.id} className="flex items-start gap-3 px-6 py-3">
										<input
											id={inputId}
											type="checkbox"
											checked={selectedIds.has(row.id)}
											disabled={isPending}
											onChange={(event) =>
												onToggle(row.id, event.target.checked)
											}
											className="mt-0.5 size-4 shrink-0 rounded-sm accent-primary outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:cursor-not-allowed"
										/>
										<label
											htmlFor={inputId}
											className="grid min-w-0 flex-1 cursor-pointer gap-0.5"
										>
											<span className="font-medium text-sm">{row.label}</span>
											{row.detail ? (
												<span className="text-muted-foreground text-xs">
													{row.detail}
												</span>
											) : null}
										</label>
									</li>
								)
							})}
						</ul>
					)}
				</div>
				<DialogFooter className="border-t px-6 py-4">
					<Button
						type="button"
						variant="outline"
						disabled={isPending}
						onClick={() => onOpenChange(false)}
					>
						Annuler
					</Button>
					<Button
						type="button"
						disabled={isPending || selectedIds.size === 0}
						onClick={onConfirm}
					>
						{isPending ? (
							<Loader2 className="animate-spin" aria-hidden />
						) : null}
						{confirmLabel}
					</Button>
				</DialogFooter>
			</DialogContent>
		</Dialog>
	)
}
