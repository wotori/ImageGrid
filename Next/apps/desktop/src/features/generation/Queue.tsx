import { useEffect, useRef, useState } from 'react'
import { Dialog } from '../../Dialog'
import { Thumbnail } from '../../import/Thumbnail'
import { api, message, type Frozen, type Run } from '../../studio/model'
import './queue.css'

type Terms = {
	scope: { provider: string; workspace: string }
	account: string
	per_slot: number
	unit: string
}
type Review = {
	ticket: string
	terms: Terms
	request: Frozen['request']
	files: { item: string; role: string; bytes: number; digest: string }[]
}
type Offer = { id: string; expires: number; terms: Terms; total: number; scenario: string }
type Charge = { spent: number | null; ceiling: number; cancellation: boolean; poll_after: number }
type View = {
	connected: boolean
	revision: number
	ids: string[]
	note?: string
	budget: { limit: number; reserved: number; available: number; spent: number }
	review?: Review
	offer?: Offer
	run?: Pick<Run, 'id' | 'label' | 'historical'> & {
		model: string
		slots: Pick<Run['slots'][number], 'number' | 'state' | 'item'>[]
	}
	accounting?: { offer: Offer; charges: Charge[] }
}
const states: Record<string, string> = {
	confirmed: 'В очереди',
	unknown: 'Исход неизвестен',
	sending: 'Нужна сверка',
	accepted: 'Принято',
	running: 'В работе',
	downloading: 'Загрузка прервана',
	declined: 'Отклонено',
	ready: 'Готово',
	stopped: 'Снято с очереди',
}
const cases: Record<string, string> = {
	normal: 'Все варианты готовы',
	drift: 'Смена схемы после расчёта',
	partial: 'Частичный успех',
	interrupted: 'Обрыв загрузки',
	lost: 'Потеря ответа',
	rate_limited: 'Пауза 429',
}
const seconds = () => Math.floor(Date.now() / 1000)

