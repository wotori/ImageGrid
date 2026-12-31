import { Library } from '../features/import-higgsfield/Library'
import { Channel, invoke } from '@tauri-apps/api/core'
import { useEffect, useRef, useState } from 'react'
import type { View } from '../bridge/client'

interface Preview {
	session: string
	token: string
	new_items: number
	repeated: number
	skipped: number
	unsupported: number
	unsupported_names: string[]
	files: string[]
}
type Choice = 'folder' | 'files' | 'drop'

export function Inputs({ view, refresh }: { view: View; refresh: () => void }) {
	const { session } = view
	const [preview, setPreview] = useState<Preview | null>(null)
	const [status, setStatus] = useState('')
	const [message, setMessage] = useState('')
	const [error, setError] = useState('')
	const locked = useRef(false)
	const committing = useRef(false)
	const epoch = useRef(0)

	function failed(e: unknown) {
		setError(typeof e === 'string' ? e : 'Файлы недоступны. Выберите их ещё раз.')
	}
	async function choose(choice: Choice) {
		if (locked.current) return
		locked.current = true
		const seq = ++epoch.current
		setStatus('Проверяем файлы…')
		setError('')
		setMessage('')
		try {
			const data = await invoke<Preview | null>('choose_inputs', { session, choice })
			if (seq !== epoch.current) return
			if (data && data.session === session) {
				setPreview(data)
				setMessage('')
				setError('')
			} else locked.current = false
		} catch (e) {
			if (seq === epoch.current) {
				failed(e)
				locked.current = false
			}
		} finally {
			if (seq === epoch.current) setStatus('')
		}
	}
	useEffect(() => {
		let active = true
		const ready = new Channel<null>(() => {
			if (active && !locked.current) void choose('drop')
		})
		void invoke('watch_drop', { session, ready }).catch((e) => {
			if (active) failed(e)
		})
		return () => {
			active = false
			epoch.current++
		}
	}, [session])
	async function cancel() {
		try {
			await invoke('cancel_import', { session })
			// An in-flight confirmation returns its definitive outcome, even if it
			// already reached the commit boundary when the user requested cancel.
			if (committing.current) return
			epoch.current++
			setPreview(null)
			setStatus('')
			locked.current = false
		} catch (e) {
			failed(e)
		}
	}
	async function confirm() {
		if (!preview || status || committing.current) return
		committing.current = true
		const seq = ++epoch.current
		setStatus('Импортируем…')
		try {
			const count = await invoke<number>('confirm_import', { session, token: preview.token })
			if (seq === epoch.current) {
				setMessage('Добавлено карточек — ' + count)
				refresh()
			}
		} catch (e) {
			if (seq === epoch.current) failed(e)
		} finally {
			committing.current = false
			if (seq === epoch.current) {
				locked.current = false
				setPreview(null)
				setStatus('')
			}
		}
	}
	return (
		<div className="inputs">
			<button
				className="primary"
				disabled={!!status || !!preview}
				onClick={() => choose('files')}
			>
				+ Файлы…
			</button>
			<button disabled={!!status || !!preview} onClick={() => choose('folder')}>
				Папка…
			</button>
			<Library view={view} disabled={!!status || !!preview} refresh={refresh} />
			<span>Или перетащите сюда JPEG, PNG и JSON</span>
			{message && <strong role="status">{message}</strong>}
			{error && <div role="alert">{error}</div>}
			{(status || preview) && (
				<div className="shade">
					<div role="dialog" aria-modal="true" aria-label="Импорт" className="preview">
						<h2>{status || 'Проверка импорта'}</h2>
						{preview && (
							<>
								<p>
									Новых карточек — {preview.new_items} · Повторных —{' '}
									{preview.repeated}
								</p>
								<p>
									Неподдерживаемых файлов — {preview.unsupported} · Пропущено —{' '}
									{preview.skipped}
								</p>
								<ul>
									{preview.files.map((file, i) => (
										<li key={i}>{file}</li>
									))}
									{preview.unsupported_names.map((name, i) => (
										<li className="unsupported" key={'bad' + i}>
											{name} · пропущен
										</li>
									))}
								</ul>
								{(preview.files.length === 32 ||
									preview.unsupported_names.length === 32) && (
									<p>Показаны первые 32 имени каждой группы.</p>
								)}
							</>
						)}
						<div className="actions">
							<button onClick={cancel}>Отмена</button>
							{preview && (
								<button
									className="primary"
									disabled={!!status || !preview.new_items}
									onClick={confirm}
								>
									Импортировать
								</button>
							)}
						</div>
					</div>
				</div>
			)}
		</div>
	)
}
