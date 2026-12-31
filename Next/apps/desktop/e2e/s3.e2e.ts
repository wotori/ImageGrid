import { test, expect } from '@playwright/test'
import { execFileSync } from 'node:child_process'
import { build, offline, start, connect } from './native'
import { mkdtempSync, rmSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

test('S3 consent, partial results and recovery on disk', async ({ page }, info) => {
	test.setTimeout(300_000)
	const cli = build('../..', '--bin', 'imagegrid-next')
	const bridge = build('src-tauri', '--example', 's2_bridge')
	const tmp = mkdtempSync(join(process.env.IG_S2_TEST_ROOT || tmpdir(), 'ig-s3-'))
	const project = join(tmp, 'project')
	const input = join(tmp, 'input')
	execFileSync('python3', ['../../tests/fixtures/generate.py', input])
	const ig = (...args: string[]) =>
		JSON.parse(execFileSync(...offline(cli, '--json', ...args), { encoding: 'utf8' }))
	ig('project', 'create', project, 'harbor', 'Порт · зимняя серия')
	const ids = ig('import', project, 'seed', join(input, 'posters')).added
	ig('selection', 'create', project, 'main', 'Основной')
	ig('focus', project, 'main', ids[6])
	let native = await start(bridge, project)
	const calls: string[] = []
	try {
		await page.exposeFunction('nativeFixture', async (cmd: string, args: any) => {
			if (cmd === 'studio' && args.action.op === 'simulation')
				calls.push(args.action.action.kind)
			const answer = await native.call(cmd, args)
			if (cmd === 'studio' && args.action.op === 'simulation') {
				const raw = JSON.stringify(answer)
				for (const marker of ['Личная пометка', 's3-token', 's3-signed-url'])
					expect(raw).not.toContain(marker)
				if (args.action.action.kind === 'read') {
					const spoof = await native.call('studio', {
						...args,
						action: {
							op: 'simulation',
							action: {
								kind: 'review',
								scenario: 'normal',
								provider: 'local',
								price: 0,
							},
						},
					})
					expect(spoof.error).toBeTruthy()
				}
			}
			if (cmd === 'thumbnail' && answer.ok)
				answer.ok = Buffer.from(answer.ok).toString('base64')
			return answer
		})
		const outside = await connect(page)
		const button = (name: string) => page.getByRole('button', { name, exact: true })
		const click = (name: string) => button(name).click({ timeout: 9500 })
		const q = page.locator('.sim-queue')
		const open = async () => {
			await page.goto('/')
			await click('Открыть проект…')
			await click('Визуальный проект')
		}
		await open()
		await page
			.getByLabel('Задача', { exact: true })
			.fill('Зимний порт. Сохранить силуэт маяка и тёплый круг солнца.')
		await click('Сохранить версию B1')
		await expect(page.getByText('Бриф эскиза · B1', { exact: false })).toBeVisible()
		await click('+ Взять выбранную работу')
		await page.getByLabel('Заметка к референсу 1').fill('Личная пометка')
		await click('Смета и очередь')
		await click('Подключить симулятор')
		await page.getByLabel('Сценарий симуляции').selectOption('partial')
		await click('Проверить перед расчётом')
		await expect(q.locator('pre')).toContainText('Зимний порт')
		await expect(q).not.toContainText('Личная пометка')
		await expect(q.locator('.transfer img')).toBeVisible()
		expect(calls).not.toContain('quote')
		await click('Разрешить передачу и получить смету')
		await expect(q).toContainText('4 × 10 = 40 test-credit')
		expect(calls).not.toContain('reserve')
		await page.screenshot({ path: info.outputPath('quote.png') })
		await click('Подтвердить резерв · 40')
		await expect(q).toContainText('Резерв 60')
		expect(calls).not.toContain('send')
		await click('Отправить из очереди')
		await click('Проверить статусы')
		await click('Открыть A2')
		const focus = page.locator('.card[aria-pressed=true]')
		await expect(focus).toContainText('A2')
		await click('Финал')
		await expect(page.locator('.lane.active')).toHaveAttribute('aria-label', 'Финал')
		const final = ig('show', project, 'main').ribbons.final
		await click('← К проектам')
		await native.close()
		native = await start(bridge, project)
		await open()
		await click('Смета и очередь')
		await expect(q).toContainText('Офлайн')
		await expect(q).toContainText('готово 2 из 4')
		await expect(button('Отправить из очереди')).toBeDisabled()
		await click('Подключить симулятор')
		await click('Отправить из очереди')
		await click('Проверить статусы')
		await expect(q).toContainText('A3 · Отклонено')
		await expect(q).toContainText('A4 · Исход неизвестен')
		await expect(q).toContainText('Резерв 30')
		await expect(q).toContainText('Расход 60')
		await expect(button('Отправить из очереди')).toHaveCount(0)
		await expect(q.locator('.slot-row img')).toHaveCount(2)
		await page.screenshot({ path: info.outputPath('queue.png') })
		const archive = join(tmp, 'archive')
		ig('history', project, final[0], archive)
		const h = JSON.parse(readFileSync(join(archive, 'history.json'), 'utf8'))
		expect(h.simulatedBudget[0].charges.map((x: any) => x.spent)).toEqual([10, 10, 0, null])
		await click('Сверить')
		await click('Проверить статусы')
		await expect(q).toContainText('готово 3 из 4')
		await click('К проекту')
		await click('← К отбору')
		await expect(focus).toContainText('A2')
		expect(ig('show', project, 'main').ribbons.final).toEqual(final)
		expect(ig('items', project).items).toHaveLength(ids.length + 3)
		expect(calls.filter((c) => c === 'send')).toHaveLength(2)
		await click('Визуальный проект')
		await page.getByRole('combobox', { name: 'Число вариантов' }).selectOption('1')
		await click('Смета и очередь')
		await page.getByLabel('Сценарий симуляции').selectOption('drift')
		await click('Проверить перед расчётом')
		await click('Разрешить передачу и получить смету')
		await click('Подтвердить резерв · 10')
		await expect(q.getByRole('alert')).toContainText('Схема провайдера изменилась')
		await expect(q).toContainText('Доступно 10')
		expect(calls.filter((c) => c === 'send')).toHaveLength(2)
		await page.getByLabel('Сценарий симуляции').selectOption('interrupted')
		await click('Проверить перед расчётом')
		await click('Разрешить передачу и получить смету')
		await click('Подтвердить резерв · 10')
		await click('Отправить из очереди')
		await click('Проверить статусы')
		await expect(q).toContainText('Загрузка прервана')
		await expect(button('Повторить загрузку')).toBeEnabled({ timeout: 9500 })
		await click('Повторить загрузку')
		await expect(q).toContainText('готово 1 из 1')
		await expect(q).toContainText('Расход 80')
		expect(calls.filter((c) => c === 'send')).toHaveLength(3)
		expect(calls.filter((c) => c === 'quote')).toHaveLength(3)
		expect(outside).toEqual([])
		if (process.env.IG_S2_TEST_ROOT) console.log('S3 retained in ' + tmp)
	} finally {
		await native.close()
		if (!process.env.IG_S2_TEST_ROOT) rmSync(tmp, { recursive: true, force: true })
	}
})
