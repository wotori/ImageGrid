import { invoke } from '@tauri-apps/api/core'
export type Fields = Record<string, string | null>
export type Brief = { fields: Fields; pins: string[] }
export type Version = {
	id: number
	parent: number | null
	restored_from: number | null
	value: Brief
}
export type Reference = {
	project: string
	item: string
	version: string
	role: string
	attach: boolean
	note: string
}
export type Draft = {
	id: string
	title: string
	keep: string
	language: string
	blocks: Fields
	exclude: string[]
	pins: string[]
	refs: Reference[]
	brief: number | null
	model: string
	params: { aspect: string; count: number; seed: number | null }
}
export type Book = { working: Brief; drafts: Draft[]; active: string; templates: Draft[] }
export type State = { book: Book; briefs: Version[]; revision: number }
export type Model = {
	id: string
	aspects: string[]
	roles: string[]
	max_count: number
	max_refs: number
	seed: boolean | null
	credits: number | null
}
export type Asset = {
	project: string
	item: string
	version: string
	image: boolean
	title: string
	run: string | null
	available: boolean
}
export type Tile = Pick<Asset, 'title' | 'item' | 'run'> & { ribbon: string }
export type Frozen = {
	schema: number
	brief: Version
	draft: Draft
	request: { prompt: string; model: string; params: Draft['params']; roles: string[] }
	attachments: (string | null)[]
}
export type Slot = {
	number: number
	state: string
	item: string | null
	attempt: number
	actual: {
		credits: number | null
		adjusted_prompt: string | null
		seed: number | null
		model: string | null
	} | null
}
export type Run = {
	snapshot: Frozen
	historical: boolean
	id: string
	label: string
	slots: Slot[]
	fingerprint: string
}
export type Summary = { seq: number; id: string; label: string }
export type NodeInfo = {
	run: Run | null
	graph: {
		nodes: Asset[]
		links: { parent: string; child: string; role: string; position: number }[]
		more: boolean
	}
}
export type Plan = { snapshot: Frozen; fingerprint: string; id: string }
export const briefLabels = {
	task: 'Задача',
	format: 'Формат',
	direction: 'Направление',
	palette: 'Палитра',
	constraints: 'Ограничения',
}
export const blockLabels = {
	style: 'Стиль',
	subject: 'Объект',
	composition: 'Композиция',
	light: 'Свет',
	camera: 'Камера',
	change: 'Что изменить',
}
export const api = <T>(session: string, op: string, fields: object = {}) =>
	invoke<T>('studio', { session, action: { op, ...fields } })
export const toggle = (keys: string[], k: string) =>
	keys.includes(k) ? keys.filter((n) => n !== k) : [...keys, k]
export const current = (b: Book) => b.drafts.find((d) => d.id === b.active)!
export function compose(d: Draft, b?: Brief) {
	const parts = (labels: object, values: Fields) =>
		Object.keys(labels)
			.filter((k) => !d.exclude.includes(k))
			.map((k) => values[k])
	return [...parts(briefLabels, b?.fields ?? {}), ...parts(blockLabels, d.blocks)]
		.filter(Boolean)
		.join('\n')
		.replace(/\r\n?/g, '\n')
}
export const message = (e: unknown) =>
	typeof e === 'string' ? e : 'Операция не выполнена. Проверьте проект.'
export const cloneDraft = (d: Draft, name: string) => ({
	...d,
	title: name,
	id: crypto.randomUUID(),
})
export function refFor(a: Asset, role: string): Reference {
	return { item: a.item, version: a.version, project: a.project, role, attach: true, note: '' }
}
export const compare = (a: Frozen, b: Frozen) => {
	const rows = [
		['Бриф', a.brief.id, b.brief.id],
		['Промпт', a.request.prompt, b.request.prompt],
		['Модель', a.request.model, b.request.model],
		['Параметры', a.request.params, b.request.params],
		['Референсы', a.draft.refs, b.draft.refs],
	]
	return rows
		.filter(([, a, b]) => JSON.stringify(a) !== JSON.stringify(b))
		.map(([k]) => String(k))
}
