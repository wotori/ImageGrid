export type Point = { x: number; y: number }
export type Rect = Point & { w: number; h: number }
export type Camera = Point & { scale: number }
export type Photo = {
	item: string
	title: string
	ribbon: string
	width: number | null
	height: number | null
}
export type Content = { kind: 'photo'; item: string } | { kind: 'note'; key: string; text: string }
export type Piece = Point & { width: number; group: string | null; turns: number; content: Content }
export type Scene = { revision: number; nodes: Piece[]; photos: Photo[]; focus: string | null }
export type Library = Map<string, Photo>
export const limit = 512
export const clamp = (n: number, min: number, max: number) => Math.min(max, Math.max(min, n))
export const coord = (n: number) => clamp(Math.round(n), -1e8, 1e8)
export const key = (a: Piece) =>
	a.content.kind === 'photo' ? 'p:' + a.content.item : 'n:' + a.content.key
export const selected = (a: Piece, ids: Set<string>) => ids.has(key(a))
export function members(nodes: Piece[], a: Piece) {
	return a.group ? nodes.filter((p) => p.group === a.group) : [a]
}
export function box(a: Piece, photos: Library): Rect {
	const p = a.content.kind === 'photo' ? photos.get(a.content.item) : undefined
	const ratio =
		a.content.kind === 'note'
			? 0.68
			: p?.height && p.width
				? clamp(p.height / p.width, 0.12, 8)
				: 1
	const [w, h] = a.turns % 2 ? [a.width * ratio, a.width] : [a.width, a.width * ratio]
	return { x: a.x, y: a.y, w, h }
}
export function bounds(nodes: Piece[], photos: Library): Rect {
	if (!nodes.length) return { x: 0, y: 0, w: 0, h: 0 }
	const boxes = nodes.map((n) => box(n, photos))
	const x = Math.min(...boxes.map((b) => b.x)),
		y = Math.min(...boxes.map((b) => b.y))
	return {
		x,
		y,
		w: Math.max(...boxes.map((b) => b.x + b.w)) - x,
		h: Math.max(...boxes.map((b) => b.y + b.h)) - y,
	}
}
export function frame(b: Rect, width: number, height: number): Camera {
	const scale =
		b.w && b.h ? clamp(Math.min((width - 108) / b.w, (height - 160) / b.h), 0.000001, 2) : 1
	return {
		x: width / 2 - (b.x + b.w / 2) * scale,
		y: height / 2 - (b.h ? 10 : 0) - (b.y + b.h / 2) * scale,
		scale,
	}
}
export function world(c: Camera, p: Point): Point {
	return { x: (p.x - c.x) / c.scale, y: (p.y - c.y) / c.scale }
}
export function zoomAt(c: Camera, p: Point, factor: number): Camera {
	const scale = clamp(c.scale * factor, 0.000001, 14)
	const w = world(c, p)
	return { x: p.x - w.x * scale, y: p.y - w.y * scale, scale }
}
export function hit(b: Rect, p: Point) {
	return p.x >= b.x && p.x <= b.x + b.w && p.y >= b.y && p.y <= b.y + b.h
}
export function arrange(nodes: Piece[], photos: Library, p: Point): Piece[] {
	const cols = Math.ceil(Math.sqrt(nodes.length * 1.35))
	const rows: Piece[] = []
	let top = p.y
	for (let i = 0; i < nodes.length; i += cols) {
		const row = nodes.slice(i, i + cols)
		let x = p.x,
			height = 0
		for (const a of row) {
			const entry = { ...a, x: coord(x), y: coord(top) }
			rows.push(entry)
			const b = box(entry, photos)
			x += b.w + 24
			height = Math.max(height, b.h)
		}
		top += height + 42
	}
	return rows
}
export function rotate(a: Piece, photos: Library): Piece {
	if (a.content.kind === 'note') return a
	const b = box(a, photos)
	return {
		...a,
		x: coord(b.x + (b.w - b.h) / 2),
		y: coord(b.y + (b.h - b.w) / 2),
		turns: (a.turns + 1) % 4,
	}
}
export function transform(
	nodes: Piece[],
	ids: Set<string>,
	delta: Point,
	resize: boolean,
	photos: Library,
) {
	const target = nodes.filter((n) => selected(n, ids))
	if (!target.length) return nodes
	const b = bounds(target, photos)
	const factor = resize
		? clamp(
				1 + (delta.x * b.w + delta.y * b.h) / (b.w * b.w + b.h * b.h),
				32 / Math.min(...target.map((a) => a.width)),
				8192 / Math.max(...target.map((a) => a.width)),
			)
		: 1
	const dx = resize ? 0 : delta.x,
		dy = resize ? 0 : delta.y
	return nodes.map((n) =>
		!selected(n, ids)
			? n
			: {
					...n,
					x: coord(b.x + (n.x - b.x) * factor + dx),
					y: coord(b.y + (n.y - b.y) * factor + dy),
					width: Math.round(n.width * factor),
				},
	)
}

export function sameLayout(left: Piece[], right: Piece[]) {
	return (
		left.length === right.length &&
		left.every((a, i) => {
			const b = right[i]
			return (
				key(a) === key(b) &&
				a.x === b.x &&
				a.y === b.y &&
				a.width === b.width &&
				a.turns === b.turns &&
				a.group === b.group &&
				(a.content.kind === 'photo' ||
					(b.content.kind === 'note' && a.content.text === b.content.text))
			)
		})
	)
}
