import { test, expect } from '@playwright/test'
import { mkdtempSync, cpSync, rmSync, mkdirSync, rmdirSync, renameSync, existsSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { build, start, connect } from './native'

test('S4 • Classic history, recovery and independent selections', async ({ page }, info) => {
	test.setTimeout(300_000)
	page.setDefaultTimeout(7500)
	const tmp = mkdtempSync(join(process.env.IG_S2_TEST_ROOT || tmpdir(), 'ig-s4-'))
	const project = join(tmp, 'project')
	const shoot = join(tmp, 'shoot')
	const fixture = '../../tests/fixtures/classic31/Trip.ImageGrid backup'
	cpSync(fixture, shoot, { recursive: true })
	const date = '20261231080000102'
	const interrupted = join(shoot, '.ImageGrid', '.saving-' + date)
	mkdirSync(interrupted)
	const bridge = build('src-tauri', '--example', 's2_bridge')
	let native = start(bridge, project)
	try {
		await page.exposeFunction('nativeFixture', async (cmd: string, args: any) => {
			const a = await native.call(cmd, args)
			if (cmd === 'thumbnail' && a.ok) a.ok = Buffer.from(a.ok).toString('base64')
			return a
		})
		const outside = await connect(page)
		const button = (name: string) => page.getByRole('button', { name, exact: true })
		const click = (name: string) => button(name).click()
		const confirm = button('Выбрать место для копии…')
		const dates = page.getByLabel('Снимок', { exact: true })
		await page.goto('/')
		await click('Импорт Classic…')
		await expect(confirm).toBeDisabled()
		await dates.selectOption(date)
		await expect(page.getByRole('alert')).toContainText('более ранний')
		await expect(confirm).toBeDisabled()
		await dates.selectOption('20261231080000101')
		await expect(confirm).toBeEnabled()
		await click('Отмена')
		expect(existsSync(project)).toBe(false)
		rmdirSync(interrupted)
		await button('Импорт Classic…').press('Enter')
		await dates.selectOption(date)
		await expect(confirm).toBeEnabled()
		await page.screenshot({ path: info.outputPath('classic.png') })
		await confirm.press('Enter')
		await expect(page.locator('footer span')).toContainText('E')
		await click('Print')
		await expect(button('Print')).toHaveAttribute('aria-pressed', 'true')
		await click('← К проектам')
		await native.close()
		renameSync(shoot, join(tmp, 'offline'))
		native = start(bridge, project)
		await page.reload()
		await click('Открыть проект…')
		await expect(button('Print')).toHaveAttribute('aria-pressed', 'true')
		expect(outside).toEqual([])
	} finally {
		await native.close()
		if (!process.env.IG_S2_TEST_ROOT) rmSync(tmp, { recursive: true, force: true })
	}
})
