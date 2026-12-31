// @vitest-environment jsdom
import { afterEach, expect, it } from 'vitest'
import { cleanup, render, screen, fireEvent, waitFor } from '@testing-library/react'
import { App } from './App'
import { client } from './bridge/client'
afterEach(cleanup)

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
