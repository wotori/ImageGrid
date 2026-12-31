import { useRef, useState } from 'react'
import { Provenance } from './features/import-higgsfield/Library'
import { Canvas } from './features/canvas/Canvas'
import { Studio } from './studio/Studio'
import { Export } from './export/Export'
import { Annotations } from './annotations/Annotations'
import { defaults, type Options } from './bridge/client'
import { Selections } from './selections/Selections'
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
	const [panel, show] = useState<'studio' | 'canvas' | null>(null)
	const Panel = panel === 'canvas' ? Canvas : Studio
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
	const [isolated, setIsolated] = useState(false)
	const [failed, setFailed] = useState<[Action, string | null, number, Options] | null>(null)
	const busy = useRef(false)
	const ticket = useRef(0)
	async function send(
		action: Action,
		selection = view.selection,
		offset = view.offset,
		options = selection !== view.selection || action.op === 'create_selection'
			? defaults
			: (view.options ?? defaults),
	) {
		if (busy.current) return
		busy.current = true
		setFailed(null)
		setMessage('')
		const seq = ++ticket.current
		setPending(true)
		try {
			const reply = await api.request({ ...view, options }, action, selection, offset)
			if (seq !== ticket.current) return
			if (!accepts(view, reply)) throw new Error('Unconfirmed command')
			if (reply.selection !== view.selection) {
				setOrigin(null)
				setIsolated(false)
			}
			setView({ ...reply, options })
			setMessage(
				reply.conflict
					? 'Проект изменился в другом окне. Отбор обновлён, повторите действие.'
					: '',
			)
		} catch (e) {
			if (seq === ticket.current) setFailed([action, selection, offset, options])
			if (seq === ticket.current)
				setMessage(typeof e === 'string' ? e : 'Действие не выполнено. Обновите отбор.')
		} finally {
			busy.current = false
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
		void send({ op: 'focus', revision: view.revision, item: id }, view.selection, 0, {
			...(view.options ?? defaults),
			tag: '',
		})
	}
	function back() {
		if (origin) void focus(origin)
		setOrigin(null)
	}
	useKeys((event) => {
		if (!view.selection) return false
		const code = event.code || event.key
		const mod = event.metaKey || event.ctrlKey
		const undo = mod
			? code === 'KeyZ' || code === 'KeyY'
			: code === 'KeyU' || /^[uUуУ]$/.test(code)
		const step =
			event.shiftKey && !mod ? (code === 'ArrowUp' ? 1 : code === 'ArrowDown' ? -1 : 0) : 0
		if (undo || step || code === 'F2') {
			if (pending || event.repeat) return true
			if (undo) void edit({ op: event.shiftKey || code === 'KeyY' ? 'redo' : 'undo' })
			else if (step && selected) {
				const target = ribbons[ribbons.findIndex((r) => r === selected.ribbon) + step]
				if (target) void edit({ op: 'move', item: selected.id, target })
			} else if (code === 'F2' && selected) setIsolated(!isolated)
			return true
		}
		if (pending || mod || event.shiftKey) return false
		if (code === 'Escape' && isolated) {
			setIsolated(false)
			return true
		}
		if (!lane) return false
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
				<Selections view={view} send={send} pending={pending} />
			</div>
			{!view.example && (
				<Inputs key={view.session} view={view} refresh={() => send({ op: 'state' })} />
			)}
			<div className="toolbar">
				<span>
					{pending
						? 'Сохранение…'
						: failed
							? 'Ошибка записи'
							: view.example
								? 'Пример'
								: 'На диске'}{' '}
					· Карточек · {view.count}
				</span>
				{!view.example && (
					<Export
						key={view.session + view.revision}
						view={view}
						disabled={pending || !!failed}
					/>
				)}
				{view.selection && !view.example && (
					<button
						className="primary"
						disabled={pending || !!failed}
						onClick={() => show('studio')}
					>
						Визуальный проект
					</button>
				)}
				{view.selection && !view.example && (
					<button disabled={pending || !!failed} onClick={() => show('canvas')}>
						Холст
					</button>
				)}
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
				{selected && (
					<button aria-pressed={isolated} onClick={() => setIsolated(!isolated)}>
						{isolated ? 'Все ленты · Esc' : 'Одна лента · F2'}
					</button>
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
			{message && (
				<div role="alert">
					{message}{' '}
					{failed && <button onClick={() => send(...failed)}>Повторить действие</button>}
				</div>
			)}
			<div className="tools">
				{view.selection && view.count > 0 && (
					<Annotations
						key={view.selection}
						card={selected}
						lane={lane}
						pending={pending}
						options={view.options ?? defaults}
						apply={(opt) => send({ op: 'state' }, view.selection, 0, opt)}
						edit={edit}
					/>
				)}
				{view.selection && selected && (
					<Context
						board={board}
						go={source}
						back={origin ? back : undefined}
						pending={pending}
					/>
				)}
			</div>
			{!view.example && selected && (
				<Provenance
					key={selected.id + '/' + view.revision}
					session={view.session}
					item={selected.id}
				/>
			)}
			{view.options?.tag && !selected ? (
				<p role="status">Нет карточек с тегом «{view.options.tag}»</p>
			) : view.count ? (
				[...board.lanes]
					.reverse()
					.filter((row) => !isolated || !selected || row.ribbon === selected.ribbon)
					.map((row) => (
						<Ribbon
							key={row.ribbon}
							name={names[ribbons.findIndex((r) => r === row.ribbon)]}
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
			{panel && (
				<Panel
					view={view}
					finish={(item, revision) => {
						show(null)
						if (item && revision !== undefined) {
							setOrigin(null)
							setIsolated(false)
							void send({ op: 'reveal', revision, item }, view.selection, 0, defaults)
						} else void send({ op: 'state' })
					}}
				/>
			)}
		</main>
	)
}
