import { expect, test } from '@playwright/test'
import { readFileSync } from 'node:fs'

test('browser examples work offline without privileged commands', async ({ page }) => {
	const external: string[] = []
	page.on('request', (req) => {
		if (!req.url().startsWith('http://127.0.0.1:1421/')) external.push(req.url())
	})
	await page.goto('/')
	await expect(page.getByText('Открыть проект…')).toHaveCount(0)
	await page.getByText('Город на плёнке').click()
	await expect(page.getByText('00:26 – 00:32')).toBeVisible()
	await page.getByRole('button', { name: 'Финал', exact: true }).click()
	await expect(page.locator('section').first()).toContainText('Пауза в очереди')
	await page.getByText('← К проектам').click()
	await page.getByText('Тихий порт').click()
	await expect(page.locator('.card')).toHaveCount(12)
	expect(external).toEqual([])
})

test('a late native thumbnail cannot replace a matching card in another session', async ({
	page,
}) => {
	const pixel = (name: string) => [
		...readFileSync('../../tests/fixtures/import/' + name + '/Один кадр % #.png'),
	]
	await page.addInitScript(
		({ left, right }) => {
			let count = 0
			Object.assign(window, {
				isTauri: true,
				__TAURI_INTERNALS__: {
					transformCallback(callback: (payload: unknown) => void) {
						window.addEventListener(
							'mock-drop',
							() => callback({ message: null, index: 0 }),
							{ once: true },
						)
						return 1
					},
					async invoke(cmd: string, args: { session: string; choice: string }) {
						if (cmd === 'open_project') {
							const key = ++count === 1 ? 'A' : 'B'
							return {
								session: key,
								project: 'same',
								title: key,
								revision: 0,
								selection: 't',
								selections: [{ id: 't', name: 'test' }],
								focus: '06',
								cards: [{ id: '06', title: 'Кадр % #', ribbon: 'final' }],
								count: 1,
								offset: 0,
							}
						}
						if (cmd === 'thumbnail') {
							if (args.session === 'A') {
								document.body.dataset.waiting = 'true'
								await new Promise((resolve) =>
									window.addEventListener('release', resolve, { once: true }),
								)
								document.body.dataset.released = 'true'
								return new Uint8Array(left).buffer
							}
							return new Uint8Array(right).buffer
						}
						if (
							cmd === 'choose_inputs' &&
							(args.choice === 'folder' || args.choice === 'drop')
						) {
							return {
								session: args.session,
								token: 'preview',
								files: ['A/Один кадр % #.png'],
								new_items: 1,
								repeated: 2,
								skipped: 0,
								unsupported: 1,
								unsupported_names: ['notes.txt'],
							}
						}
						return null
					},
				},
			})
		},
		{ left: pixel('A'), right: pixel('B') },
	)
	await page.goto('/')
	await page.getByText('Открыть проект…').click()
	await expect(page.locator('body')).toHaveAttribute('data-waiting', 'true')
	await page.getByText('← К проектам').click()
	await page.getByText('Открыть проект…').click()
	await expect(page.locator('img.thumb')).toBeVisible()
	const src = await page.locator('img.thumb').getAttribute('src')
	await page.evaluate(() => window.dispatchEvent(new Event('release')))
	await expect(page.locator('body')).toHaveAttribute('data-released', 'true')
	await page.getByText('Папка…').click()
	await expect(page.getByRole('dialog')).toContainText('Повторных — 2')
	await expect(page.getByRole('dialog')).toContainText('A/Один кадр % #.png')
	await expect(page.getByRole('dialog')).toContainText('notes.txt')
	await page.getByText('Отмена', { exact: true }).click()
	await expect(page.locator('img.thumb')).toHaveAttribute('src', src!)
	await page.evaluate(() => window.dispatchEvent(new Event('mock-drop')))
	await expect(page.getByRole('dialog')).toContainText('Новых карточек — 1')
})
