import { test, expect } from '@playwright/test'
for (const [title, first, second, other] of [
	['Город на плёнке', 'Тизер', 'Фильм', 'Материал'],
	['Тихий порт', 'Печать', 'Экран', 'Финал'],
]) {
	test('independent selection history and shortcuts ' + first, async ({ page }) => {
		await page.goto('/')
		await page.getByText(title).click()
		const button = (name: string) => page.getByRole('button', { name, exact: true })
		const lane = page.locator('.lane.active')
		const at = (name: string) => expect(lane).toHaveAttribute('aria-label', name)
		const key = (name: string) => page.keyboard.press(name)
		await at('Кандидаты')
		await key('Shift+ArrowUp')
		await at('Финал')
		await key('F2')
		await expect(page.locator('.lane')).toHaveCount(1)
		await key('Escape')
		await expect(page.locator('.lane')).toHaveCount(3)
		await button(second).click()
		await key('Control+z')
		await at(other)
		await button(first).click()
		await at('Финал')
		await key('u')
		await at('Кандидаты')
		await key('Shift+ArrowDown')
		await at('Материал')
		await key('Shift+ArrowUp')
		await key('Meta+z')
		await at('Материал')
		await key('Shift+ArrowDown')
		await key('Control+Shift+z')
		await at('Кандидаты')
		await page.evaluate(() =>
			window.dispatchEvent(
				new KeyboardEvent('keydown', { code: 'ArrowUp', repeat: true, shiftKey: true }),
			),
		)
		await at('Кандидаты')
		await button('+ Отбор').click()
		const input = page.getByLabel('Название')
		await input.press('U')
		expect(
			await input.evaluate((el) =>
				el.dispatchEvent(
					new KeyboardEvent('keydown', {
						code: 'KeyE',
						key: 'У',
						bubbles: true,
						cancelable: true,
					}),
				),
			),
		).toBe(true)
		await page.keyboard.insertText('У')
		await expect(input).toHaveValue('UУ')
		await input.press('Enter')
		await expect(button('UУ')).toHaveAttribute('aria-pressed', 'true')
		await at('Материал')
		await button('Переименовать').click()
		await input.fill('Серия')
		await button('Сохранить').click()
		await expect(button('Серия')).toBeVisible()
		await button(first).click()
		await at('Кандидаты')
	})
}
