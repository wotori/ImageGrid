import { describe, it, expect } from 'vitest'
import {
	arrange,
	box,
	bounds,
	frame,
	key,
	rotate,
	sameLayout,
	transform,
	world,
	zoomAt,
	type Piece,
	type Library,
} from './model'
const photos: Library = new Map([
	['a', { item: 'a', title: 'A', width: 200, height: 300, ribbon: 'final' }],
])
const first: Piece = {
	content: { kind: 'photo', item: 'a' },
	width: 200,
	x: -150,
	y: 42,
	group: null,
	turns: 0,
}
const memo: Piece = { ...first, x: 100, content: { kind: 'note', key: 'test', text: 'Sky' } }
describe('canvas geometry', () => {
	it('keeps the fixed image point under the cursor during zoom', () => {
		const c = frame(bounds([first, memo], photos), 1000, 800)
		const p = { x: 304, y: 222 }
		const z = zoomAt(c, p, 2.4)
		expect(world(c, p).x).toBeCloseTo(world(z, p).x)
		expect(world(c, p).y).toBeCloseTo(world(z, p).y)
	})
	it('rotates a poster around its centre without affecting note geometry', () => {
		const rotated = rotate(first, photos)
		expect(box(rotated, photos)).toEqual({ x: -200, y: 92, w: 300, h: 200 })
		expect(rotate(memo, photos)).toEqual(memo)
		expect(rotate(rotate(rotate(rotated, photos), photos), photos)).toEqual(first)
	})
	it('resizes around the selection corner and keeps every width valid', () => {
		const nodes = [first, memo]
		const ids = new Set(nodes.map(key))
		const next = transform(nodes, ids, { x: 450, y: 300 }, true, photos)
		expect(next[0]).toMatchObject({ width: 400, x: -150, y: 42 })
		expect(next[1]).toMatchObject({ width: 400, x: 350, y: 42 })
		expect(transform(nodes, ids, { x: -10000, y: 0 }, true, photos)[0].width).toBe(32)
		expect(nodes[0].width).toBe(200)
	})
	it('preserves order in a mixed-height pack and compares complete replies', () => {
		const pieces: Piece[] = [
			first,
			memo,
			...['c', 'd'].map((key) => ({
				...memo,
				content: { kind: 'note' as const, key, text: key },
			})),
		]
		const packed = arrange(pieces, photos, { x: 30, y: -60 })
		expect(packed.map(key)).toEqual(pieces.map(key))
		expect(packed[3].y).toBe(282)
		expect(sameLayout(packed, [...packed].reverse())).toBe(false)
		expect(sameLayout(packed, structuredClone(packed))).toBe(true)
		const changed = structuredClone(packed)
		if (changed[1].content.kind === 'note') changed[1].content.text = 'Sea'
		expect(sameLayout(packed, changed)).toBe(false)
	})
})
