import { label, type Board } from './navigation'

export function Context({
	board,
	go,
	back,
	pending,
}: {
	board: Board
	go: (id: string) => void
	back?: () => void
	pending: boolean
}) {
	const [before, after] = board.source
	return (
		<div className="context" aria-label="Соседи в исходнике">
			<span>Исходник</span>
			<button
				disabled={!before || pending}
				title="Предыдущая в исходнике  ["
				onClick={() => before && go(before)}
			>
				{before ? '‹ ' + label(before) : 'Начало'}
			</button>
			<strong>{board.position ?? '—'}</strong>
			<button
				disabled={!after || pending}
				title="Следующая в исходнике  ]"
				onClick={() => after && go(after)}
			>
				{after ? label(after) + ' ›' : 'Конец'}
			</button>
			{back && (
				<button onClick={back} disabled={pending}>
					Вернуться
				</button>
			)}
		</div>
	)
}
