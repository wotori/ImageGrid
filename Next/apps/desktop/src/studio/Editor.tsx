import { useState } from 'react'
import {
	blockLabels,
	briefLabels,
	cloneDraft,
	compose,
	current,
	refFor,
	toggle,
	type Book,
	type Model,
	type Asset,
	type Draft,
	type Version,
	type NodeInfo,
} from './model'
import { Thumbnail } from '../import/Thumbnail'

type Props = {
	book: Book
	versions: Version[]
	session: string
	node?: NodeInfo
	model: Model
	change: (b: Book) => void
	publish: (id?: number) => void
	review: () => void
}
export function Editor({
	book: b,
	versions,
	session,
	node,
	model,
	change,
	publish,
	review,
}: Props) {
	const [candidate, choose] = useState<number>()
	const [decision, propose] = useState(false)
	const d = current(b),
		w = b.working
	const picked = node?.graph.nodes[0]
	const bound = versions.find((v) => v.id === d.brief)
	const preview = versions.find((v) => v.id === candidate)
	const lockedRestore =
		preview &&
		w.pins.some(
			(k) => !preview.value.pins.includes(k) || w.fields[k] !== preview.value.fields[k],
		)
	const update = (patch: Partial<Draft>) =>
		change({
			...b,
			drafts: b.drafts.map((old) => (old.id === b.active ? { ...d, ...patch } : old)),
		})
	const work = (field: string, value: string) =>
		change({ ...b, working: { ...w, fields: { ...w.fields, [field]: value } } })
	const add = (base: Draft) => {
		const copy = cloneDraft(base, 'Эскиз ' + (b.drafts.length + 1))
		change({ ...b, active: copy.id, drafts: [...b.drafts, copy] })
	}
	const note = [w.fields.constraints, d.keep].filter(Boolean).join('\n')
	const pinned = (key: string) => d.pins.includes(key)
	const lock = (key: string, label: string) => (
		<button
			type="button"
			className="pin"
			aria-label={'Закрепить · ' + label}
			aria-pressed={pinned(key)}
			onClick={() => update({ pins: toggle(d.pins, key) })}
		>
			{pinned(key) ? 'Открепить' : 'Закрепить'}
		</button>
	)
	const setRef = (index: number, r: Partial<Draft['refs'][number]>) =>
		update({ refs: d.refs.map((v, i) => (i === index ? { ...v, ...r } : v)) })
	const field = (k: string, title: string) => (
		<div className="studio-field" key={k}>
			<div className="spread">
				<label htmlFor={'block-' + k}>{title}</label>
				{lock(k, title)}
			</div>
			<textarea
				rows={k === 'change' ? 3 : 2}
				id={'block-' + k}
				value={d.blocks[k] ?? ''}
				disabled={pinned(k)}
				onChange={(e) => update({ blocks: { ...d.blocks, [k]: e.target.value } })}
			/>
			<label className="quiet">
				<input
					type="checkbox"
					checked={d.exclude.includes(k)}
					disabled={pinned(k)}
					onChange={() => update({ exclude: toggle(d.exclude, k) })}
				/>{' '}
				Исключить из промпта
			</label>
		</div>
	)
	return (
		<>
			<div className="spread">
				<select
					aria-label="Черновик"
					value={b.active}
					onChange={(e) => {
						choose(undefined)
						change({ ...b, active: e.target.value })
					}}
				>
					{b.drafts.map((x) => (
						<option key={x.id} value={x.id}>
							{x.title}
						</option>
					))}
				</select>
				<button disabled={b.drafts.length >= 64} onClick={() => add(d)}>
					+ Ветка
				</button>
			</div>
			<details open={!versions.length}>
				<summary>Бриф · {versions.length ? 'B' + versions.length : 'нет версии'}</summary>
				{Object.entries(briefLabels).map(([k, title]) => (
					<div key={k} className="studio-field">
						<div className="spread">
							<label htmlFor={'brief-' + k}>{title}</label>
							<button
								className="pin"
								aria-pressed={w.pins.includes(k)}
								aria-label={'Закрепить · ' + title}
								onClick={() =>
									change({ ...b, working: { ...w, pins: toggle(w.pins, k) } })
								}
							>
								{w.pins.includes(k) ? 'Открепить' : 'Закрепить'}
							</button>
						</div>
						<textarea
							id={'brief-' + k}
							rows={k === 'task' ? 2 : 1}
							value={w.fields[k] ?? ''}
							disabled={w.pins.includes(k)}
							onChange={(e) => work(k, e.target.value)}
						/>
					</div>
				))}
				<button
					disabled={!Object.values(w.fields).some((v) => v?.trim())}
					onClick={() => publish()}
				>
					Сохранить версию B{versions.length + 1}
				</button>
			</details>
			{versions.length > 0 && (
				<div className="studio-field">
					<div className="spread">
						Бриф эскиза · {bound ? 'B' + bound.id : 'не выбран'}
						{lock('brief', 'Бриф')}
					</div>
					<select
						aria-label="Предпросмотр брифа"
						value={candidate ?? ''}
						onChange={(e) => choose(Number(e.target.value))}
					>
						<option value="">Сравнить с версией…</option>
						{versions.map((v) => (
							<option key={v.id} value={v.id}>
								B{v.id} · {v.value.fields.task?.slice(0, 40)}
							</option>
						))}
					</select>
					{versions.length !== d.brief && !preview && (
						<button onClick={() => choose(versions.length)}>
							Посмотреть B{versions.length}
						</button>
					)}
					{preview && (
						<div className="brief-review">
							<small>Сейчас · B{d.brief ?? '—'}</small>
							<pre>{compose(d, bound?.value)}</pre>
							<small>После · B{preview.id}</small>
							<pre>{compose(d, preview.value)}</pre>
							<button
								disabled={pinned('brief')}
								onClick={() => {
									update({ brief: preview.id })
									choose(undefined)
								}}
							>
								Применить B{preview.id}
							</button>
							{lockedRestore && (
								<small>Открепите поля брифа перед восстановлением.</small>
							)}
							<button
								disabled={lockedRestore}
								onClick={() => {
									publish(preview.id)
									choose(undefined)
								}}
							>
								Восстановить как B{versions.length + 1}
							</button>
							<button onClick={() => choose(undefined)}>Оставить текущую</button>
						</div>
					)}
				</div>
			)}
			<div className="spread">
				Референсы · {d.refs.length}/{model.max_refs}
				{lock('refs', 'Референсы')}
			</div>
			<fieldset disabled={pinned('refs')}>
				{d.refs.map((r, i) => (
					<div className="ref-row" key={i}>
						<Thumbnail session={session} item={r.item} />
						<div>
							<select
								aria-label={'Роль ' + (i + 1)}
								value={r.role}
								onChange={(e) => setRef(i, { role: e.target.value })}
							>
								{!model.roles.includes(r.role) && (
									<option value={r.role}>{r.role} · недоступно</option>
								)}
								{model.roles.map((role) => (
									<option key={role}>{role}</option>
								))}
							</select>
							<input
								aria-label={'Заметка к референсу ' + (i + 1)}
								placeholder="Заметка о роли"
								value={r.note}
								onChange={(e) => setRef(i, { note: e.target.value })}
							/>
							<label className="quiet">
								<input
									type="checkbox"
									checked={r.attach}
									onChange={() => setRef(i, { attach: !r.attach })}
								/>{' '}
								Вложить PNG
							</label>
						</div>
						<button
							aria-label={'Убрать референс ' + (i + 1)}
							onClick={() => update({ refs: d.refs.filter((_, k) => k !== i) })}
						>
							×
						</button>
					</div>
				))}
				{d.refs.length === 2 && (
					<button onClick={() => update({ refs: [...d.refs].reverse() })}>
						Поменять местами
					</button>
				)}
				{d.refs.length < model.max_refs && (
					<button
						disabled={
							!picked?.image ||
							!picked.available ||
							d.refs.some((r) => r.item === picked.item)
						}
						onClick={() =>
							picked &&
							update({
								refs: [
									...d.refs,
									refFor(picked, d.refs.length ? 'композиция' : 'основа'),
								],
							})
						}
					>
						+ Взять выбранную работу
					</button>
				)}
			</fieldset>
			<label>
				Что сохранить
				<textarea
					aria-label="Что сохранить"
					rows={2}
					placeholder="Личная заметка. Не попадёт в промпт."
					value={d.keep}
					onChange={(e) => update({ keep: e.target.value })}
				/>
			</label>
			{!!d.keep && (
				<button
					disabled={w.pins.includes('constraints')}
					onClick={() => propose(!decision)}
				>
					Добавить решение в бриф
				</button>
			)}
			{decision && (
				<>
					<pre>
						{w.fields.constraints ?? '—'} → {note}
					</pre>
					<button
						disabled={w.pins.includes('constraints')}
						onClick={() => {
							work('constraints', note)
							propose(false)
						}}
					>
						Принять в черновик брифа
					</button>
				</>
			)}
			{field('change', 'Что изменить')}
			<details>
				<summary>Стиль, объект, свет и камера</summary>
				{Object.entries(blockLabels)
					.slice(0, -1)
					.map(([k, title]) => field(k, title))}
				<label>
					Язык
					<input
						value={d.language}
						onChange={(e) => update({ language: e.target.value })}
					/>
				</label>
				{Object.entries(briefLabels).map(([k, title]) => (
					<label key={k} className="quiet">
						<input
							type="checkbox"
							disabled={pinned('brief')}
							checked={d.exclude.includes(k)}
							onChange={() => update({ exclude: toggle(d.exclude, k) })}
						/>{' '}
						Исключить · {title}
					</label>
				))}
			</details>
			<details>
				<summary>Шаблоны и название</summary>
				<label>
					Название эскиза
					<input value={d.title} onChange={(e) => update({ title: e.target.value })} />
				</label>
				<button
					disabled={b.templates.length >= 64}
					onClick={() =>
						change({ ...b, templates: [...b.templates, cloneDraft(d, d.title)] })
					}
				>
					Сохранить шаблон
				</button>
				{b.templates.map((t, i) => (
					<button disabled={b.drafts.length >= 64} key={t.id} onClick={() => add(t)}>
						Из шаблона {i + 1} · {t.title}
					</button>
				))}
			</details>
			<div className="spread">
				<strong>
					{d.model} · {d.params.aspect}
				</strong>
				{lock('params', 'Параметры')}
			</div>
			<p className="quiet">Доступно до {model.max_count} вариантов · seed неизвестен</p>
			<label>
				Число вариантов
				<select
					value={d.params.count}
					disabled={pinned('params')}
					onChange={(e) =>
						update({ params: { ...d.params, count: Number(e.target.value) } })
					}
				>
					{Array.from({ length: model.max_count }, (_, i) => (
						<option key={i}>{i + 1}</option>
					))}
				</select>
			</label>
			<details>
				<summary>Точный промпт и отличия</summary>
				<small>Предыдущий запрос выбранной работы</small>
				<pre>{node?.run?.snapshot.request.prompt ?? 'Нет данных'}</pre>
				<small>Новый запрос · {d.language}</small>
				<pre>{compose(d, bound?.value)}</pre>
			</details>
			{d.refs.some((r) => !model.roles.includes(r.role)) && (
				<p role="alert">Эта роль недоступна для модели.</p>
			)}
			<button
				className="primary full"
				disabled={
					!bound ||
					!compose(d, bound?.value).trim() ||
					d.refs.some((r) => !model.roles.includes(r.role))
				}
				onClick={review}
			>
				Проверить запрос
			</button>
		</>
	)
}
