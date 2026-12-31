import { invoke } from '@tauri-apps/api/core'
import { useEffect, useState } from 'react'
import { client, desktop, examples, type Client, type Example, type View } from './bridge/client'
import { Workspace } from './Workspace'
import { Classic } from './import-classic/Classic'
import { Artwork } from './Artwork'

export function App({ api = client, native = desktop }: { api?: Client; native?: boolean }) {
	const [view, setView] = useState<View | null>(null)
	const [busy, setBusy] = useState(false)
	const [error, setError] = useState('')
	const [recent, setRecent] = useState<string | null>(null)
	useEffect(() => {
		if (desktop && !view)
			void invoke<string | null>('recent_project').then(setRecent, () => setRecent(null))
	}, [view])
	async function open(example?: Example, create = false, resume = false, restore = false) {
		setBusy(true)
		setError('')
		try {
			setView(await api.open(example, create, resume, restore))
		} catch (e) {
			setError(typeof e === 'string' ? e : 'Не удалось открыть проект. Попробуйте ещё раз.')
		} finally {
			setBusy(false)
		}
	}
	async function close() {
		if (!view) return
		try {
			await api.close(view)
			setView(null)
			setError('')
		} catch {
			setError('Не удалось закрыть проект.')
		}
	}
	return (
		<>
			<header>
				<div className="brand">
					<svg viewBox="0 0 30 28" fill="currentColor">
						<path d="M0 1h10v7H0zm13 0h17v7H13zM0 11h20v7H0zm23 0h7v7h-7zM0 21h6v7H0zm9 0h21v7H9z" />
					</svg>
					ImageGrid <span>Next</span>
				</div>
				{view ? (
					<button onClick={close}>← К проектам</button>
				) : (
					<span className="local">
						<i />
						Локальный режим
					</span>
				)}
			</header>
			{error && <div role="alert">{error}</div>}
			{busy ? (
				<div className="empty" role="status">
					Открываем проект…
				</div>
			) : view ? (
				<Workspace key={view.session} initial={view} api={api} />
			) : (
				<main className="home">
					<div className="title">
						<h1>Проекты</h1>
						{native && (
							<div className="actions">
								<button onClick={() => open()}>Открыть проект…</button>
								<Classic open={setView} />
								<button onClick={() => open(undefined, false, false, true)}>
									Восстановить историю…
								</button>
								<button className="primary" onClick={() => open(undefined, true)}>
									+ Новый проект
								</button>
							</div>
						)}
					</div>
					{recent && (
						<button onClick={() => open(undefined, false, true)}>
							Продолжить · {recent}
						</button>
					)}
					<h2>Примеры</h2>
					<div className="examples">
						{(['interview', 'posters'] as const).map((kind) => (
							<button key={kind} className="example" onClick={() => open(kind)}>
								<Artwork kind={kind} />
								<span className="caption">
									<strong>{examples[kind].title}</strong>
									<span>↗</span>
								</span>
								<span className="meta">
									{kind === 'interview'
										? '12 реплик  ·  Тизер и фильм'
										: '12 афиш  ·  Печать и экран'}
								</span>
							</button>
						))}
					</div>
					<p>
						Примеры открываются без сети. Изменения в них действуют до закрытия проекта.
					</p>
				</main>
			)}
		</>
	)
}
