import { expect, it } from 'vitest'
import contract from '../../../../contracts/v1/desktop/session.json'
import { accepts, client, type Action, type Edit } from './client'

it('matches the desktop_session transcript contract, including retries', async () => {
	let view = (await client.open('interview'))!
	const old = view
	for (const [i, step] of contract.steps.entries()) {
		const edit: Edit =
			step.op === 'move'
				? { op: 'move', item: contract.item, target: step.target! }
				: { op: step.op as 'undo' | 'redo' }
		const action: Action = { op: 'edit', id: String(i), revision: view.revision, edit }
		view = await client.request(view, action)
		expect(view.revision).toBe(step.delta)
		expect(view.cards[5].ribbon).toBe(step.ribbon)
		expect((await client.request(view, action)).replayed).toBe(true)
	}
	expect((await client.request(old, { op: 'focus', item: '02', revision: 0 })).conflict).toBe(
		true,
	)
	expect(accepts(view, old)).toBe(false)
	const film = await client.request(view, { op: 'window' }, 'film')
	expect(film.cards[5].ribbon).toBe('material')
	await client.close(view)
})

it('rejects a late response after A → B → A even with matching IDs', async () => {
	const a = (await client.open('interview'))!
	const late = client.request(a, { op: 'state' })
	await client.close(a)
	const b = (await client.open('posters'))!
	expect(accepts(b, await late)).toBe(false)
	await client.close(b)
	const again = (await client.open('interview'))!
	expect(accepts(again, await late)).toBe(false)
	await expect(client.request(a, { op: 'window' })).rejects.toThrow()
	await client.close(again)
})
