import { invoke } from '@tauri-apps/api/core'
import { box, bounds, selected, type Camera, type Piece, type Library, type Rect } from './model'

// Decode only visible items. Two simultaneous reads share the native worker
// budget with the shelf. Keep small previews distinct from zoomed detail.
export class Pictures {
	private cache = new Map<string, HTMLImageElement | null>()
	private running = new Set<string>()
	private wanted = new Map<string, { item: string; side: number }>()
	private disposed = false
	constructor(
		private session: string,
		private repaint: () => void,
	) {}
	begin() {
		this.wanted.clear()
	}
	get(item: string, detail: boolean) {
		const id = (detail ? 'L' : 'S') + item
		if (this.cache.has(id)) {
			const image = this.cache.get(id)
			this.cache.delete(id)
			this.cache.set(id, image ?? null)
			return image
		}
		this.wanted.set(id, { item, side: detail ? 512 : 128 })
		return this.cache.get((detail ? 'S' : 'L') + item)
	}
	finish() {
		if (this.disposed) return
		for (const [id, job] of this.wanted) {
			if (this.running.size >= 2) break
			if (this.running.has(id) || this.cache.has(id)) continue
			this.running.add(id)
			void this.load(id, job.item, job.side)
		}
	}
	private async load(id: string, item: string, side: number) {
		let url: string | undefined
		try {
			const bytes = await invoke<ArrayBuffer>('thumbnail', {
				session: this.session,
				item,
				side,
			})
			if (this.disposed) return
			const img = new Image()
			url = URL.createObjectURL(new Blob([bytes], { type: 'image/png' }))
			img.src = url
			await img.decode()
			if (!this.disposed) this.cache.set(id, img)
		} catch {
			if (!this.disposed) this.cache.set(id, null)
		} finally {
			if (url) URL.revokeObjectURL(url)
			this.running.delete(id)
			this.wanted.delete(id)
			if (!this.disposed) {
				const same = [...this.cache.keys()].filter((k) => k[0] === id[0])
				if (same.length > (side === 512 ? 48 : 512)) this.cache.delete(same[0])
				this.repaint()
			}
		}
	}
	close() {
		this.disposed = true
		this.cache.clear()
		this.wanted.clear()
	}
}
function note(ctx: CanvasRenderingContext2D, b: Rect, text: string) {
	ctx.fillStyle = '#f8d99a'
	ctx.fillRect(b.x, b.y, b.w, b.h)
	if (b.w < 30) return
	const pad = b.w * 0.072
	ctx.fillStyle = '#453324'
	const size = b.w * (text.length < 65 ? 0.078 : text.length < 155 ? 0.057 : 0.041)
	ctx.font = '500 ' + size + 'px system-ui'
	const lines: string[] = []
	for (const paragraph of text.split('\n')) {
		let line = ''
		for (const word of paragraph.split(/(\s+)/)) {
			if (line && ctx.measureText(line + word).width > b.w - pad * 2) {
				lines.push(line)
				line = ''
			}
			line += word
		}
		lines.push(line)
	}
	const max = Math.floor((b.h - pad * 2) / (size * 1.28))
	lines
		.slice(0, max)
		.forEach((line, i) =>
			ctx.fillText(
				line + (i === max - 1 && lines.length > max ? '…' : ''),
				b.x + pad,
				b.y + pad + (i + 0.85) * size * 1.28,
				b.w - pad * 2,
			),
		)
}
export function screen(c: Camera, b: Rect): Rect {
	return { x: c.x + b.x * c.scale, y: c.y + b.y * c.scale, w: b.w * c.scale, h: b.h * c.scale }
}
export function paint(
	canvas: HTMLCanvasElement,
	c: Camera,
	nodes: Piece[],
	photos: Library,
	ids: Set<string>,
	pics: Pictures,
	marquee?: Rect,
) {
	const ctx = canvas.getContext('2d')!
	const dpr = Math.min(window.devicePixelRatio || 1, 2)
	const w = canvas.clientWidth,
		h = canvas.clientHeight
	if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
		canvas.width = Math.round(w * dpr)
		canvas.height = Math.round(h * dpr)
	}
	ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
	ctx.clearRect(0, 0, w, h)
	// Keep the grid legible across zoom levels, including distant clusters.
	const spacing = 28 * 2 ** (Math.log2(c.scale) - Math.floor(Math.log2(c.scale)))
	ctx.fillStyle = '#ffffff1a'
	for (let x = c.x % spacing; x < w; x += spacing)
		for (let y = c.y % spacing; y < h; y += spacing)
			ctx.fillRect(Math.round(x), Math.round(y), 1.4, 1.4)
	pics.begin()
	const visible = nodes
		.map((a) => ({ a, b: screen(c, box(a, photos)) }))
		.filter(({ b }) => b.x < w && b.y < h && b.x + b.w > 0 && b.y + b.h > 0)
	const detailed = new Set(
		visible
			.filter(({ a, b }) => a.content.kind === 'photo' && Math.max(b.w, b.h) * dpr > 155)
			.sort((a, b) => Number(selected(b.a, ids)) - Number(selected(a.a, ids)))
			.slice(0, 40)
			.map(({ a }) => a),
	)
	for (const { a, b } of visible) {
		const { x, y, w: width, h: height } = b
		ctx.save()
		if (a.content.kind === 'note') note(ctx, b, a.content.text)
		else {
			const thumb = pics.get(a.content.item, detailed.has(a))
			ctx.fillStyle = '#26282d'
			ctx.fillRect(x, y, width, height)
			if (thumb) {
				const ratio = Math.min(
					(a.turns % 2 ? height : width) / thumb.width,
					(a.turns % 2 ? width : height) / thumb.height,
				)
				ctx.save()
				ctx.translate(x + width / 2, y + height / 2)
				ctx.rotate((a.turns * Math.PI) / 2)
				ctx.drawImage(
					thumb,
					(-thumb.width * ratio) / 2,
					(-thumb.height * ratio) / 2,
					thumb.width * ratio,
					thumb.height * ratio,
				)
				ctx.restore()
			} else if (thumb === null && width > 70) {
				ctx.fillStyle = '#ebb487'
				ctx.font = '12px system-ui'
				ctx.fillText('Нет файла', x + 6, y + height / 2, width - 10)
			}
			if (width >= 70 && height >= 48) {
				const meta = photos.get(a.content.item)
				ctx.fillStyle = meta?.ribbon === 'final' ? '#addfc2' : '#bcbec6'
				ctx.font = '12px system-ui'
				ctx.fillText(
					(meta?.ribbon === 'final' ? '★  ' : '') + (meta?.title ?? ''),
					x,
					y + height + 17,
					width,
				)
			}
		}
		if (selected(a, ids)) {
			ctx.strokeStyle = '#ff9063'
			ctx.lineWidth = 2
			ctx.strokeRect(x - 2, y - 2, width + 4, height + 4)
		}
		ctx.restore()
	}
	pics.finish()
	const active = nodes.filter((n) => selected(n, ids))
	if (active.length) {
		const b = screen(c, bounds(active, photos))
		ctx.save()
		if (active.length > 1) {
			ctx.strokeStyle = '#ffad86'
			ctx.setLineDash([5, 4])
			ctx.strokeRect(b.x - 6, b.y - 6, b.w + 12, b.h + 12)
		}
		ctx.fillStyle = '#ff966c'
		ctx.fillRect(b.x + b.w - 5, b.y + b.h - 5, 12, 12)
		ctx.restore()
	}
	if (marquee) {
		ctx.fillStyle = '#ff875720'
		ctx.strokeStyle = '#ff9969'
		ctx.fillRect(marquee.x, marquee.y, marquee.w, marquee.h)
		ctx.strokeRect(marquee.x, marquee.y, marquee.w, marquee.h)
	}
}
