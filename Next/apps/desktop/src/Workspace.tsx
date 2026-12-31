import { useRef, useState } from 'react'
import { Inputs } from './import/Inputs'
import { Thumbnail } from './import/Thumbnail'
import { invoke } from '@tauri-apps/api/core'
import { Artwork } from './Artwork'
import {
	accepts,
	names,
	ribbons,
	type View,
	type Client,
	type Action,
	type Edit,
} from './bridge/client'

function time(ms: number) {
	const minutes = Math.floor(ms / 60000)
	const seconds = ((ms % 60000) / 1000).toFixed(3).replace(/\.000$/, '')
	return String(minutes).padStart(2, '0') + ':' + (ms % 60000 < 10000 ? '0' : '') + seconds
}
export function Workspace({ initial, api }: { initial: View; api: Client }) {
	const [view, setView] = useState(initial)
	const [message, setMessage] = useState('')
	const [pending, setPending] = useState(false)
	const [version, setVersion] = useState(0)
	async function relink(item: string) {
		setPending(true)
		try {
			if (await invoke<boolean>('relink', { session: view.session, item })) {
				setVersion((v) => v + 1)
				setMessage('Содержимое проверено. Оригинал доступен.')
			}
		} catch (e) {
			setMessage(typeof e === 'string' ? e : 'Файл не совпадает с исходным.')
		} finally {
			setPending(false)
		}
	}
	const ticket = useRef(0)
	async function send(action: Action, selection = view.selection, offset = view.offset) {
		const seq = ++ticket.current
		setPending(true)
		try {
			const reply = await api.request(view, action, selection, offset)
			if (seq !== ticket.current || !accepts(view, reply)) return
			setView(reply)
			setMessage(
				reply.conflict
					? 'Проект изменился в другом окне. Отбор обновлён, повторите действие.'
					: '',
			)
		} catch (e) {
			if (seq === ticket.current)
				setMessage(typeof e === 'string' ? e : 'Действие не выполнено. Обновите отбор.')
		} finally {
			if (seq === ticket.current) setPending(false)
		}
	}
	const edit = (edit: Edit) =>
		send({ op: 'edit', revision: view.revision, id: crypto.randomUUID(), edit })
	const focus = (item: string | null, selection = view.selection) =>
		send({ op: 'focus', revision: view.revision, item }, selection)
	const selected = view.cards.find((c) => c.id === view.focus)
	return (
		<main className="workspace">
			<div className="title">
				<h1>{view.title}</h1>
				<div className="actions">
					{view.selections.map((s) => (
						<button
							key={s.id}
							aria-pressed={view.selection === s.id}
							disabled={pending}
							onClick={() => focus(null, s.id)}
						>
							{s.name}
						</button>
					))}
					{!view.selection && (
						<button
							className="primary"
							disabled={pending}
							onClick={() =>
								send({ op: 'create_selection', revision: view.revision })
							}
						>
							Создать отбор
						</button>
					)}
				</div>
			</div>
			{!view.example && (
				<Inputs key={view.session} view={view} refresh={() => send({ op: 'state' })} />
			)}
			<div className="toolbar">
				<span>
					{view.example ? 'Пример' : pending ? 'Сохранение…' : 'На диске'} · {view.count}{' '}
					карточек
				</span>
				{view.count > 60 && (
					<>
						<button
							disabled={pending || view.offset === 0}
							onClick={() => send({ op: 'window' }, view.selection, view.offset - 60)}
						>
							←
						</button>
						{view.offset + 1}–{view.offset + view.cards.length}
						<button
							disabled={pending || view.offset + 60 >= view.count}
							onClick={() => send({ op: 'window' }, view.selection, view.offset + 60)}
						>
							→
						</button>
					</>
				)}
				<button onClick={() => send({ op: 'state' })} disabled={pending}>
					Обновить
				</button>
				{view.selection && (
					<>
						<button onClick={() => edit({ op: 'undo' })} disabled={pending}>
							↶ Отменить
						</button>
						<button onClick={() => edit({ op: 'redo' })} disabled={pending}>
							↷ Повторить
						</button>
					</>
				)}
			</div>
			{message && <div role="alert">{message}</div>}
			{view.count ? (
				[...ribbons].reverse().map((r, i) => {
					const cards = view.cards.filter((c) => c.ribbon === r)
					return (
						<section key={r}>
							<h2>
								{names[2 - i]} <small>{cards.length}</small>
							</h2>
							<div className="strip">
								{cards.map((c) => (
									<button
										key={c.id}
										className="card"
										disabled={pending || !view.selection}
										aria-pressed={c.id === view.focus}
										onClick={() => focus(c.id)}
									>
										{c.text ? (
											<>
												<span className="time">
													{time(c.startMs!)} – {time(c.endMs!)}
												</span>
												<span className="quote">{c.text}</span>
											</>
										) : view.example ? (
											<Artwork kind="posters" variant={Number(c.id)} />
										) : (
											<Thumbnail
												key={view.session + c.id + version}
												session={view.session}
												item={c.id}
											/>
										)}
										<b>
											<small>
												{c.id.startsWith('photo-')
													? c.id.slice(6, 12)
													: c.id.slice(0, 8)}
											</small>
											{c.title}
										</b>
									</button>
								))}
								{!cards.length && (
									<span className="placeholder">
										Нет карточек на этой странице
									</span>
								)}
							</div>
						</section>
					)
				})
			) : (
				<p className="empty">В проекте пока нет карточек</p>
			)}
			{selected && (
				<footer>
					<span title={selected.text ?? selected.title}>{selected.title}</span>
					{!view.example && (
						<button disabled={pending} onClick={() => relink(selected.id)}>
							Связать файл…
						</button>
					)}
					{ribbons.map((r, i) => (
						<button
							key={r}
							onClick={() => edit({ op: 'move', item: selected.id, target: r })}
							disabled={pending || selected.ribbon === r}
						>
							{names[i]}
						</button>
					))}
				</footer>
			)}
		</main>
	)
}
