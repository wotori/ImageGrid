import { useEffect, useRef, useState } from 'react'
import { Thumbnail } from '../import/Thumbnail'
import { names, ribbons, type View } from '../bridge/client'
import {
	api,
	cloneDraft,
	compare,
	current,
	refFor,
	message,
	type State,
	type Book,
	type Draft,
	type Model,
	type NodeInfo,
	type Tile,
	type Run,
	type Plan,
	type Summary,
} from './model'
import { Queue } from '../features/generation/Queue'
import { Editor } from './Editor'
import { History } from './History'
import './studio.css'

const status: Record<string, string> = {
	draft: 'Ожидает',
	confirmed: 'В очереди',
	sending: 'Отправка',
	unknown: 'Исход неизвестен',
	accepted: 'Принято',
	running: 'В работе',
	downloading: 'Загрузка',
	failed: 'Ошибка',
	stopped: 'Остановлено',
	declined: 'Отклонено',
	ready: 'Готово',
}
type Result = { run: Run; state: State; error?: string }
export function Studio({
	view,
	finish,
}: {
	view: View
	finish: (item?: string, revision?: number) => void
}) {
	const { session, selection } = view
	const dialog = useRef<HTMLDialogElement>(null)
	const [state, setState] = useState<State>()
	const [model, setModel] = useState<Model>()
	const [error, setError] = useState('')
	const [saving, setSaving] = useState(false)
	const [failed, setFailed] = useState(false)
	const [busy, setBusy] = useState(false)
	const [showQueue, setShowQueue] = useState(false)
	const [history, setHistory] = useState(false)
	const [selected, select] = useState<string | undefined>(view.focus ?? undefined)
	const [tiles, setTiles] = useState<Tile[]>([])
	const [filter, setFilter] = useState('all')
	const [offset, setOffset] = useState(0)
	const [serial, refresh] = useState(0)
	const [node, setNode] = useState<NodeInfo>()
	const [series, setSeries] = useState<Summary[]>([])
	const [more, setMore] = useState(false)
	const [generation, updateSeries] = useState(0)
	const [run, setRun] = useState<Run>()
	const [plan, setPlan] = useState<Plan>()
	const [currentSlot, setSlot] = useState(0)
	const revision = useRef(view.revision)
	const queue = useRef(Promise.resolve())
	const failure = useRef('')
	const last = useRef<Book | null>(null)
	const action = useRef(false)
	const pane = useRef<HTMLElement>(null)
	const call = <T,>(op: string, args: object = {}) => api<T>(session, op, args)
	const active = node?.graph.nodes[0].item === selected ? node?.graph.nodes[0] : undefined
	useEffect(() => {
		const el = dialog.current!
		el.showModal()
		let live = true
		void call<{ state: State; model: Model }>('load')
			.then(({ state, model }) => {
				if (live) {
					revision.current = state.revision
					setState(state)
					setModel(model)
				}
			})
			.catch((e) => setError(message(e)))
		return () => {
			live = false
			el.close()
		}
	}, [session])
	useEffect(() => {
		let live = true
		void call<Tile[]>('gallery', { selection, filter, offset })
			.then((t) => {
				if (live) {
					setTiles(t)
					if (!selected && t.length) select(t[0].item)
				}
			})
			.catch((e) => setError(message(e)))
		return () => {
			live = false
		}
	}, [filter, offset, serial])
	useEffect(() => {
		let live = true
		void call<Summary[]>('series')
			.then((s) => {
				if (live) {
					setSeries(s)
					setMore(s.length === 20)
				}
			})
			.catch((e) => setError(message(e)))
		return () => {
			live = false
		}
	}, [generation])
	useEffect(() => {
		let live = true
		setNode(undefined)
		if (selected)
			void call<NodeInfo>('node', { item: selected })
				.then((result) => {
					if (live) setNode(result)
				})
				.catch((e) => setError(message(e)))
		return () => {
			live = false
		}
	}, [selected, serial])
	function change(book: Book) {
		setState((prev) => prev && { ...prev, book })
		last.current = book
		setSaving(true)
		const task = queue.current
			.then(async () => {
				if (failure.current) return
				try {
					revision.current = await call<number>('save', {
						revision: revision.current,
						book,
					})
				} catch (e) {
					failure.current = message(e)
					setError(failure.current)
					setFailed(true)
				}
			})
			.finally(() => {
				if (queue.current === task) setSaving(false)
			})
		queue.current = task
	}
	async function locked(job: () => Promise<void>) {
		if (action.current) return
		action.current = true
		setBusy(true)
		setError('')
		try {
			await queue.current
			if (failure.current) throw failure.current
			await job()
		} catch (e) {
			setError(message(e))
		} finally {
			action.current = false
			setBusy(false)
		}
	}
	const close = (item?: string) => void locked(async () => finish(item, revision.current))
	function publish(restore?: number) {
		void locked(async () => {
			const next = await call<State>('publish', { restore, revision: revision.current })
			revision.current = next.revision
			setState(next)
			if (!current(next.book).brief && !current(next.book).pins.includes('brief')) {
				const b = next.book
				change({
					...b,
					drafts: b.drafts.map((d) =>
						d.id === b.active ? { ...d, brief: next.briefs.at(-1)!.id } : d,
					),
				})
			}
		})
	}
	function addDraft(next: Draft) {
		const b = state!.book
		if (b.drafts.length >= 64) {
			setError('В проекте уже есть 64 черновика.')
			return
		}
		// Archived snapshots retain the origin ID. A new draft belongs here.
		next.refs = next.refs.map((r) => ({ ...r, project: view.project }))
		change({ ...b, active: next.id, drafts: [...b.drafts, next] })
		setHistory(false)
		if (pane.current) pane.current.scrollTop = 0
	}
	function branch(source: NodeInfo) {
		const base = source.run?.snapshot.draft ?? current(state!.book)
		const next = cloneDraft(base, 'Ветка · ' + source.graph.nodes[0].title)
		if (!next.pins.includes('refs')) next.refs = [refFor(source.graph.nodes[0], 'основа')]
		addDraft(next)
		select(source.graph.nodes[0].item)
	}
	const review = () =>
		void locked(async () => {
			const result = await call<Omit<Plan, 'id'>>('preview', { revision: revision.current })
			setPlan({ ...result, id: crypto.randomUUID() })
			if (pane.current) pane.current.scrollTop = 0
		})
	async function process(id: string, n: number) {
		setSlot(n)
		try {
			const reply = await call<Result>('process', { id, number: n })
			revision.current = reply.state.revision
			setState(reply.state)
			setRun(reply.run)
			if (reply.error) setError(reply.error)
		} finally {
			setSlot(0)
			refresh((x) => x + 1)
		}
	}
	const launch = () =>
		void locked(async () => {
			if (!plan) return
			const { id, fingerprint } = plan
			const reply = await call<Result>('launch', {
				id,
				fingerprint,
				revision: revision.current,
			})
			revision.current = reply.state.revision
			setState(reply.state)
			setPlan(undefined)
			if (pane.current) pane.current.scrollTop = 0
			setRun(reply.run)
			updateSeries((x) => x + 1)
			setFilter(id)
			setOffset(0)
			refresh((x) => x + 1)
			for (const n of [4, 2, 1, 3].filter((n) => n <= reply.run.slots.length)) {
				try {
					await process(id, n)
				} catch (e) {
					setError(message(e))
				}
			}
		})
	const escape = () => {
		if (busy) return
		if (history) setHistory(false)
		else if (plan) setPlan(undefined)
		else close()
	}
	const changeFilter = (key: string) => {
		setFilter(key)
		setOffset(0)
		setRun(undefined)
		if (!['all', 'sources', 'results'].includes(key))
			void locked(async () => setRun(await call<Run>('run', { id: key })))
	}
	return (
		<dialog
			ref={dialog}
			className="studio"
			aria-modal="true"
			aria-label="Визуальный проект"
			onCancel={(e) => {
				if (e.target !== e.currentTarget) return
				e.preventDefault()
				escape()
			}}
		>
			{showQueue && (
				<Queue
					session={session}
					initial={run?.snapshot.schema === 2 ? run.id : undefined}
					close={(item, rev) => {
						if (item) {
							finish(item, rev)
							return
						}
						setShowQueue(false)
						void locked(async () => {
							const latest = await call<{ state: State }>('load')
							revision.current = latest.state.revision
							setState(latest.state)
							updateSeries((x) => x + 1)
							refresh((x) => x + 1)
							if (run) setRun(await call<Run>('run', { id: run.id }))
						})
					}}
				/>
			)}
			<div className="studio-head">
				<button disabled={busy} onClick={() => close()}>
					← К отбору
				</button>
				<strong>{view.title}</strong>
				<button
					disabled={busy || saving || failed || !state || !!plan || history}
					onClick={() => setShowQueue(true)}
				>
					Смета и очередь
				</button>
				<span className="demo-badge">Симуляция · без списаний</span>
				<span role="status">
					{failed
						? 'Ошибка записи'
						: saving
							? 'Сохранение…'
							: state
								? 'На диске'
								: 'Открываем…'}
				</span>
			</div>
			{error && (
				<div role="alert">
					{error}
					{failed && (
						<>
							<button
								onClick={() => {
									failure.current = ''
									setError('')
									setFailed(false)
									change(last.current!)
								}}
							>
								Повторить запись
							</button>
							<button onClick={() => finish()}>Выйти без несохранённых правок</button>
						</>
					)}
				</div>
			)}
			{history && node && (
				<History
					session={session}
					start={node}
					back={() => setHistory(false)}
					branch={branch}
				/>
			)}
			<div className="studio-body" hidden={history}>
				<section className="studio-canvas">
					<div className="spread">
						<strong>{active?.title ?? 'Выберите работу'}</strong>
						<button
							disabled={!active?.image || busy}
							onClick={() => active && close(active.item)}
						>
							Показать в отборе
						</button>
						<button
							disabled={!active || busy || failed || !!plan}
							onClick={() => setHistory(true)}
						>
							История
						</button>
					</div>
					<div className="still">
						{active?.image ? (
							active.available ? (
								<Thumbnail key={active.item} session={session} item={active.item} />
							) : (
								<p>Оригинал недоступен</p>
							)
						) : (
							<p>Выберите изображение или начните с брифа.</p>
						)}
					</div>
					{node?.run && (
						<details>
							<summary>Промпт серии {node.run.label}</summary>
							<pre>{node.run.snapshot.request.prompt}</pre>
						</details>
					)}
					<div className="spread">
						<strong>Ленты</strong>
						<select
							aria-label="Серия"
							value={filter}
							disabled={busy}
							onChange={(e) => changeFilter(e.target.value)}
						>
							<option value="all">Все работы</option>
							<option value="sources">Исходники</option>
							<option value="results">Все результаты</option>
							{series.map((s) => (
								<option key={s.id} value={s.id}>
									Серия {s.label}
								</option>
							))}
						</select>
						{more && (
							<button
								disabled={busy}
								onClick={() =>
									locked(async () => {
										const page = await call<Summary[]>('series', {
											before: series.at(-1)?.seq,
										})
										setSeries([...series, ...page])
										setMore(page.length === 20)
									})
								}
							>
								Ещё серии
							</button>
						)}
						<button disabled={!offset} onClick={() => setOffset(offset - 24)}>
							Назад
						</button>
						<button disabled={tiles.length < 25} onClick={() => setOffset(offset + 24)}>
							Далее
						</button>
					</div>
					{run ? (
						<>
							<div className="spread">
								<span>
									Серия {run.label} · B{run.snapshot.brief.id}{' '}
									{run.historical ? '· архив' : ''}
								</span>
								<button
									disabled={!state || busy || failed || !!plan}
									onClick={() =>
										addDraft(
											cloneDraft(
												run.snapshot.draft,
												'Копия серии ' + run.label,
											),
										)
									}
								>
									Скопировать запрос
								</button>
							</div>
							<div className="studio-strip">
								{run.slots.map((slot) => (
									<div key={slot.number}>
										<button
											disabled={!slot.item}
											aria-pressed={selected === slot.item}
											onClick={() => slot.item && select(slot.item)}
										>
											{slot.item ? (
												<Thumbnail session={session} item={slot.item} />
											) : (
												<span className="thumb">…</span>
											)}
											{run.label}
											{slot.number} ·{' '}
											{currentSlot === slot.number
												? 'В работе'
												: status[slot.state]}
										</button>
										{!run.historical &&
											run.snapshot.schema === 1 &&
											[
												'draft',
												'accepted',
												'running',
												'downloading',
											].includes(slot.state) && (
												<button
													disabled={busy}
													onClick={() =>
														locked(() => process(run.id, slot.number))
													}
												>
													{slot.state === 'downloading'
														? 'Повторить загрузку'
														: 'Продолжить'}
												</button>
											)}
									</div>
								))}
							</div>
						</>
					) : (
						ribbons.map((r, i) => {
							const subset = tiles.slice(0, 24).filter((t) => t.ribbon === r)
							return (
								subset.length > 0 && (
									<div key={r}>
										<small>{names[i]}</small>
										<div className="studio-strip">
											{subset.map((t) => (
												<button
													key={t.item}
													aria-pressed={selected === t.item}
													onClick={() => select(t.item)}
												>
													<Thumbnail session={session} item={t.item} />
													{t.title}
												</button>
											))}
										</div>
									</div>
								)
							)
						})
					)}
					{!tiles.length && !run && <p>В этом разделе пока нет изображений.</p>}
				</section>
				<aside ref={pane}>
					{state && model && (
						<fieldset disabled={busy || failed}>
							{plan ? (
								<div className="review">
									<h2>Проверка запроса</h2>
									<p>
										Симулятор использует четыре локальных рисунка маяка. Текст и
										изображения остаются на устройстве. Модель не вызывается.
									</p>
									<strong>
										B{plan.snapshot.brief.id} · {plan.snapshot.request.model} ·{' '}
										{plan.snapshot.request.params.aspect} · ×
										{plan.snapshot.request.params.count}
									</strong>
									<pre>{plan.snapshot.request.prompt}</pre>
									{node?.run && (
										<small>
											Изменения относительно {active?.title} ·{' '}
											{compare(node.run.snapshot, plan.snapshot).join(
												' · ',
											) || 'Запрос совпадает'}
										</small>
									)}
									{plan.snapshot.draft.refs.map((r, i) => (
										<div key={i} className="ref-row">
											<Thumbnail session={session} item={r.item} />
											<div>
												{r.role} ·{' '}
												{r.attach ? 'PNG без метаданных' : 'только идея'}
												<small>
													{plan.snapshot.attachments[i]?.slice(0, 16)}
												</small>
											</div>
										</div>
									))}
									<button className="primary full" onClick={launch}>
										Создать демо-серию
									</button>
									<button onClick={() => setPlan(undefined)}>К черновику</button>
								</div>
							) : (
								<Editor
									key={state.book.active}
									book={state.book}
									versions={state.briefs}
									session={session}
									model={model}
									node={active ? node : undefined}
									change={change}
									publish={publish}
									review={review}
								/>
							)}
						</fieldset>
					)}
				</aside>
			</div>
		</dialog>
	)
}
