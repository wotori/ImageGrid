import { useEffect, useRef, useState, type PointerEvent as ReactPointer } from 'react'
import { type View, names, ribbons } from '../../bridge/client'
import { api, message } from '../../studio/model'
import { Thumbnail } from '../../import/Thumbnail'
import { Dialog } from '../../Dialog'
import { Board, type Update } from './board'
import { limit, sameLayout, type Scene, type Piece, type Photo } from './model'
import './canvas.css'

const pageSize = 24
type Props = { view: View; finish: (item?: string, revision?: number) => void }
export function Canvas({ view, finish }: Props) {
	const ref = useRef<HTMLDialogElement>(null)
	const surface = useRef<HTMLCanvasElement>(null)
	const board = useRef<Board | null>(null)
	// Use pointer capture for internal moves. The desktop host also handles
	// native file drops and can intercept an HTML drag before it reaches us.
	const ghost = useRef<HTMLDivElement>(null)
	const dragging = useRef<{ pointer: number; x: number; y: number } | null>(null)
	const suppressClick = useRef(false)
	function cancelDrag() {
		dragging.current = null
		if (ghost.current) ghost.current.hidden = true
	}
	function drag(e: ReactPointer<HTMLButtonElement>, photo: Photo, end = false) {
		const d = dragging.current,
			tag = ghost.current
		if (!d || d.pointer !== e.pointerId || !tag) return
		const x = e.clientX,
			y = e.clientY
		if (Math.hypot(x - d.x, y - d.y) > 5) suppressClick.current = true
		if (suppressClick.current) {
			tag.textContent = photo.title
			tag.style.transform = 'translate(' + x + 'px,' + y + 'px)'
			tag.hidden = false
			if (end && document.elementFromPoint(x, y) === surface.current && board.current) {
				board.current.add([photo], board.current.point(e))
				surface.current?.focus({ preventScroll: true })
			}
		}
		if (end) cancelDrag()
	}
	const [state, setState] = useState<Update>()
	const [focused, setFocused] = useState<Photo>()
	const [page, setPage] = useState<Photo[]>([])
	const [loading, setLoading] = useState(true)
	const [ribbon, choose] = useState('all')
	const [offset, setOffset] = useState(0)
	const [error, setError] = useState('')
	const [failed, setFailed] = useState('')
	const [saving, setSaving] = useState(false)
	const [note, setNote] = useState<{ text: string; editing?: Piece }>()
	const [confirm, ask] = useState(false)
	const [hidden, hide] = useState(false)
	const rev = useRef(view.revision)
	const dirty = useRef<Piece[] | null>(null)
	const writing = useRef(false)
	const { session, selection } = view
	const call = <T,>(op: string, args: object = {}) => api<T>(session, op, { selection, ...args })
	// Pointer moves are rendered locally. Coalesce successive completed edits
	// while a previous SQLite revision is being acknowledged.
	async function flush() {
		if (writing.current) return
		writing.current = true
		setSaving(true)
		setFailed('')
		try {
			while (dirty.current) {
				const nodes = dirty.current
				try {
					rev.current = await call<number>('save_canvas', {
						revision: rev.current,
						nodes,
					})
				} catch (e) {
					// The write may already have committed before the IPC reply was lost.
					const actual = await call<Scene>('canvas').catch(() => undefined)
					if (!actual || !sameLayout(actual.nodes, nodes)) throw e
					rev.current = actual.revision
				}
				if (dirty.current === nodes) dirty.current = null
			}
		} catch (e) {
			setFailed(message(e))
		} finally {
			writing.current = false
			setSaving(false)
		}
	}
	function leave(item?: string) {
		if (writing.current) return
		if (dirty.current) {
			ask(true)
			return
		}
		finish(item, rev.current)
	}
	useEffect(() => {
		const el = ref.current!
		el.showModal()
		let live = true
		void call<Scene>('canvas')
			.then((scene) => {
				if (!live) return
				rev.current = scene.revision
				setFocused(scene.photos.find((a) => a.item === scene.focus))
				board.current = new Board(surface.current!, session, scene, setState, (nodes) => {
					dirty.current = nodes
					void flush()
				})
			})
			.catch((e) => {
				if (live) setError(message(e))
			})
		return () => {
			live = false
			board.current?.dispose()
			el.close()
		}
	}, [session, selection])
	useEffect(() => {
		let live = true
		setLoading(true)
		setPage([])
		void call<Photo[]>('canvas_shelf', { ribbon, offset })
			.then((photos) => {
				if (live) setPage(photos)
			})
			.catch((e) => {
				if (live) setError(message(e))
			})
			.finally(() => {
				if (live) setLoading(false)
			})
		return () => {
			live = false
		}
	}, [session, selection, ribbon, offset])
	useEffect(() => {
		const press = (e: KeyboardEvent) => {
			if (
				e.isComposing ||
				e.defaultPrevented ||
				note ||
				confirm ||
				e.target instanceof HTMLSelectElement ||
				e.target instanceof HTMLTextAreaElement
			)
				return
			if (dragging.current) {
				if (e.key === 'Escape') {
					suppressClick.current = true
					cancelDrag()
				}
				e.preventDefault()
				return
			}
			if (e.code === 'Space' && e.target instanceof HTMLButtonElement) {
				board.current?.keydown(e)
				return
			}
			if (board.current?.keydown(e)) e.preventDefault()
		}
		const release = (e: KeyboardEvent) => board.current?.keyup(e)
		window.addEventListener('blur', cancelDrag)
		window.addEventListener('keydown', press)
		window.addEventListener('keyup', release)
		return () => {
			window.removeEventListener('blur', cancelDrag)
			window.removeEventListener('keydown', press)
			window.removeEventListener('keyup', release)
		}
	}, [note, confirm])
	const nodes = state?.nodes ?? []
	const active = state?.active ?? []
	const one = active.length === 1 ? active[0] : undefined
	const placed = new Set(
		nodes.flatMap((a) => (a.content.kind === 'photo' ? [a.content.item] : [])),
	)
	const grouped =
		active.length > 1 && !!active[0].group && active.every((n) => n.group === active[0].group)
	const photos = page.slice(0, pageSize)
	const fresh = photos.filter((p) => !placed.has(p.item))
	const full = nodes.length >= limit
	const selected =
		one?.content.kind === 'photo' ? board.current?.photos.get(one.content.item) : undefined
	return (
		<dialog
			aria-modal="true"
			aria-label="Холст"
			className="ig-canvas"
			ref={ref}
			onCancel={(e) => {
				if (e.target !== e.currentTarget) return
				e.preventDefault()
				leave()
			}}
		>
			<div ref={ghost} className="cv-ghost" hidden aria-hidden="true" />
			<div className="cv-top">
				<button onClick={() => leave()} disabled={saving}>
					← К лентам
				</button>
				<strong>
					{view.selections.find((s) => s.id === selection)?.name} <span> / Холст</span>
				</strong>
				<span className="cv-status" role="status">
					{failed
						? 'Ошибка записи'
						: saving
							? 'Сохранение…'
							: state
								? 'На диске'
								: 'Открываем…'}{' '}
					· {nodes.length} / {limit}
				</span>
				<button
					disabled={!state?.canUndo}
					aria-label="Отменить на холсте"
					title="Отменить ⌘Z"
					onClick={() => board.current?.history()}
				>
					↶
				</button>
				<button
					disabled={!state?.canRedo}
					aria-label="Повторить на холсте"
					title="Повторить ⇧⌘Z"
					onClick={() => board.current?.history(true)}
				>
					↷
				</button>
				<button disabled={!state || full} onClick={() => setNote({ text: '' })}>
					＋ Заметка
				</button>
				<button onClick={() => board.current?.pack()} disabled={nodes.length < 2}>
					{active.length > 1 ? 'Выровнять выбранное' : 'Выровнять все'}
				</button>
			</div>
			{(failed || error) && (
				<div className="cv-error" role="alert">
					{failed || error}
					{failed && (
						<>
							<button onClick={flush}>Повторить запись</button>
							<button onClick={() => ask(true)}>Выйти без сохранения</button>
						</>
					)}
				</div>
			)}
			<div className="cv-body">
				{!hidden && (
					<section aria-label="Изображения отбора" className="cv-shelf">
						<div className="cv-line">
							<b>Из отбора</b>
							<button
								title="Скрыть панель"
								aria-label="Скрыть панель"
								onClick={() => hide(true)}
							>
								‹
							</button>
						</div>
						<select
							aria-label="Лента холста"
							value={ribbon}
							onChange={(e) => {
								choose(e.target.value)
								setOffset(0)
							}}
						>
							<option value="all">Все ленты</option>
							{ribbons.map((r, i) => (
								<option key={r} value={r}>
									{names[i]}
								</option>
							))}
						</select>
						{focused && (
							<button
								className="cv-current"
								disabled={!state || (full && !placed.has(focused.item))}
								onClick={() => board.current?.add([focused])}
							>
								{placed.has(focused.item) ? 'Найти' : 'Добавить'} · {focused.title}
							</button>
						)}
						<div className="cv-grid">
							{photos.map((p) => (
								<button
									draggable={false}
									key={p.item}
									aria-label={'На холст · ' + p.title}
									disabled={!state || (full && !placed.has(p.item))}
									title={p.title}
									onDragStart={(e) => e.preventDefault()}
									onPointerDown={(e) => {
										if (e.button !== 0 || !e.isPrimary) return
										suppressClick.current = false
										dragging.current = {
											pointer: e.pointerId,
											x: e.clientX,
											y: e.clientY,
										}
										e.currentTarget.setPointerCapture(e.pointerId)
									}}
									onPointerMove={(e) => drag(e, p)}
									onPointerUp={(e) => drag(e, p, true)}
									onPointerCancel={cancelDrag}
									onLostPointerCapture={cancelDrag}
									onClick={(e) => {
										if (!e.detail || !suppressClick.current)
											board.current?.add([p])
									}}
								>
									<Thumbnail session={session} item={p.item} />
									<span>
										{placed.has(p.item)
											? '✓ '
											: p.ribbon === 'final'
												? '★ '
												: ''}
										{p.title}
									</span>
								</button>
							))}
							{!loading && !photos.length && (
								<p>В этой ленте пока нет изображений.</p>
							)}
						</div>
						{(offset > 0 || page.length > pageSize) && (
							<div className="cv-line">
								<button
									disabled={!offset || loading}
									onClick={() => setOffset(offset - pageSize)}
								>
									Назад
								</button>
								<span>{offset / pageSize + 1}</span>
								<button
									disabled={page.length <= pageSize || loading}
									onClick={() => setOffset(offset + pageSize)}
								>
									Далее
								</button>
							</div>
						)}
						<button
							className="cv-add"
							disabled={!state || !fresh.length || full}
							onClick={() => board.current?.add(photos)}
						>
							{full
								? 'Холст заполнен'
								: fresh.length
									? 'Добавить · ' + Math.min(fresh.length, limit - nodes.length)
									: loading
										? 'Загрузка…'
										: photos.length
											? 'Всё на холсте'
											: 'Нет снимков'}
						</button>
					</section>
				)}
				<section className="cv-stage">
					<canvas
						tabIndex={0}
						ref={surface}
						aria-label="Рабочая область холста"
						onPointerDown={(e) => board.current?.down(e.nativeEvent)}
						onPointerMove={(e) => board.current?.move(e.nativeEvent)}
						onPointerUp={(e) => board.current?.up(e.nativeEvent)}
						onPointerCancel={() => board.current?.cancel()}
						onLostPointerCapture={() => board.current?.cancel()}
						onDoubleClick={(e) => board.current?.double(e.nativeEvent)}
					/>
					{hidden && (
						<button className="cv-show" onClick={() => hide(false)}>
							Из отбора ›
						</button>
					)}
					{!nodes.length && state && (
						<div className="cv-intro">
							<b>Соберите доску референсов</b>
							<span>Перетащите снимок из ленты или добавьте заметку</span>
						</div>
					)}
					{!!active.length && (
						<div className="cv-actions">
							<span>
								{selected?.title ??
									(one ? 'Заметка' : 'Выбрано · ' + active.length)}
							</span>
							{selected && (
								<button disabled={saving} onClick={() => leave(selected.item)}>
									В ленте ↗
								</button>
							)}
							{one?.content.kind === 'note' && (
								<button
									onClick={() =>
										one.content.kind === 'note' &&
										setNote({ text: one.content.text, editing: one })
									}
								>
									Редактировать
								</button>
							)}
							{active.length > 1 && (
								<button onClick={() => board.current?.group(grouped)}>
									{grouped ? 'Разгруппировать' : 'Сгруппировать'}
								</button>
							)}
							{!!active.some((a) => a.content.kind === 'photo') && (
								<button onClick={() => board.current?.turn()}>Повернуть</button>
							)}
							<button onClick={() => board.current?.front()}>Вперёд</button>
							<button onClick={() => board.current?.remove()}>Снять с холста</button>
						</div>
					)}
					<div className="cv-dock">
						<span>
							Shift · выделить несколько　/　Пробел · двигать холст　/　F · вписать
						</span>
						<div className="cv-zoom">
							<button aria-label="Уменьшить" onClick={() => board.current?.zoom(0.8)}>
								−
							</button>
							<output>{state?.zoom ?? 100}%</output>
							<button
								aria-label="Увеличить"
								onClick={() => board.current?.zoom(1.25)}
							>
								＋
							</button>
							<button onClick={() => board.current?.fit()}>Вписать всё</button>
						</div>
					</div>
				</section>
			</div>
			{note && (
				<Dialog title="Заметка на холсте" close={() => setNote(undefined)}>
					<textarea
						autoFocus
						aria-label="Текст заметки"
						maxLength={400}
						rows={5}
						value={note.text}
						onChange={(e) => setNote({ ...note, text: e.target.value })}
					/>
					<div className="actions">
						<button onClick={() => setNote(undefined)}>Отменить</button>
						<button
							className="primary"
							disabled={!note.text.trim()}
							onClick={() => {
								board.current?.note(note.text.trim(), note.editing)
								setNote(undefined)
							}}
						>
							Готово
						</button>
					</div>
				</Dialog>
			)}
			{confirm && (
				<Dialog title="Закрыть без сохранения?" close={() => ask(false)}>
					<p>
						Последние изменения холста не записаны. Сохранённая версия останется на
						диске.
					</p>
					<div className="actions">
						<button onClick={() => ask(false)}>Остаться</button>
						<button onClick={() => finish()}>Закрыть без сохранения</button>
					</div>
				</Dialog>
			)}
		</dialog>
	)
}
