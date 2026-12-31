import { ribbons, type View } from '../bridge/client'
export interface Lane {
	ribbon: string
	total: number
	offset: number
	ids: string[]
	first: string | null
	last: string | null
}
export interface Board {
	source: [string | null, string | null]
	position: number | null
	lanes: Lane[]
}
export function localBoard(view: View): Board {
	const { cards, focus } = view
	const i = cards.findIndex((c) => c.id === focus)
	return {
		source: [cards[i - 1]?.id ?? null, cards[i + 1]?.id ?? null],
		position: i < 0 ? null : i + 1,
		lanes: ribbons.map((ribbon) => {
			const ids = cards.filter((c) => c.ribbon === ribbon).map((c) => c.id)
			return {
				ribbon,
				ids,
				first: ids[0] ?? null,
				last: ids.at(-1) ?? null,
				total: ids.length,
				offset: 0,
			}
		}),
	}
}
export function label(id: string) {
	return id.startsWith('photo-') ? id.slice(6, 12) : id
}
export function direction(lane: Lane, focus: string | null, step: number) {
	const i = focus === null ? -1 : lane.ids.indexOf(focus)
	return i < 0 ? lane.ids[0] : lane.ids[i + step]
}
