import { useEffect, useState } from 'react'
import { api, compare, message, type NodeInfo } from './model'
import { Thumbnail } from '../import/Thumbnail'
function Info({ node, session, zoom }: { node: NodeInfo; session: string; zoom: number }) {
	const asset = node.graph.nodes[0],
		run = node.run
	const slot = run?.slots.find((s) => s.item === asset.item)
	const request = run?.snapshot.request
	return (
		<article>
			<h3>
				{asset.title} · {run ? 'Серия ' + run.label : 'Исходник'}
			</h3>
			<div className="still" style={{ height: zoom }}>
				{asset.available ? (
					<Thumbnail session={session} item={asset.item} />
				) : (
					<p>Оригинал недоступен</p>
				)}
			</div>
			{run && (
				<>
					<small>
						Бриф B{run.snapshot.brief.id} · {request?.model} · {request?.params.aspect}{' '}
						· ×{request?.params.count}
					</small>
					<pre>{request?.prompt}</pre>
					<small>
						Фактическая модель · {slot?.actual?.model ?? 'неизвестно'} · seed{' '}
						{slot?.actual?.seed ?? 'неизвестен'}
						{run.snapshot.schema === 2 && (
							<> · Расход {slot?.actual?.credits ?? 'неизвестен'} test-credit</>
						)}
					</small>
					{slot?.actual?.adjusted_prompt && <pre>{slot.actual.adjusted_prompt}</pre>}
					<p>Что сохранить · {run.snapshot.draft.keep || '—'}</p>
					{run.snapshot.draft.refs.map((r, i) => (
						<div key={i}>
							{i + 1} · {r.role} · {r.attach ? 'PNG' : 'идея'} {r.note}
						</div>
					))}
				</>
			)}
		</article>
	)
}
export function History({
	session,
	start,
	back,
	branch,
}: {
	session: string
	start: NodeInfo
	back: () => void
	branch: (node: NodeInfo) => void
}) {
	const [node, setNode] = useState(start)
	const [zoom, setZoom] = useState(290)
	const [pending, setPending] = useState(false)
	const [error, setError] = useState('')
	const other = node.graph.nodes[0]
	const comparing = start.graph.nodes[0].item !== other.item
	const [peer, setPeer] = useState<NodeInfo>()
	const left = peer ?? start
	const changed = left.run && node.run ? compare(left.run.snapshot, node.run.snapshot) : []
	useEffect(() => {
		setNode(start)
		setPeer(undefined)
	}, [start])
	async function open(item: string) {
		setPending(true)
		setError('')
		try {
			setNode(await api<NodeInfo>(session, 'node', { item }))
		} catch (e) {
			setError(message(e))
		} finally {
			setPending(false)
		}
	}
	return (
		<div className="history">
			<div className="spread">
				<button onClick={back}>← Вернуться к лентам</button>
				<label>
					Масштаб сравнения{' '}
					<input
						type="range"
						min={150}
						max={640}
						value={zoom}
						onChange={(e) => setZoom(Number(e.target.value))}
					/>
				</label>
				<button disabled={pending} onClick={() => setPeer(node)}>
					Закрепить для сравнения
				</button>
				<button
					className="primary"
					disabled={pending || !other.available || !other.image}
					onClick={() => branch(node)}
				>
					Начать ветку отсюда
				</button>
			</div>
			{error && <p role="alert">{error}</p>}
			<div className="links">
				{comparing && (
					<button disabled={pending} onClick={() => setNode(start)}>
						К выбранной работе
					</button>
				)}
				{node.graph.links.map((link) => {
					const parent = link.child === other.item
					const target = parent ? link.parent : link.child
					const a = node.graph.nodes.find((n) => n.item === target)!
					return (
						<button
							disabled={pending}
							key={link.child + ':' + link.position}
							onClick={() => open(target)}
						>
							{parent ? 'Источник' : 'Потомок'} · {a.title} · {link.role}
							{!a.available ? ' · нет файла' : ''}
						</button>
					)
				})}
				{!node.graph.links.length && <p>Пока нет связей</p>}
				{node.graph.more && <small>Показана часть ближайших связей</small>}
			</div>
			{changed.length > 0 && <p>Изменились · {changed.join(' · ')}</p>}
			<div className="side-by-side">
				{left.graph.nodes[0].item !== other.item && (
					<Info session={session} node={left} zoom={zoom} />
				)}
				<Info session={session} node={node} zoom={zoom} />
			</div>
		</div>
	)
}
