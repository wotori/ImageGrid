import type { Board } from '../context/navigation'
import { invoke, isTauri } from '@tauri-apps/api/core'
import s1 from '../../../../tests/scenarios/S1.json'

export type Example = 'interview' | 'posters'
export interface Note {
	tags: string[]
	bookmarked: boolean
	comment: string
	reference: string
}
export type Options = { tag: string; presentation: boolean }
export const defaults: Options = { tag: '', presentation: false }
export interface Card {
	note?: Note
	rank?: number
	id: string
	title: string
	text?: string | null
	startMs?: number | null
	endMs?: number | null
	ribbon: string
}
export interface View {
	board?: Board
	options?: Options
	session: string
	project: string
	title: string
	revision: number
	count: number
	offset: number
	selection: string | null
	selections: { id: string; name: string }[]
	focus: string | null
	cards: Card[]
	changed: string[]
	conflict: boolean
	replayed: boolean
	example?: Example
}
export type Edit =
	| { op: 'annotate'; item: string; value: Note }
	| { op: 'reposition'; item: string; index: number }
	| { op: 'move'; item: string; target: string }
	| { op: 'undo' | 'redo' }
export type Action =
	| { op: 'state' | 'window' }
	| { op: 'focus'; revision: number; item: string | null }
	| { op: 'reveal'; revision: number; item: string }
	| { op: 'edit'; revision: number; id: string; edit: Edit }
	| { op: 'create_selection'; revision: number; id: string; name: string }
	| { op: 'rename_selection'; revision: number; name: string }
export interface Client {
	open(
		example?: Example,
		create?: boolean,
		resume?: boolean,
		restore?: boolean,
	): Promise<View | null>
	request(view: View, action: Action, selection?: string | null, offset?: number): Promise<View>
	close(view: View): Promise<void>
}
export const examples = s1
export const desktop = isTauri()
export const ribbons = ['material', 'candidates', 'final'] as const
export const names = ['Материал', 'Кандидаты', 'Финал']
const labels: Record<string, string> = {
	teaser: 'Тизер',
	film: 'Фильм',
	print: 'Печать',
	screen: 'Экран',
}

export function accepts(current: View | null, incoming: View) {
	return (
		current?.session === incoming.session &&
		current.project === incoming.project &&
		incoming.revision >= current.revision
	)
}

interface Track {
	cards: Card[]
	focus: string
	undo: Card[][]
	redo: Card[][]
}
interface Demo {
	revision: number
	tracks: Map<string, Track>
	receipts: Map<string, string>
}
const demos = new Map<string, Demo>()
function exampleView(kind: Example): View {
	const data = s1[kind]
	const tracks = new Map<string, Track>()
	for (const [id, positions] of Object.entries(data.selections)) {
		tracks.set(id, {
			cards: data.items.map((c, i) => ({ ...c, ribbon: ribbons[positions[i]] })),
			undo: [],
			redo: [],
			focus: '06',
		})
	}
	const session = crypto.randomUUID()
	const selection = Object.keys(data.selections)[0]
	demos.set(session, { tracks, revision: 0, receipts: new Map() })
	return {
		session,
		project: kind,
		title: data.title,
		revision: 0,
		count: data.items.length,
		offset: 0,
		selection,
		selections: [...tracks.keys()].map((id) => ({ id, name: labels[id] })),
		focus: '06',
		example: kind,
		cards: tracks.get(selection)!.cards,
		conflict: false,
		changed: [],
		replayed: false,
	}
}

