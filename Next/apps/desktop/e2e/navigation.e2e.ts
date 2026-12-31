import { test, expect } from '@playwright/test'
test('source and ribbon steps keep the focused item visible after resize', async ({ page }) => {
	await page.goto('/')
	await page.getByText('Город на плёнке').click()
	const current = page.locator('.card[aria-pressed=true]')
	await page.getByRole('button', { name: 'Финал', exact: true }).click()
	await expect(page.locator('.context')).toContainText('05')
	await expect(page.locator('.context')).toContainText('07')
	await page.keyboard.press('ArrowRight')
	await expect(current).toContainText('09')
	await page.setViewportSize({ width: 790, height: 610 })
	await expect(current).toBeInViewport({ ratio: 0.99 })
	await page.keyboard.press('ArrowLeft')
	await expect(current).toContainText('06')
	await page.keyboard.press('BracketRight')
	await expect(current).toContainText('07')
	await page.keyboard.press('Escape')
	await expect(current).toContainText('06')
	await page.keyboard.press('Home')
	await expect(current).toContainText('02')
	await page.keyboard.press('End')
	await expect(current).toContainText('09')
})
for (const count of [1000, 100000])
	test('bounded DOM for ' + count + ' items', async ({ page }) => {
		await page.addInitScript((count) => {
			const ids = Array.from({ length: 20 }, (_, i) => String(count - 19 + i))
			Object.assign(window, {
				isTauri: true,
				__TAURI_INTERNALS__: {
					transformCallback() {
						return 1
					},
					async invoke(cmd: string) {
						if (cmd !== 'open_project') return null
						return {
							session: 'large',
							project: 'p',
							title: 'Large',
							revision: 1,
							selection: 's',
							selections: [{ id: 's', name: 'test' }],
							focus: String(count),
							count,
							offset: 0,
							cards: ids.map((id) => ({
								id,
								title: 'Item ' + id,
								text: 'Text',
								startMs: 0,
								endMs: 1,
								ribbon: 'material',
							})),
							board: {
								position: count,
								source: [String(count - 1), null],
								lanes: ['material', 'candidates', 'final'].map((ribbon, i) => ({
									ribbon,
									total: i ? 0 : count,
									ids: i ? [] : ids,
									offset: i ? 0 : count - 20,
									first: i ? null : '1',
									last: i ? null : String(count),
								})),
							},
						}
					},
				},
			})
		}, count)
		await page.goto('/')
		await page.getByText('Открыть проект…').click()
		const current = page.locator('.card[aria-pressed=true]')
		for (const width of [1180, 800]) {
			await page.setViewportSize({ width, height: 720 })
			await expect(current).toContainText('Item ' + count)
			await expect(current).toBeInViewport({ ratio: 0.99 })
			const mounted = await page.locator('.card').count()
			console.log({ count, width, mounted })
			expect(mounted).toBeLessThanOrEqual(10)
		}
	})

test('the footer never covers the current card after toolbar reflow', async ({ page }) => {
	await page.goto('/')
	await page.getByText('Город на плёнке').click()
	const card = page.locator('.card[aria-pressed=true]')
	await page.setViewportSize({ width: 760, height: 560 })
	await page.getByRole('button', { name: 'Порядок показа' }).click()
	await expect
		.poll(() =>
			card.evaluate(
				(el) =>
					el.getBoundingClientRect().bottom <=
					document.querySelector('footer')!.getBoundingClientRect().top,
			),
		)
		.toBe(true)
	await page.keyboard.press('Shift+ArrowDown')
	await expect
		.poll(() =>
			card.evaluate(
				(el) =>
					el.getBoundingClientRect().bottom <=
					document.querySelector('footer')!.getBoundingClientRect().top,
			),
		)
		.toBe(true)
})
