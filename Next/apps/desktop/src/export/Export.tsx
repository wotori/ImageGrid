import { useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import type { View } from '../bridge/client'
import { Dialog } from '../Dialog'

type Preview = { count: number; missing: number; photos: number }
type Mode = 'list' | 'png' | 'originals' | 'portable' | 'history'
export function Export({ view, disabled }: { view: View; disabled: boolean }) {
	const [open, setOpen] = useState(false)
	const [mode, setMode] = useState<Mode>('list')
	const [name, setName] = useState('')
	const [preview, setPreview] = useState<Preview>()
	const [presentation, setPresentation] = useState(false)
	const [busy, setBusy] = useState('')
	const [error, setError] = useState('')
	const [complete, setComplete] = useState(false)
	const token = useRef('')
	const { session, revision, selection } = view
	const portable = mode === 'portable' || mode === 'history'
	const active = view.selections.find((s) => s.id === selection)
	useEffect(
		() => () => {
			const id = token.current
			token.current = ''
			if (id) void invoke('cancel_export', { session, token: id }).catch(() => {})
		},
		[session],
	)
	async function run<T>(cmd: string, args: object, ok: (value: T) => void) {
		if (token.current) return
		const id = crypto.randomUUID()
		token.current = id
		setBusy(cmd === 'export_preview' ? 'Проверяем оригиналы…' : 'Записываем копию…')
		setError('')
		try {
			const reply = await invoke<T>(cmd, { session, revision, token: id, ...args })
			if (token.current === id) ok(reply)
		} catch (e) {
			if (token.current === id)
				setError(
					typeof e === 'string'
						? e
						: 'Экспорт прерван. Проверьте проект и свободное место.',
				)
		} finally {
			if (token.current === id) {
				token.current = ''
				setBusy('')
			}
		}
	}
	function check(copy: boolean, history = false) {
		setName(history ? 'ImageGrid History' : copy ? 'ImageGrid Backup' : 'ImageGrid Final')
		setMode(history ? 'history' : copy ? 'portable' : 'list')
		setPresentation(false)
		setPreview(undefined)
		setComplete(false)
		setOpen(true)
		void run<Preview>('export_preview', { selection: copy ? null : selection }, setPreview)
	}
	async function close() {
		if (!token.current) {
			setOpen(false)
			return
		}
		const id = token.current
		setBusy('Отменяем…')
		try {
			if (
				(await invoke<boolean>('cancel_export', { session, token: id })) &&
				token.current === id
			)
				setBusy('Завершаем отмену…')
		} catch {
			if (token.current === id) setError('Не удалось подтвердить отмену. Дождитесь ответа.')
		}
	}
	function save() {
		const target =
			mode === 'history'
				? { kind: 'history', item: view.focus }
				: portable
					? { kind: 'portable' }
					: { kind: 'final', selection, format: mode, presentation }
		void run<boolean>('export_project', { target, name: name.trim() }, (done) => {
			if (done) setComplete(true)
			else setError('Папка не выбрана. Экспорт отменён.')
		})
	}
	const blocked = !preview || preview.missing > 0 || (!portable && !preview.count) || !name.trim()
	return (
		<>
			<button disabled={disabled} onClick={() => check(!selection)}>
				Экспорт…
			</button>
			{open && (
				<Dialog title="Экспорт проекта" close={close}>
					{complete ? (
						<>
							<p role="status">
								Готово · {name.trim()} · Карточек · {preview?.count}
							</p>
							<button className="primary" onClick={close}>
								Закрыть
							</button>
						</>
					) : (
						<>
							<div className="actions">
								<button
									aria-pressed={!portable}
									disabled={!selection || !!busy}
									onClick={() => check(false)}
								>
									Финал
								</button>
								<button
									disabled={!!busy}
									aria-pressed={mode === 'portable'}
									onClick={() => check(true)}
								>
									Копия проекта
								</button>
								<button
									disabled={!!busy || !view.focus}
									aria-pressed={mode === 'history'}
									onClick={() => check(true, true)}
								>
									История проекта
								</button>
							</div>
							<p>
								{mode === 'history' ? (
									'Личный архив со всеми оригиналами, промптами и заметками. История начинается с выбранной работы. Восстановление с главного экрана в новую папку. Серии останутся доступны только для просмотра.'
								) : portable ? (
									'Все отборы, история, заметки и оригиналы. Только для личного хранения.'
								) : (
									<>
										<strong>{active?.name} · Финал</strong> · вся лента без
										фильтров
									</>
								)}
							</p>
							{preview && (
								<p>
									Карточек · {preview.count}　Недоступных оригиналов ·{' '}
									{preview.missing}
								</p>
							)}
							{!!preview?.missing && (
								<p role="alert">
									Свяжите недоступные файлы заново перед экспортом.
								</p>
							)}
							{preview && !portable && !preview.count && (
								<p role="alert">В финале пока нет карточек.</p>
							)}
							{!portable && (
								<>
									<label>
										Содержимое
										<select
											disabled={!!busy}
											value={mode}
											onChange={(e) => setMode(e.target.value as Mode)}
										>
											<option value="list">Список JSON</option>
											<option value="png">
												Список и фотографии PNG без EXIF
											</option>
											<option value="originals">
												Список и оригиналы фотографий
											</option>
										</select>
									</label>
									{mode === 'originals' && (
										<p className="warning">
											Оригиналы могут содержать EXIF и координаты съёмки.
										</p>
									)}
									<label>
										<input
											disabled={!!busy}
											type="checkbox"
											checked={presentation}
											onChange={(e) => setPresentation(e.target.checked)}
										/>{' '}
										Использовать порядок показа
									</label>
									<small>
										По умолчанию сохраняется порядок исходника. Цитаты и
										интервалы входят в список. Проверьте содержимое перед
										отправкой.
									</small>
								</>
							)}
							<label>
								Новая папка
								<input
									disabled={!!busy}
									value={name}
									onChange={(e) => setName(e.target.value)}
									maxLength={100}
								/>
							</label>
							{busy && <p role="status">{busy}</p>}
							{error && <p role="alert">{error}</p>}
							<div className="actions">
								<button onClick={close}>{busy ? 'Прервать' : 'Закрыть'}</button>
								<button
									className="primary"
									disabled={!!busy || blocked}
									onClick={save}
								>
									Выбрать место…
								</button>
							</div>
						</>
					)}
				</Dialog>
			)}
		</>
	)
}
