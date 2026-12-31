import { invoke } from '@tauri-apps/api/core'
import { useEffect, useState } from 'react'
import { Dialog } from '../../Dialog'
import type { View } from '../../bridge/client'
import './library.css'

type Row = { placement: string; result: string; folder: string }
type Catalog = { workspace: string; project: string; rows: Row[]; pending: string[] }
type Report = { added: string[]; existing: number; linked: number; pending: string[] }
type Account = { status: { workspace: string | null }; reason: string }
type Source = {
	workspace: string
	result: string
	details: { model: string | null; source: string | null; prompt: string | null }
	placements: [string, string, string][]
}
const call = <T,>(session: string, action: object) => invoke<T>('sources', { session, action })
const account = (op: string) => invoke<Account>('account', { action: { op } })
const count = (rows: Row[]) => new Set(rows.map((r) => r.result)).size

export function Library({
	view,
	disabled,
	refresh,
}: {
	view: View
	disabled: boolean
	refresh: () => void
}) {
	const [visible, toggle] = useState(false)
	return (
		<>
			<button disabled={disabled} onClick={() => toggle(true)}>
				Higgsfield…
			</button>
			{visible && <Picker view={view} refresh={refresh} close={() => toggle(false)} />}
		</>
	)
}

function Picker({ view, refresh, close }: { view: View; refresh: () => void; close: () => void }) {
	const [catalog, show] = useState<Catalog>()
	const [connection, status] = useState<Account>()
	const [busy, lock] = useState(true)
	const [error, warn] = useState('')
	const [workspace, setWorkspace] = useState('')
	const [project, setProject] = useState('')
	const [folder, setFolder] = useState('')
	const [ids, select] = useState<string[]>([])
	const [report, summary] = useState<Report>()
	const session = view.session
	useEffect(() => {
		let current = true
		Promise.all([account('status'), call<Catalog>(session, { op: 'catalog' })])
			.then(([a, c]) => {
				if (current) {
					status(a)
					show(c)
				}
			})
			.catch(() => {
				if (current) warn('Не удалось прочитать каталог.')
			})
			.finally(() => {
				if (current) lock(false)
			})
		return () => {
			current = false
		}
	}, [session])
	const rows = project ? catalog!.rows.filter((r) => !folder || folder === r.folder) : []
	const selected = rows.filter((r) => ids.includes(r.placement))
	async function pull(placements: string[]) {
		if (busy || !catalog || !placements.length) return
		lock(true)
		warn('')
		try {
			const result = await call<Report>(session, {
				op: 'pull',
				workspace: catalog.workspace,
				project: catalog.project,
				ids: placements,
				revision: view.revision,
			})
			summary(result)
			show({ ...catalog, pending: result.pending })
			select([])
			refresh()
		} catch (e) {
			warn(typeof e === 'string' ? e : 'Не удалось импортировать работы.')
			refresh()
		} finally {
			lock(false)
		}
	}
	return (
		<Dialog
			title="Импорт из Higgsfield"
			close={() => {
				if (!busy) close()
			}}
		>
			<div className="library">
				{connection && <p>{connection.reason}</p>}
				{connection?.status.workspace && (
					<button
						onClick={() =>
							account('logout').then(status, () => warn('Не удалось выйти.'))
						}
					>
						Выйти
					</button>
				)}
				{error && <p role="alert">{error}</p>}
				{busy && <p role="status">{catalog ? 'Проверяем файлы…' : 'Читаем каталог…'}</p>}
				{catalog && !report && (
					<>
						<fieldset disabled={busy}>
							<label>
								Пространство
								<select
									value={workspace}
									onChange={(e) => {
										setWorkspace(e.target.value)
										setProject('')
										setFolder('')
										select([])
									}}
								>
									<option value="">Выберите пространство</option>
									<option value={catalog.workspace}>
										{catalog.workspace} · демо
									</option>
								</select>
							</label>
							<label>
								Проект
								<select
									disabled={!workspace}
									value={project}
									onChange={(e) => {
										setProject(e.target.value)
										setFolder('')
										select([])
									}}
								>
									<option value="">Выберите проект</option>
									<option>{catalog.project}</option>
								</select>
							</label>
							<label>
								Папка
								<select
									disabled={!project}
									value={folder}
									onChange={(e) => {
										setFolder(e.target.value)
										select([])
									}}
								>
									<option value="">Все папки</option>
									{[...new Set(catalog.rows.map((r) => r.folder))].map((f) => (
										<option key={f}>{f}</option>
									))}
								</select>
							</label>
						</fieldset>
						{project && (
							<>
								<div className="library-summary">
									<strong>
										Работ · {count(rows)}　Размещений · {rows.length}
									</strong>
									<button
										disabled={busy}
										onClick={() =>
											select(
												ids.length === rows.length
													? []
													: rows.map((r) => r.placement),
											)
										}
									>
										{ids.length === rows.length ? 'Снять выбор' : 'Выбрать все'}
									</button>
								</div>
								<div className="library-list">
									{rows.map((r) => (
										<label key={r.placement}>
											<input
												type="checkbox"
												disabled={busy}
												checked={ids.includes(r.placement)}
												onChange={(e) =>
													select(
														e.target.checked
															? [...ids, r.placement]
															: ids.filter((i) => i !== r.placement),
													)
												}
											/>
											<b>{r.result}</b> {r.folder}{' '}
											<small>{r.placement}</small>
										</label>
									))}
								</div>
								<p>
									Карточки попадут в «Материал» основной последовательности. Одна
									работа в двух папках даст одну карточку.
								</p>
							</>
						)}
					</>
				)}
				{report && (
					<div role="status" className="library-result">
						<strong>Добавлено · {report.added.length}</strong>
						<p>
							Уже в проекте · {report.existing}　Новых связей · {report.linked}
						</p>
					</div>
				)}
				{catalog && catalog.pending.length > 0 && (
					<>
						<p className="warning">
							Пропущенные размещения · {catalog.pending.join(', ')}
						</p>
						<button disabled={busy} onClick={() => pull(catalog.pending)}>
							Повторить пропущенные
						</button>
					</>
				)}
				<div className="actions">
					<button disabled={busy} onClick={close}>
						{report ? 'Готово' : 'Отмена'}
					</button>
					{!report && (
						<button
							disabled={busy || !ids.length}
							className="primary"
							onClick={() => pull(ids)}
						>
							Импортировать · {count(selected)}
						</button>
					)}
				</div>
			</div>
		</Dialog>
	)
}

export function Provenance({ session, item }: { session: string; item: string }) {
	const [value, set] = useState<Source | null>()
	useEffect(() => {
		let current = true
		call<Source | null>(session, { op: 'details', item }).then(
			(v) => {
				if (current) set(v)
			},
			() => {
				if (current) set(null)
			},
		)
		return () => {
			current = false
		}
	}, [item, session])
	if (!value) return null
	const { model, source, prompt } = value.details
	return (
		<details className="provenance">
			<summary>
				Higgsfield · демо · {value.result} ·{' '}
				{prompt ? 'Показать промпт' : 'Промпт недоступен'}
			</summary>
			{prompt && <p>{prompt}</p>}
			<small>
				Модель · {model ?? 'неизвестна'}　Источник · {source ?? 'неизвестен'}
			</small>
			{value.placements.map(([p, f, id]) => (
				<div key={id}>
					{value.workspace} / {p} / {f} · {id}
				</div>
			))}
		</details>
	)
}
