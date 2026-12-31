import { invoke } from '@tauri-apps/api/core'
import { useState } from 'react'
import { Dialog } from '../Dialog'
import type { View } from '../bridge/client'

type Choice = { key: string; dates: string[] }
type Preview = {
	ticket: string
	items: number
	groups: number
	ribbons: number
	collections: number
	missing: string[]
	warnings: string[]
	folded: boolean
}
const command = <T,>(action: object) => invoke<T>('classic', { action })
function label(date: string) {
	if (date === 'root') return 'Снимок без даты'
	return (
		date.slice(6, 8) +
		'.' +
		date.slice(4, 6) +
		'.' +
		date.slice(0, 4) +
		' · ' +
		date.slice(8, 10) +
		':' +
		date.slice(10, 12) +
		':' +
		date.slice(12, 14) +
		(date.length === 17 ? '.' + date.slice(14) : '')
	)
}
export function Classic({ open }: { open: (v: View) => void }) {
	const [choice, choose] = useState<Choice>()
	const [date, select] = useState('')
	const [preview, show] = useState<Preview>()
	const [error, warn] = useState('')
	const [busy, lock] = useState(false)
	const [visible, toggle] = useState(false)
	function close() {
		if (busy) return
		if (choice) void command({ op: 'cancel', key: choice.key }).catch(() => {})
		choose(undefined)
		select('')
		show(undefined)
		warn('')
		toggle(false)
	}
	async function run(op: 'pick' | 'preview' | 'commit', value = '') {
		lock(true)
		warn('')
		toggle(true)
		try {
			if (op === 'pick') {
				const source = await command<Choice | null>({ op })
				if (source) choose(source)
				else toggle(false)
			} else if (op === 'preview') {
				select(value)
				show(undefined)
				if (value) show(await command<Preview>({ op, key: choice!.key, date: value }))
			} else {
				const view = await command<View | null>({
					op,
					key: choice!.key,
					ticket: preview!.ticket,
				})
				if (view) open(view)
			}
		} catch (e) {
			if (op === 'commit') {
				show(undefined)
				select('')
				choose(undefined)
			}
			warn(typeof e === 'string' ? e : 'Не удалось прочитать архив.')
		} finally {
			lock(false)
		}
	}
	return (
		<>
			<button onClick={() => run('pick')}>Импорт Classic…</button>
			{visible && (
				<Dialog title="Архив Classic 3.1" close={close}>
					<p>Оригиналы останутся на месте. Для копии будет создан новый проект Next.</p>
					{choice && (
						<label>
							Снимок
							<select
								disabled={busy}
								aria-label="Снимок"
								value={date}
								onChange={(e) => run('preview', e.target.value)}
							>
								<option value="">Выберите дату…</option>
								{choice.dates.map((d) => (
									<option key={d} value={d}>
										{label(d)}
									</option>
								))}
							</select>
						</label>
					)}
					{busy && <p role="status">Работа с архивом…</p>}
					{error && (
						<p role="alert">
							{error} {choice ? 'Попробуйте более ранний снимок.' : ''}
						</p>
					)}
					{preview && (
						<>
							<p>
								<strong>
									Карточек · {preview.items}　Лент · {preview.ribbons}　Коллекций
									· {preview.collections}
								</strong>
							</p>
							<p>
								Перенесём порядок, фокус, теги, отметки, закладки и повороты.
								Коллекции станут отдельными отборами.
							</p>
							<p>
								Групп · {preview.groups}. Скрытые кадры появятся в материале.
								Исходная раскладка сохранится отдельно.
							</p>
							{preview.folded && (
								<p className="warning">Средние ленты объединятся в «Кандидаты».</p>
							)}
							{preview.missing.length > 0 && (
								<p className="warning">
									Без оригинала · {preview.missing.length} ·{' '}
									{preview.missing.slice(0, 8).join(', ')}
								</p>
							)}
							{preview.warnings.length > 0 && (
								<p className="warning">
									Не переносим · {preview.warnings.slice(0, 12).join(', ')}
								</p>
							)}
						</>
					)}
					<div className="actions">
						<button disabled={busy} onClick={close}>
							Отмена
						</button>
						{choice ? (
							<button
								disabled={busy || !preview}
								className="primary"
								onClick={() => run('commit')}
							>
								Выбрать место для копии…
							</button>
						) : (
							<button disabled={busy} onClick={() => run('pick')}>
								Выбрать архив…
							</button>
						)}
					</div>
				</Dialog>
			)}
		</>
	)
}
