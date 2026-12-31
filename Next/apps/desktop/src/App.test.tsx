// @vitest-environment jsdom
import { afterEach, expect, it } from 'vitest'
import { cleanup, render, screen, fireEvent, waitFor } from '@testing-library/react'
import { App } from './App'
import { client } from './bridge/client'
import { mockIPC, clearMocks } from '@tauri-apps/api/mocks'
afterEach(() => {
	cleanup()
	clearMocks()
})

it('opens both offline examples and returns to the start screen', async () => {
	render(<App native={false} />)
	expect(screen.queryByText('Открыть проект…')).toBeNull()
	for (const [title, card] of [
		['Город на плёнке', 'Пауза в очереди'],
		['Тихий порт', 'Солнце'],
	]) {
		fireEvent.click(screen.getByText(title))
		await screen.findByRole('button', { name: new RegExp(card) })
		fireEvent.click(screen.getByText('← К проектам'))
		await screen.findByText('Проекты')
	}
})
it('recovers after an open error without exposing internal paths', async () => {
	render(
		<App
			api={{
				...client,
				open: async () => {
					throw new Error('/private/value')
				},
			}}
			native
		/>,
	)
	fireEvent.click(screen.getByText('Открыть проект…'))
	expect((await screen.findByRole('alert')).textContent).not.toContain('private')
	expect(screen.getByText('Проекты')).toBeTruthy()
})
it('moves the sixth item and restores it after undo', async () => {
	render(<App native={false} />)
	fireEvent.click(screen.getByText('Город на плёнке'))
	fireEvent.click(await screen.findByRole('button', { name: 'Финал' }))
	const card = () => screen.getByRole('button', { name: /Пауза в очереди/ })
	const heading = () => card().closest('section')?.querySelector('h2')?.textContent
	await waitFor(() => expect(heading()).toContain('Финал'))
	fireEvent.click(screen.getByText(/Отменить/))
	await waitFor(() => expect(heading()).toContain('Кандидаты'))
})

it('waits for durable confirmation and retries the same command after a lost reply', async () => {
	mockIPC(() => null)
	const ids: string[] = []
	let resume!: () => void
	const delay = new Promise<void>((r) => {
		resume = r
	})
	render(
		<App
			native
			api={{
				...client,
				async open() {
					return { ...(await client.open('interview'))!, example: undefined }
				},
				async request(v, a, s) {
					if (a.op !== 'edit') throw new Error()
					ids.push(a.id)
					const next = await client.request({ ...v, example: 'interview' }, a, s)
					if (ids.length === 1) {
						await delay
						throw new Error()
					}
					return { ...next, example: undefined }
				},
			}}
		/>,
	)
	fireEvent.click(screen.getByText('Открыть проект…'))
	fireEvent.click(await screen.findByRole('button', { name: 'Финал' }))
	expect(screen.queryByText(/На диске/)).toBeNull()
	expect(screen.getByText(/Сохранение…/)).toBeTruthy()
	resume()
	const retry = await screen.findByText('Повторить действие')
	expect(screen.getByText(/Ошибка записи/)).toBeTruthy()
	expect(screen.queryByText(/На диске/)).toBeNull()
	fireEvent.click(retry)
	await screen.findByText(/На диске/)
	expect(ids).toEqual([ids[0], ids[0]])
	expect(document.querySelector('.lane.active')?.getAttribute('aria-label')).toBe('Финал')
})
