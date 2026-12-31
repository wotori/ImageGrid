import { useState } from 'react'
import { Dialog } from '../Dialog'
import type { Card, Edit, Options } from '../bridge/client'
import type { Lane } from '../context/navigation'
export function Annotations({
	card,
	lane,
	pending,
	options,
	edit,
	apply,
}: {
	card?: Card
	lane?: Lane
	pending: boolean
	options: Options
	edit: (edit: Edit) => void
	apply: (options: Options) => void
}) {
	const [open, setOpen] = useState(false)
	const index = lane && card ? lane.offset + lane.ids.indexOf(card.id) : -1
	const note = card?.note
	const close = () => setOpen(false)
	return (
		<div className="toolbar notes">
			<form
				className="filter"
				key={options.tag}
				onSubmit={(e) => {
					e.preventDefault()
					apply({
						...options,
						tag: String(new FormData(e.currentTarget).get('tag')).trim(),
					})
					;(document.activeElement as HTMLElement)?.blur()
				}}
			>
				<input
					aria-label="Тег"
					name="tag"
					placeholder="Поиск по тегу"
					defaultValue={options.tag}
				/>
				<button disabled={pending}>Найти</button>
				{options.tag && (
					<button
						type="button"
						disabled={pending}
						onClick={() => apply({ ...options, tag: '' })}
					>
						Сбросить фильтр
					</button>
				)}
			</form>
			<button
				disabled={pending}
				aria-pressed={options.presentation}
				onClick={() => apply({ ...options, presentation: !options.presentation })}
			>
				Порядок показа
			</button>
			{options.presentation && card && lane && !options.tag && (
				<>
					<button
						disabled={pending || index <= 0}
						onClick={() => edit({ op: 'reposition', item: card.id, index: 0 })}
					>
						В начало
					</button>
					<button
						disabled={pending || index <= 0}
						onClick={() => edit({ op: 'reposition', item: card.id, index: index - 1 })}
					>
						Раньше
					</button>
					<button
						disabled={pending || index >= lane.total - 1}
						onClick={() => edit({ op: 'reposition', item: card.id, index: index + 1 })}
					>
						Позже
					</button>
				</>
			)}
			{card && (
				<button disabled={pending} onClick={() => setOpen(true)}>
					Заметки и теги
				</button>
			)}
			{note && (
				<span className="tags" title={note.comment}>
					{note.bookmarked ? '★ ' : ''}
					{note.tags.map((t) => '#' + t).join(' ')}
				</span>
			)}
			{open && card && (
				<Dialog title={'Заметки · ' + card.title} close={close}>
					<form
						onSubmit={(e) => {
							e.preventDefault()
							const data = new FormData(e.currentTarget)
							const tags = [
								...new Set(
									String(data.get('tags'))
										.split(',')
										.map((t) => t.trim())
										.filter(Boolean),
								),
							].sort()
							edit({
								op: 'annotate',
								item: card.id,
								value: {
									tags,
									bookmarked: data.has('bookmarked'),
									comment: String(data.get('comment')),
									reference: String(data.get('reference')),
								},
							})
							close()
						}}
					>
						<label>
							Теги через запятую
							<input autoFocus name="tags" defaultValue={note?.tags.join(', ')} />
						</label>
						<label>
							<input
								type="checkbox"
								name="bookmarked"
								defaultChecked={note?.bookmarked}
							/>{' '}
							В закладки
						</label>
						<label>
							Комментарий к отбору
							<textarea name="comment" rows={3} defaultValue={note?.comment} />
						</label>
						<label>
							Заметка о референсе
							<textarea name="reference" rows={2} defaultValue={note?.reference} />
						</label>
						<div className="actions">
							<button type="button" onClick={close}>
								Отмена
							</button>
							<button className="primary" disabled={pending}>
								Сохранить
							</button>
						</div>
					</form>
				</Dialog>
			)}
		</div>
	)
}