export function Queue({
	session,
	initial,
	close,
}: {
	session: string
	initial?: string
	close: (item?: string, rev?: number) => void
}) {
	const [v, setView] = useState<View>()
	const [preview, setPreview] = useState<Review>()
	const [scenario, choose] = useState('normal')
	const [now, tick] = useState(seconds)
	const [busy, setBusy] = useState(false)
	const lock = useRef(false)
	const [error, setError] = useState('')
	const call = (action: object) => api<View>(session, 'simulation', { action })
	const run = v?.run,
		account = v?.accounting,
		offer = v?.offer
	const id = run?.id
	const offline = !v?.connected
	async function act(kind: string, args: object = {}) {
		if (lock.current) return
		lock.current = true
		setBusy(true)
		setError('')
		try {
			const next = await call({ kind, ...args })
			setView(next)
			if (kind !== 'quote') setPreview(next.review)
		} catch (e) {
			setError(
				kind === 'review'
					? 'Сохраните версию брифа, проверьте текст и доступность референсов.'
					: message(e),
			)
			// A partial response may follow a committed write. Reload instead of retrying.
			setPreview(undefined)
			try {
				setView(await call({ kind: 'read', id }))
			} catch {
				setView(undefined)
			}
		} finally {
			lock.current = false
			setBusy(false)
		}
	}
	useEffect(() => {
		void act('read', { id: initial })
		const timer = setInterval(() => tick(seconds()), 1000)
		return () => clearInterval(timer)
	}, [])
	async function leave(item?: string) {
		if (lock.current) return
		lock.current = true
		setBusy(true)
		try {
			if (preview) await call({ kind: 'read', id })
			close(item, v?.revision)
		} catch (e) {
			setError(message(e))
			lock.current = false
			setBusy(false)
		}
	}
	return (
		<Dialog title="Смета и очередь" close={() => void leave()}>
			<section className="sim-queue">
				<div className="spread">
					<span className="demo-badge">Локальный симулятор · без списаний</span>
					<button disabled={busy} onClick={() => leave()}>
						К проекту
					</button>
				</div>
				{error && <p role="alert">{error}</p>}
				{v && (
					<>
						<div className="balance">
							<span>
								Доступно <b>{v.budget.available}</b>
							</span>
							<span>
								Резерв <b>{v.budget.reserved}</b>
							</span>
							<span>
								Расход <b>{v.budget.spent}</b>
							</span>
							<span>
								Лимит <b>{v.budget.limit}</b>
							</span>
						</div>
						<small>Учебные test-credit. На старте 40 потрачено и 20 в резерве.</small>
						<fieldset disabled={busy}>
							{preview ? (
								<>
									<div className="spread">
										<strong>
											{preview.terms.scope.provider} ·{' '}
											{preview.terms.scope.workspace}
										</strong>
										<button onClick={() => act('read', { id })}>
											Отменить
										</button>
									</div>
									<p>
										{preview.terms.account} · {preview.request.model} ·{' '}
										{preview.request.params.aspect} · вариантов{' '}
										{preview.request.params.count} · seed не задан
									</p>
									<pre>{preview.request.prompt}</pre>
									{preview.files.map((file, i) => (
										<div className="transfer" key={i}>
											<Thumbnail session={session} item={file.item} />
											<div>
												{i + 1} · {file.role} · PNG · {file.bytes} байт
												<small>SHA-256 · {file.digest}</small>
											</div>
										</div>
									))}
									{!preview.files.length && <p>Без вложений</p>}
									{offer ? (
										<>
											<div className="spread">
												<strong>
													{preview.request.params.count} ×{' '}
													{offer.terms.per_slot} = {offer.total}{' '}
													{offer.terms.unit}
												</strong>
												<span>
													{now >= offer.expires
														? 'Смета истекла'
														: 'До истечения ' +
															(offer.expires - now) +
															' с'}
												</span>
											</div>
											<small>Смета {offer.id}</small>
											{v.budget.available < offer.total && (
												<p role="alert">
													Недостаточно свободных учебных кредитов.
												</p>
											)}
											<button
												className="proceed"
												disabled={
													offline ||
													now >= offer.expires ||
													v.budget.available < offer.total
												}
												onClick={() => act('reserve', { id: offer.id })}
											>
												Подтвердить резерв · {offer.total}
											</button>
										</>
									) : (
										<>
											<p>
												Расчёт цены передаёт этот текст, параметры и
												очищенные PNG симулятору. Оригиналы и личные заметки
												остаются в проекте.
											</p>
											<button
												className="proceed"
												disabled={offline}
												onClick={() =>
													act('quote', { ticket: preview.ticket })
												}
											>
												Разрешить передачу и получить смету
											</button>
										</>
									)}
								</>
							) : (
								<>
									<div className="spread">
										<strong>
											{offline
												? 'Офлайн · состояние с диска'
												: 'Симулятор подключён'}
										</strong>
										<button
											onClick={() => act('connect', { enabled: offline })}
										>
											{offline ? 'Подключить симулятор' : 'Отключить'}
										</button>
									</div>
									{run && account && (
										<>
											<div className="spread">
												<strong>
													Серия {run.label} · готово{' '}
													{run.slots.filter((a) => a.item).length} из{' '}
													{run.slots.length}
												</strong>
												{v.ids.length > 1 && (
													<select
														aria-label="Серия в очереди"
														value={id}
														onChange={(e) =>
															act('read', { id: e.target.value })
														}
													>
														{v.ids.map((key, i) => (
															<option key={key} value={key}>
																{v.ids.length - i} ·{' '}
																{key.slice(0, 8)}
															</option>
														))}
													</select>
												)}
											</div>
											<small>
												{cases[account.offer.scenario]} · {run.model} ·
												смета {account.offer.total} test-credit
												{run.historical ? ' · архив, только чтение' : ''}
											</small>
											{run.slots.map((slot, i) => {
												const c = account.charges[i],
													n = slot.number,
													key = run.label + n
												const later = c.poll_after - now
												const active = ['accepted', 'running'].includes(
													slot.state,
												)
												return (
													<div className="slot-row" key={key}>
														{slot.item ? (
															<Thumbnail
																session={session}
																item={slot.item}
															/>
														) : (
															<span className="slot-empty">
																{key}
															</span>
														)}
														<div>
															<b>
																{key} · {states[slot.state]}
															</b>
															<small>
																{c.spent === null
																	? 'Резерв ' + c.ceiling
																	: 'Расход ' + c.spent}
																{c.cancellation && active
																	? ' · отмена не подтверждена'
																	: ''}
																{later > 0 &&
																(active ||
																	slot.state === 'downloading')
																	? ' · пауза ' + later + ' с'
																	: ''}
															</small>
														</div>
														{slot.item && (
															<button
																onClick={() => leave(slot.item!)}
															>
																Открыть {key}
															</button>
														)}
														{!run.historical && (
															<>
																{active && !c.cancellation && (
																	<button
																		disabled={offline}
																		onClick={() =>
																			act('cancel', {
																				id,
																				number: n,
																			})
																		}
																	>
																		Запросить отмену
																	</button>
																)}
																{slot.state === 'downloading' && (
																	<button
																		disabled={
																			offline || later > 0
																		}
																		onClick={() =>
																			act('download', {
																				id,
																				number: n,
																			})
																		}
																	>
																		Повторить загрузку
																	</button>
																)}
																{['unknown', 'sending'].includes(
																	slot.state,
																) && (
																	<button
																		disabled={offline}
																		onClick={() =>
																			act('check', {
																				id,
																				number: n,
																			})
																		}
																	>
																		Сверить
																	</button>
																)}
															</>
														)}
													</div>
												)
											})}
											{!run.historical && (
												<div className="spread">
													{run.slots.some(
														(a) => a.state === 'confirmed',
													) && (
														<>
															{now >= account.offer.expires ? (
																<small>
																	Смета истекла. Снимите ожидающие
																	задания и получите новую смету.
																</small>
															) : (
																<button
																	className="proceed"
																	disabled={offline}
																	onClick={() =>
																		act('send', { id })
																	}
																>
																	Отправить из очереди
																</button>
															)}
															<button
																onClick={() => act('stop', { id })}
															>
																Снять ожидающие
															</button>
														</>
													)}
													{run.slots.some((a) =>
														['accepted', 'running'].includes(a.state),
													) && (
														<button
															disabled={offline}
															onClick={() => act('poll', { id })}
														>
															Проверить статусы
														</button>
													)}
												</div>
											)}
											{v.note && <p role="status">{v.note}</p>}
										</>
									)}
									<div className="spread new-estimate">
										<span>Текущий черновик</span>
										<select
											aria-label="Сценарий симуляции"
											value={scenario}
											onChange={(e) => choose(e.target.value)}
										>
											{Object.entries(cases).map(([k, v]) => (
												<option key={k} value={k}>
													{v}
												</option>
											))}
										</select>
										<button
											disabled={offline}
											onClick={() => act('review', { scenario })}
										>
											Проверить перед расчётом
										</button>
									</div>
								</>
							)}
						</fieldset>
					</>
				)}
			</section>
		</Dialog>
	)
}
