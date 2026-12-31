import {
	arrange,
	box,
	bounds,
	coord,
	frame,
	hit,
	key,
	limit,
	members,
	rotate,
	selected,
	transform,
	world,
	zoomAt,
	type Piece,
	type Photo,
	type Scene,
	type Point,
	type Rect,
	type Camera,
} from './model'
import { paint, Pictures, screen } from './render'

type Gesture = {
	mode: 'resize' | 'pan' | 'move' | 'marquee'
	origin: Point
	camera: Camera
	pointer: number
}
type Update = { nodes: Piece[]; active: Piece[]; canUndo: boolean; canRedo: boolean; zoom: number }
export class Board {
	nodes: Piece[]
	photos = new Map<string, Photo>()
	ids = new Set<string>()
	private camera: Camera = { x: 0, y: 0, scale: 1 }
	private previous: Piece[][] = []
	private next: Piece[][] = []
	private handle = 0
	private pictures: Pictures
	private observer: ResizeObserver
	private gesture?: Gesture
	private preview?: Piece[]
	private marquee?: Rect
	private space = false
	private pinch = 1
	private disposed = false
	constructor(
		private canvas: HTMLCanvasElement,
		session: string,
		scene: Scene,
		private update: (v: Update) => void,
		private save: (nodes: Piece[]) => void,
	) {
		this.nodes = scene.nodes
		this.pictures = new Pictures(session, () => this.draw())
		scene.photos.forEach((p) => this.photos.set(p.item, p))
		this.observer = new ResizeObserver(() => this.draw())
		this.observer.observe(canvas)
		canvas.addEventListener('wheel', this.wheel, { passive: false })
		canvas.addEventListener('gesturestart', this.pinchZoom, { passive: false })
		canvas.addEventListener('gesturechange', this.pinchZoom, { passive: false })
		window.addEventListener('blur', this.blur)
		this.fit()
	}
	dispose() {
		this.disposed = true
		this.observer.disconnect()
		this.pictures.close()
		this.canvas.removeEventListener('wheel', this.wheel)
		this.canvas.removeEventListener('gesturestart', this.pinchZoom)
		this.canvas.removeEventListener('gesturechange', this.pinchZoom)
		window.removeEventListener('blur', this.blur)
		cancelAnimationFrame(this.handle)
	}
	private draw() {
		if (this.handle || this.disposed) return
		this.handle = requestAnimationFrame(() => {
			this.handle = 0
			paint(
				this.canvas,
				this.camera,
				this.preview ?? this.nodes,
				this.photos,
				this.ids,
				this.pictures,
				this.marquee,
			)
		})
	}
	active() {
		return this.nodes.filter((n) => selected(n, this.ids))
	}
	private refresh() {
		this.draw()
		this.update({
			nodes: this.nodes,
			active: this.active(),
			canUndo: this.previous.length > 0,
			canRedo: this.next.length > 0,
			zoom: Math.round(this.camera.scale * 100),
		})
	}
	private commit(nodes: Piece[], chosen?: Piece[]) {
		if (this.gesture) return
		if (chosen) this.ids = new Set(chosen.map(key))
		if (JSON.stringify(nodes) !== JSON.stringify(this.nodes)) {
			this.previous = [...this.previous.slice(-49), this.nodes]
			this.next = []
			this.nodes = nodes
			this.save(nodes)
		}
		this.refresh()
	}
	history(redo = false) {
		if (this.gesture) return
		const destination = redo ? this.previous : this.next
		const nodes = (redo ? this.next : this.previous).pop()
		if (!nodes) return
		destination.push(this.nodes)
		this.nodes = nodes
		this.ids.clear()
		this.save(nodes)
		this.refresh()
	}
	fit(nodes = this.nodes) {
		this.camera = frame(
			bounds(nodes, this.photos),
			this.canvas.clientWidth,
			this.canvas.clientHeight,
		)
		this.refresh()
	}
	private center() {
		return { x: this.canvas.clientWidth / 2, y: this.canvas.clientHeight / 2 }
	}
	zoom(factor: number, p = this.center()) {
		if (this.gesture) return
		this.camera = zoomAt(this.camera, p, factor)
		this.refresh()
	}
	point(e: { clientX: number; clientY: number }) {
		const r = this.canvas.getBoundingClientRect()
		return { x: e.clientX - r.left, y: e.clientY - r.top }
	}
	// WKWebView reports trackpad magnification as a cumulative gesture scale.
	private pinchZoom = (event: Event) => {
		event.preventDefault()
		if (event.type === 'gesturestart') {
			this.pinch = 1
			return
		}
		const e = event as MouseEvent & { scale: number }
		if (!Number.isFinite(e.scale) || e.scale <= 0) return
		this.zoom(
			e.scale / this.pinch,
			Number.isFinite(e.clientX) && Number.isFinite(e.clientY)
				? this.point(e)
				: this.center(),
		)
		this.pinch = e.scale
	}
	private wheel = (e: WheelEvent) => {
		e.preventDefault()
		if (this.gesture) return
		if (e.shiftKey || (!e.ctrlKey && e.deltaX !== 0)) {
			this.camera.x -= e.deltaX || (e.shiftKey ? e.deltaY : 0)
			if (e.deltaX) this.camera.y -= e.deltaY
			this.draw()
		} else
			this.zoom(
				Math.exp(-Math.max(-200, Math.min(200, e.deltaY)) * (e.ctrlKey ? 0.012 : 0.002)),
				this.point(e),
			)
	}
	private centered(a: Piece, point?: Point) {
		const pos = world(this.camera, point ?? this.center())
		const b = box(a, this.photos)
		// A series of clicks should expose the previous image instead of hiding it completely.
		let x = coord(pos.x - b.w / 2),
			y = coord(pos.y - b.h / 2)
		while (!point && this.nodes.some((n) => n.x === x && n.y === y) && x < 1e8 && y < 1e8) {
			x = coord(x + 32)
			y = coord(y + 32)
		}
		return { ...a, x, y }
	}
	add(photos: Photo[], point?: Point) {
		if (this.gesture) return
		for (const p of photos) this.photos.set(p.item, p)
		const existing = new Set(this.nodes.map(key))
		const fresh: Piece[] = photos
			.filter((p) => !existing.has('p:' + p.item))
			.slice(0, limit - this.nodes.length)
			.map((p) => ({
				x: 0,
				y: 0,
				width: 220,
				turns: 0,
				group: null,
				content: { kind: 'photo', item: p.item },
			}))
		if (!fresh.length) {
			const entry = this.nodes.find(
				(n) => n.content.kind === 'photo' && n.content.item === photos[0]?.item,
			)
			if (entry) {
				const found = members(this.nodes, entry)
				this.ids = new Set(found.map(key))
				this.fit(found)
			}
			return
		}
		const b = bounds(this.nodes, this.photos)
		const placed =
			photos.length === 1
				? [this.centered(fresh[0], point)]
				: arrange(fresh, this.photos, {
						x: b.x,
						y: b.y + b.h + (this.nodes.length ? 60 : 0),
					})
		this.commit([...this.nodes, ...placed], placed)
		if (photos.length > 1) this.fit()
	}
	note(text: string, editing?: Piece) {
		const n: Piece = editing ?? {
			x: 0,
			y: 0,
			width: 215,
			group: null,
			turns: 0,
			content: { kind: 'note', key: crypto.randomUUID(), text },
		}
		if (n.content.kind !== 'note') return
		const value = { ...n, content: { ...n.content, text } }
		if (editing) this.commit(this.nodes.map((a) => (a === editing ? value : a)))
		else if (this.nodes.length < limit)
			this.commit([...this.nodes, this.centered(value)], [value])
	}
	remove() {
		this.commit(
			this.nodes.filter((p) => !selected(p, this.ids)),
			[],
		)
	}
	group(split = false) {
		if (this.ids.size < 2) return
		const id = split ? null : crypto.randomUUID()
		this.commit(this.nodes.map((n) => (selected(n, this.ids) ? { ...n, group: id } : n)))
	}
	turn() {
		this.commit(this.nodes.map((n) => (selected(n, this.ids) ? rotate(n, this.photos) : n)))
	}
	front() {
		this.commit([...this.nodes.filter((n) => !selected(n, this.ids)), ...this.active()])
	}
	pack() {
		const target = this.ids.size > 1 ? this.active() : this.nodes
		const arranged = arrange(target, this.photos, bounds(target, this.photos))
		const byId = new Map(arranged.map((n) => [key(n), n]))
		this.commit(this.nodes.map((n) => byId.get(key(n)) ?? n))
		this.fit()
	}
	private pick(p: Point) {
		const w = world(this.camera, p)
		for (let i = this.nodes.length - 1; i >= 0; i--) {
			const n = this.nodes[i]
			if (hit(box(n, this.photos), w)) return n
		}
	}
	private onHandle(p: Point) {
		const active = this.active()
		const b = screen(this.camera, bounds(active, this.photos))
		return active.length > 0 && Math.abs(p.x - b.x - b.w) < 11 && Math.abs(p.y - b.y - b.h) < 11
	}
	double(e: PointerEvent | MouseEvent) {
		const n = this.pick(this.point(e))
		if (n) this.fit(members(this.nodes, n))
		else this.fit()
	}
	down(e: PointerEvent) {
		if (this.gesture || e.button > 1) return
		const origin = this.point(e),
			n = this.pick(origin)
		const extend = e.shiftKey || e.ctrlKey || e.metaKey
		const pan = e.button === 1 || this.space
		const mode = pan
			? 'pan'
			: this.onHandle(origin)
				? 'resize'
				: n
					? 'move'
					: extend
						? 'marquee'
						: 'pan'
		if (!pan && mode !== 'resize') {
			if (n) {
				const keys = members(this.nodes, n).map(key)
				if (extend && selected(n, this.ids)) {
					keys.forEach((id) => this.ids.delete(id))
					this.refresh()
					return
				}
				if (!extend && !selected(n, this.ids)) this.ids.clear()
				keys.forEach((id) => this.ids.add(id))
			} else if (!extend) this.ids.clear()
		}
		this.canvas.focus({ preventScroll: true })
		this.canvas.setPointerCapture(e.pointerId)
		this.gesture = { mode, origin, camera: { ...this.camera }, pointer: e.pointerId }
		this.canvas.style.cursor =
			mode === 'pan'
				? 'grabbing'
				: mode === 'marquee'
					? 'crosshair'
					: mode === 'resize'
						? 'nwse-resize'
						: 'move'
		this.refresh()
	}
	move(e: PointerEvent) {
		const g = this.gesture,
			p = this.point(e)
		if (!g) {
			this.canvas.style.cursor = this.space
				? 'grab'
				: this.onHandle(p)
					? 'nwse-resize'
					: this.pick(p)
						? 'move'
						: 'grab'
			return
		}
		if (g.pointer !== e.pointerId) return
		const dx = p.x - g.origin.x,
			dy = p.y - g.origin.y
		if (g.mode === 'pan')
			this.camera = { x: g.camera.x + dx, y: g.camera.y + dy, scale: g.camera.scale }
		else if (g.mode === 'marquee')
			this.marquee = {
				x: Math.min(g.origin.x, p.x),
				y: Math.min(g.origin.y, p.y),
				w: Math.abs(dx),
				h: Math.abs(dy),
			}
		else
			this.preview = transform(
				this.nodes,
				this.ids,
				{ x: dx / g.camera.scale, y: dy / g.camera.scale },
				g.mode === 'resize',
				this.photos,
			)
		this.draw()
	}
	up(e: PointerEvent) {
		if (this.gesture?.pointer !== e.pointerId) return
		this.move(e)
		const preview = this.preview,
			rect = this.marquee
		if (rect) {
			for (const a of this.nodes) {
				const b = screen(this.camera, box(a, this.photos))
				if (
					b.x + b.w >= rect.x &&
					b.y + b.h >= rect.y &&
					b.x <= rect.x + rect.w &&
					b.y <= rect.y + rect.h
				) {
					members(this.nodes, a).forEach((n) => this.ids.add(key(n)))
				}
			}
		}
		this.cancel()
		if (preview) this.commit(preview)
		else this.refresh()
	}
	private blur = () => {
		this.space = false
		this.cancel()
	}
	cancel = () => {
		this.gesture = undefined
		this.preview = undefined
		this.marquee = undefined
		this.canvas.style.cursor = 'grab'
		this.draw()
	}
	keydown(e: KeyboardEvent) {
		if (this.gesture) {
			if (e.key === 'Escape') this.cancel()
			return true
		}
		const mod = e.ctrlKey || e.metaKey
		if (mod && e.code === 'KeyZ') this.history(e.shiftKey)
		else if (mod && e.code === 'KeyY') this.history(true)
		else if (mod && e.code === 'KeyA') {
			this.ids = new Set(this.nodes.map(key))
			this.refresh()
		} else if (mod && e.code === 'KeyG') this.group(e.shiftKey)
		else if (e.code === 'Space') {
			this.space = true
		} else if (e.code === 'Backspace' || e.code === 'Delete') this.remove()
		else if (e.code === 'KeyF') this.fit(this.ids.size ? this.active() : this.nodes)
		else if (e.key === 'Escape' && this.ids.size) {
			this.ids.clear()
			this.refresh()
		} else if (e.key === '+' || e.key === '=') this.zoom(1.25)
		else if (e.key === '-') this.zoom(0.8)
		else if (e.key.startsWith('Arrow') && this.ids.size) {
			const d = e.shiftKey ? 10 : 1
			this.commit(
				transform(
					this.nodes,
					this.ids,
					{
						x: e.key === 'ArrowRight' ? d : e.key === 'ArrowLeft' ? -d : 0,
						y: e.key === 'ArrowDown' ? d : e.key === 'ArrowUp' ? -d : 0,
					},
					false,
					this.photos,
				),
			)
		} else return false
		return true
	}
	keyup(e: KeyboardEvent) {
		if (e.code === 'Space') this.space = false
	}
}
export type { Update }
