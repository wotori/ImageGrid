import { useState } from 'react'
import { Dialog } from '../Dialog'
import type { Action, View } from '../bridge/client'
export function Selections({
	view,
	send,
	pending,
}: {
	view: View
	send: (a: Action, selection?: string) => void
	pending: boolean
}) {
	const [mode, setMode] = useState<'new' | 'rename' | null>(null)
	const [name, setName] = useState('')
	const active = view.selections.find((s) => s.id === view.selection)
	const revision = view.revision
	const close = () => setMode(null)
	return (
		<div className="actions">
			{view.selections.map((s) => (
				<button
					key={s.id}
					aria-pressed={view.selection === s.id}
					disabled={pending}
					onClick={() => send({ op: 'focus', revision, item: null }, s.id)}
				>
					{s.name}
				</button>
			))}
			<button
				disabled={pending}
				onClick={() => {
					setName('')
					setMode('new')
				}}
			>
				{active ? '+ Отбор' : 'Создать отбор'}
			</button>
			{active && (
				<button
					disabled={pending}
					onClick={() => {
						setName(active.name)
						setMode('rename')
					}}
				>
					Переименовать
				</button>
			)}
			{mode && (
				<Dialog
					title={mode === 'new' ? 'Новый отбор' : 'Переименовать отбор'}
					close={close}
				>
					<form
						onSubmit={(e) => {
							e.preventDefault()
							if (!name.trim()) return
							send(
								mode === 'new'
									? {
											op: 'create_selection',
											revision,
											id: crypto.randomUUID(),
											name: name.trim(),
										}
									: { op: 'rename_selection', revision, name: name.trim() },
							)
							close()
						}}
					>
						<label>
							Название
							<input
								autoFocus
								required
								maxLength={96}
								value={name}
								onChange={(e) => setName(e.target.value)}
							/>
						</label>
						<div className="actions">
							<button type="button" onClick={close}>
								Отмена
							</button>
							<button className="primary" disabled={!name.trim()}>
								Сохранить
							</button>
						</div>
					</form>
				</Dialog>
			)}
		</div>
	)
}
