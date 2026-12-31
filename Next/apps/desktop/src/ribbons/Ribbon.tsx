import { useLayoutEffect, useRef, useState } from 'react'
import { Artwork } from '../Artwork'
import { Thumbnail } from '../import/Thumbnail'
import { direction, label, type Lane } from '../context/navigation'
import { span } from './geometry'
import type { Card, View } from '../bridge/client'

function time(ms: number) {
	const minutes = Math.floor(ms / 60000)
	const seconds = ((ms % 60000) / 1000).toFixed(3).replace(/\.000$/, '')
	return String(minutes).padStart(2, '0') + ':' + (ms % 60000 < 10000 ? '0' : '') + seconds
}
function Content({ card: c, view, version }: { card: Card; view: View; version: number }) {
	return (
		<>
			{c.text ? (
				<>
					<span className="time">
						{time(c.startMs!)} – {time(c.endMs!)}
					</span>
					<span className="quote">{c.text}</span>
				</>
			) : view.example ? (
				<Artwork kind="posters" variant={Number(c.id)} />
			) : (
				<Thumbnail key={version} session={view.session} item={c.id} />
			)}
			<b>
				<small>{label(c.id).slice(0, 8)}</small>
				{c.title}
			</b>
		</>
	)
}
interface Props {
	name: string
	lane: Lane
	size: number
	view: View
	cards: Map<string, Card>
	version: number
	go: (id: string) => void
	pending: boolean
}
export function Ribbon({ name, lane, size, view, cards, version, go, pending }: Props) {
	const box = useRef<HTMLDivElement>(null)
	const [width, setWidth] = useState(760)
	const index = view.focus === null ? -1 : lane.ids.indexOf(view.focus)
	const cell = Math.min(size, Math.max(100, width - 8))
	const { from, to, shift, start, visible } = span(
		width - 8,
		cell,
		lane.ids.length,
		index < 0 ? (lane.offset ? 10 : 0) : index,
	)
	useLayoutEffect(() => {
		const el = box.current!
		if (typeof ResizeObserver === 'undefined') return
		const observer = new ResizeObserver(() => setWidth(el.clientWidth))
		observer.observe(el)
		return () => observer.disconnect()
	}, [])
	useLayoutEffect(() => {
		if (index < 0) return
		const current = box.current?.querySelector('[aria-pressed=true]')
		if (!current) return
		const reveal = () => current.scrollIntoView?.({ block: 'nearest', inline: 'nearest' })
		reveal()
		if (typeof ResizeObserver === 'undefined') return
		const observer = new ResizeObserver(reveal)
		const workspace = current.closest('main')
		if (workspace) observer.observe(workspace)
		window.addEventListener('resize', reveal)
		return () => {
			observer.disconnect()
			window.removeEventListener('resize', reveal)
		}
	}, [index, view.focus, width, size])
	const step = (d: number) =>
		index < 0
			? lane.ids[d < 0 ? start : Math.min(start + visible - 1, lane.ids.length - 1)]
			: direction(lane, view.focus, d)
	const wheel = useRef(0)
	return (
		<section className={'lane' + (index >= 0 ? ' active' : '')} aria-label={name}>
			<div className="lane-info">
				<h2>
					{name} <small>{lane.total}</small>
				</h2>
				<div className="steps">
					{[-1, 1].map((d) => {
						const target = step(d)
						return (
							<button
								key={d}
								disabled={pending || !target || !view.selection}
								aria-label={name + (d < 0 ? ' — назад' : ' — вперёд')}
								onClick={() => target && go(target)}
							>
								{d < 0 ? '‹' : '›'}
							</button>
						)
					})}
				</div>
			</div>
			<div
				className="viewport"
				ref={box}
				onWheel={(e) => {
					if (
						!pending &&
						Math.abs(e.deltaX) > Math.abs(e.deltaY) &&
						e.timeStamp - wheel.current > 100
					) {
						wheel.current = e.timeStamp
						const target = step(Math.sign(e.deltaX))
						if (target) go(target)
					}
				}}
			>
				{lane.total ? (
					<div className="strip" style={{ transform: 'translateX(' + shift + 'px)' }}>
						{lane.ids.slice(from, to).map((id, j) => {
							const c = cards.get(id)
							if (!c) return null
							const checked = id === view.focus
							const inFrame = from + j >= start && from + j < start + visible
							return (
								<button
									key={id}
									className="card"
									disabled={!view.selection}
									aria-pressed={checked}
									style={{ width: cell }}
									tabIndex={inFrame ? 0 : -1}
									aria-hidden={!inFrame}
									aria-label={
										label(id) + ' ' + c.title + (c.text ? ' ' + c.text : '')
									}
									onClick={() => !pending && go(id)}
								>
									<Content card={c} view={view} version={version} />
									{checked && (
										<span className="check" aria-hidden>
											✓
										</span>
									)}
								</button>
							)
						})}
					</div>
				) : (
					<span className="placeholder">Нет карточек</span>
				)}
			</div>
		</section>
	)
}
