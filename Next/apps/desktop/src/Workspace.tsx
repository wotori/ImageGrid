import { useRef, useState } from 'react'
import { Inputs } from './import/Inputs'

import { invoke } from '@tauri-apps/api/core'
import { Ribbon } from './ribbons/Ribbon'
import { localBoard, direction } from './context/navigation'
import { Context } from './context/Context'
import { useKeys } from './shortcuts/keys'
import {
	accepts,
	names,
	ribbons,
	type View,
	type Client,
	type Action,
	type Edit,
} from './bridge/client'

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
	const [zoom, setZoom] = useState(214)
	const [origin, setOrigin] = useState<string | null>(null)
	const board = view.board ?? localBoard(view)
	const cards = new Map(view.cards.map((c) => [c.id, c]))
	const selected = view.focus ? cards.get(view.focus) : undefined
	const lane = board.lanes.find((l) => l.ribbon === selected?.ribbon)
	function source(id: string) {
		if (!origin) setOrigin(view.focus)
		void focus(id)
	}
	function back() {
		if (origin) void focus(origin)
		setOrigin(null)
	}
	useKeys((event) => {
		if (pending || !lane || !view.selection || event.metaKey || event.ctrlKey || event.shiftKey)
			return false
		const code = event.code || event.key
		if (code === 'Escape' && origin) {
			back()
			return true
		}
		if (code === 'BracketLeft' || code === 'BracketRight') {
			const id = board.source[code === 'BracketLeft' ? 0 : 1]
			if (id) source(id)
			return true
		}
		const target =
			code === 'Home'
				? lane.first
				: code === 'End'
					? lane.last
					: code === 'ArrowLeft'
						? direction(lane, view.focus, -1)
						: code === 'ArrowRight'
							? direction(lane, view.focus, 1)
							: false
		if (target === false) return false
		if (target) void focus(target)
		return true
	})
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
							onClick={() => {
								setOrigin(null)
								void focus(null, s.id)
							}}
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
				<label className="zoom">
					Масштаб{' '}
					<input
						type="range"
						min="150"
						max="310"
						value={zoom}
						onChange={(e) => setZoom(Number(e.target.value))}
					/>
				</label>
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
			{view.selection && view.count > 0 && (
				<Context
					board={board}
					go={source}
					back={origin ? back : undefined}
					pending={pending}
				/>
			)}
			{view.count ? (
				[...board.lanes]
					.reverse()
					.map((row, i) => (
						<Ribbon
							key={row.ribbon}
							name={names[2 - i]}
							view={view}
							cards={cards}
							lane={row}
							size={zoom}
							version={version}
							pending={pending}
							go={focus}
						/>
					))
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