function demoRequest(view: View, action: Action, selection: string | null): View {
	const demo = demos.get(view.session)
	const initial = demo?.tracks.get(selection ?? '')
	if (!demo || !initial) throw new Error('closed')
	let track: Track = initial
	const result = (conflict = false, replayed = false, changed: string[] = []): View => ({
		...view,
		selection,
		focus: view.options?.tag
			? (track.cards
					.filter((c) => c.note?.tags.includes(view.options!.tag))
					.sort((a, b) => Number(b.id === track.focus) - Number(a.id === track.focus))[0]
					?.id ?? null)
			: track.focus,
		cards: track.cards,
		revision: demo.revision,
		changed,
		conflict,
		replayed,
	})
	const body = JSON.stringify([selection, action])
	if (action.op === 'edit' && demo.receipts.has(action.id)) {
		if (demo.receipts.get(action.id) !== body) throw new Error('id conflict')
		return result(false, true)
	}
	if ('revision' in action && action.revision !== demo.revision) return result(true)
	if (action.op === 'create_selection') {
		selection = action.id
		track = {
			cards: track.cards.map((c) => ({
				...c,
				note: undefined,
				rank: undefined,
				ribbon: 'material',
			})),
			focus: '01',
			undo: [],
			redo: [],
		}
		demo.tracks.set(selection, track)
		demo.revision++
		return {
			...result(),
			selections: [...view.selections, { id: selection, name: action.name }],
		}
	}
	if (action.op === 'rename_selection') {
		demo.revision++
		return {
			...result(),
			selections: view.selections.map((s) =>
				s.id === selection ? { ...s, name: action.name } : s,
			),
		}
	}
	if (action.op === 'focus' && action.item) track.focus = action.item
	if (action.op !== 'edit') return result()
	const edit = action.edit
	const old = track.cards
	if (edit.op === 'annotate' || edit.op === 'reposition') {
		const card = old.find((c) => c.id === edit.item)!
		let next: Card[]
		if (edit.op === 'annotate') {
			next = old.map((c) => (c === card ? { ...c, note: edit.value } : c))
		} else {
			const line = old
				.filter((c) => c.ribbon === card.ribbon)
				.sort((a, b) => (a.rank ?? 0) - (b.rank ?? 0))
			line.splice(line.indexOf(card), 1)
			line.splice(edit.index, 0, card)
			next = old.map((c) => (c.ribbon === card.ribbon ? { ...c, rank: line.indexOf(c) } : c))
		}
		if (JSON.stringify(old) !== JSON.stringify(next)) {
			track.undo.push(old)
			track.redo = []
			track.cards = next
		}
	} else if (edit.op === 'move') {
		if (!old.some((c) => c.id === edit.item) || !ribbons.some((r) => r === edit.target))
			throw new Error('unknown member')
		if (old.some((c) => c.id === edit.item && c.ribbon !== edit.target)) {
			track.undo.push(old)
			track.redo = []
			const ranks = old
				.filter((c) => c.ribbon === edit.target && c.rank !== undefined)
				.map((c) => c.rank!)
			track.cards = old.map((c) =>
				c.id === edit.item
					? {
							...c,
							ribbon: edit.target,
							rank: ranks.length ? Math.max(...ranks) + 1 : undefined,
						}
					: c,
			)
		}
	} else {
		const previous = track[edit.op].pop()
		if (previous) {
			track[edit.op === 'undo' ? 'redo' : 'undo'].push(old)
			track.cards = previous
		}
	}
	demo.receipts.set(action.id, body)
	if (old !== track.cards) demo.revision++
	return result(
		false,
		false,
		old.filter((c, i) => c.ribbon !== track.cards[i].ribbon).map((c) => c.id),
	)
}

export const client: Client = {
	async open(example, create = false, resume = false, restore = false) {
		return example
			? exampleView(example)
			: invoke<View | null>('open_project', { create, resume, restore })
	},
	async request(view, action, selection = view.selection, offset = view.offset) {
		if (view.example) return demoRequest(view, action, selection)
		return invoke<View>('request', {
			request: { session: view.session, selection, offset, action, options: view.options },
		})
	},
	async close(view) {
		if (view.example) demos.delete(view.session)
		else await invoke('close_project', { session: view.session })
	},
}
