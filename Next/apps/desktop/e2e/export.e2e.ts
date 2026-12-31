import { test, expect } from '@playwright/test'
test('delivery is explicit, cancellation is visible and a private copy checks all sources', async ({
	page,
}) => {
	await page.addInitScript(() => {
		let cancel: () => void = () => {}
		let calls = 0
		Object.assign(window, {
			isTauri: true,
			__TAURI_INTERNALS__: {
				transformCallback: () => 1,
				async invoke(
					cmd: string,
					data: { selection: string | null; token: string; target: object },
				) {
					if (cmd === 'open_project')
						return {
							session: 'a',
							title: 'Проект',
							revision: 4,
							project: 'p',
							count: 1,
							selection: 's',
							selections: [{ id: 's', name: 'Тизер' }],
							focus: '06',
							cards: [
								{
									id: '06',
									title: 'Строка',
									text: 'Текст',
									startMs: 1,
									endMs: 3,
									ribbon: 'final',
								},
							],
						}
					if (cmd === 'export_preview')
						return data.selection
							? { count: 1, missing: 0, photos: 0 }
							: { count: 12, missing: 1, photos: 2 }
					if (cmd === 'export_project') {
						document.body.dataset.target = JSON.stringify(data.target)
						if (calls++ === 0)
							return new Promise((_, reject) => {
								cancel = () => reject('Операция отменена.')
							})
						if (calls === 2) throw 'Недостаточно места на диске.'
						return true
					}
					if (cmd === 'cancel_export') {
						cancel()
						return true
					}
					return null
				},
			},
		})
	})
	await page.goto('/')
	const button = (name: string) => page.getByRole('button', { name, exact: true })
	await button('Открыть проект…').click()
	await button('Экспорт…').click()
	const dialog = page.getByRole('dialog')
	await expect(dialog).toContainText('Тизер · Финал')
	const save = button('Выбрать место…')
	await save.click()
	await expect(page.locator('body')).toHaveAttribute(
		'data-target',
		JSON.stringify({ kind: 'final', selection: 's', format: 'list', presentation: false }),
	)
	await button('Прервать').click()
	await expect(dialog).toContainText('Операция отменена.')
	await expect(dialog).not.toContainText('Готово')
	await button('Копия проекта').click()
	await expect(dialog).toContainText('Недоступных оригиналов · 1')
	await expect(save).toBeDisabled()
	await dialog.getByRole('button', { name: 'Финал', exact: true }).click()
	await dialog.getByRole('combobox').selectOption('originals')
	await expect(dialog).toContainText('EXIF и координаты')
	await dialog.getByRole('checkbox').check()
	await save.click()
	await expect(dialog).toContainText('Недостаточно места')
	await expect(dialog).not.toContainText('Готово')
	await save.click()
	await expect(dialog).toContainText('Готово')
	await expect(page.locator('body')).toHaveAttribute(
		'data-target',
		JSON.stringify({ kind: 'final', selection: 's', format: 'originals', presentation: true }),
	)
})
