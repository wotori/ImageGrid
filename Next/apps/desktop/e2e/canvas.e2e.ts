import { test, expect } from '@playwright/test'
import { execFileSync } from 'node:child_process'
import { build, offline, start, connect } from './native'
import { mkdtempSync, rmSync, copyFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import type { Piece } from '../src/features/canvas/model'

test('Canvas keeps a selection intact through edits, close and native restart', async ({
	page,
}, info) => {
	test.setTimeout(300_000)
	const cli = build('../..', '--bin', 'imagegrid-next')
	const bridge = build('src-tauri', '--example', 's2_bridge')
	const tmp = mkdtempSync(join(process.env.IG_S2_TEST_ROOT || tmpdir(), 'ig-canvas-'))
	const project = join(tmp, 'project')
	const input = join(tmp, 'input')
	execFileSync('python3', ['../../tests/fixtures/generate.py', input])
	const ig = (...args: string[]) =>
		JSON.parse(execFileSync(...offline(cli, '--json', ...args), { encoding: 'utf8' }))
	ig('project', 'create', project, 'harbor', 'Зимний порт')
	const ids = ig('import', project, 'seed', join(input, 'posters')).added
	ig('selection', 'create', project, 'main', 'Афиша')
	ig('focus', project, 'main', ids[6])
	let native = await start(bridge, project)
	let session = ''
	let saved: Piece[] = []
	let writes = 0
	let dropResponse = false
	try {
		await page.exposeFunction('nativeFixture', async (cmd: string, args: any) => {
			const answer = await native.call(cmd, args)
			if (cmd === 'open_project' && answer.ok) session = answer.ok.session
			if (cmd === 'studio' && args.action.op === 'save_canvas' && answer.ok) {
				saved = args.action.nodes
				writes++
				if (dropResponse) {
					dropResponse = false
					return { error: 'Ответ потерян' }
				}
			}
			if (cmd === 'thumbnail' && answer.ok)
				answer.ok = Buffer.from(answer.ok).toString('base64')
			return answer
		})
		const outside = await connect(page)
		const button = (name: string) => page.getByRole('button', { name, exact: true })
		const click = (name: string) => button(name).click({ timeout: 9500 })
		const open = async () => {
			await page.goto('/')
			await click('Открыть проект…')
		}
		const stable = async (n: number) =>
			expect(page.locator('.cv-status')).toContainText('На диске · ' + n + ' /')
		const disk = async () =>
			(await native.call('studio', { session, action: { op: 'canvas', selection: 'main' } }))
				.ok
		await open()
		await click('Визуальный проект')
		await page
			.getByLabel('Задача', { exact: true })
			.fill('Плакат фестиваля. Сохранить силуэт маяка и тёплый круг солнца.')
		await click('Сохранить версию B1')
		await expect(page.getByText('Бриф эскиза · B1', { exact: false })).toBeVisible()
		await click('+ Взять выбранную работу')
		await click('Проверить запрос')
		await click('Создать демо-серию')
		await expect(button('A3 · Готово')).toBeVisible({ timeout: 20000 })
		await click('← К отбору')
		const initial = ig('show', project, 'main')
		await click('Холст')
		await stable(0)
		const canvas = page.locator('.cv-stage canvas')
		const rect = (await canvas.boundingBox())!
		const x = rect.x + rect.width / 2,
			y = rect.y + rect.height / 2
		await click('На холст · A1')
		await stable(1)
		const first = saved[0]
		const mouse = page.mouse
		await mouse.move(x, y)
		await mouse.down()
		await mouse.move(x - 180, y - 20, { steps: 14 })
		expect(writes).toBe(1)
		await mouse.up()
		await stable(1)
		expect(saved[0].x).toBe(first.x - 180)
		expect(writes).toBe(2)
		await mouse.move(x - 70, y + 145)
		await mouse.down()
		await mouse.move(x - 42, y + 180, { steps: 4 })
		await mouse.up()
		await stable(1)
		expect(saved[0].width).toBeGreaterThan(first.width)
		dropResponse = true
		await click('Повернуть')
		await stable(1)
		expect(saved[0].turns).toBe(1)
		await click('Отменить на холсте')
		await stable(1)
		expect(saved[0].turns).toBe(0)
		const second = button('На холст · A2')
		const origin = (await second.boundingBox())!
		await mouse.move(origin.x + 12, origin.y + 16)
		await mouse.down()
		await mouse.move(x + 50, y, { steps: 5 })
		await expect(page.locator('.cv-ghost')).toBeVisible()
		await page.keyboard.press('Escape')
		await mouse.up()
		await expect(page.locator('.cv-ghost')).toBeHidden()
		await stable(1)
		await second.dragTo(canvas, {
			targetPosition: { x: rect.width / 2 + 128, y: rect.height / 2 },
		})
		await stable(2)
		expect(saved[1].x).toBe(first.x + 128)
		await page.keyboard.down('Shift')
		await mouse.click(x - 170, y)
		await page.keyboard.up('Shift')
		await click('Сгруппировать')
		await stable(2)
		const group = saved[0].group
		expect(group).toBeTruthy()
		expect(group).toBe(saved[1].group)
		await mouse.click(x - 380, y + 20)
		await mouse.move(x - 170, y)
		await mouse.down()
		await mouse.move(x - 214, y - 40, { steps: 10 })
		await mouse.up()
		await stable(2)
		expect(saved[0].x).toBe(first.x - 224)
		await click('＋ Заметка')
		await page
			.getByLabel('Текст заметки')
			.fill('Оставить ритм волн. Попробовать холодную палитру.')
		await click('Готово')
		await stable(3)
		await mouse.move(x, y)
		await mouse.down()
		await mouse.move(x + 230, y + 180, { steps: 5 })
		await mouse.up()
		await stable(3)
		const count = writes
		await click('Увеличить')
		await page.keyboard.down('Space')
		await mouse.move(x, y)
		await mouse.down()
		await mouse.move(x + 80, y + 40, { steps: 7 })
		await mouse.up()
		await page.keyboard.up('Space')
		await click('Вписать всё')
		expect(writes).toBe(count)
		const snapshot = (await disk()).nodes
		expect(snapshot).toEqual(saved)
		await click('← К лентам')
		expect(ig('show', project, 'main').ribbons).toEqual(initial.ribbons)
		await click('← К проектам')
		await native.close()
		native = await start(bridge, project)
		await open()
		await click('Холст')
		await stable(3)
		expect((await disk()).nodes).toEqual(snapshot)
		await click('На холст · A1')
		await click('Снять с холста')
		await stable(1)
		await click('Отменить на холсте')
		await stable(3)
		await click('На холст · A1')
		await click('Разгруппировать')
		await stable(3)
		await click('На холст · A2')
		await click('В ленте ↗')
		await expect(page.locator('.card[aria-pressed=true]')).toContainText('A2')
		await click('Финал')
		await click('Холст')
		await stable(3)
		await click('Вписать всё')
		await expect(page.locator('.cv-grid img')).toHaveCount(16)
		await page.getByLabel('Лента холста').selectOption('final')
		await expect(page.locator('.cv-grid img')).toHaveCount(1)
		await page.screenshot({ path: info.outputPath('canvas.png') })
		const before = (await disk()).nodes
		const remote = await native.call('studio', {
			session,
			action: {
				op: 'save_canvas',
				selection: 'main',
				revision: (await disk()).revision,
				nodes: [...before].reverse(),
			},
		})
		expect(remote.ok).toBeTruthy()
		await click('На холст · A2')
		await click('Снять с холста')
		await expect(page.locator('.cv-error')).toContainText('Проект изменился')
		await click('← К лентам')
		await click('Остаться')
		expect((await disk()).nodes).toEqual([...before].reverse())
		await click('Выйти без сохранения')
		await click('Закрыть без сохранения')
		await expect(canvas).toHaveCount(0)
		expect(ig('verify', project).unreferenced).toEqual([])
		if (process.env.IG_S2_TEST_ROOT) console.log('Canvas retained in ' + tmp)
		expect(outside).toEqual([])
	} finally {
		await native.close()
		if (!process.env.IG_S2_TEST_ROOT) rmSync(tmp, { recursive: true, force: true })
	}
})

test('Canvas pans 512 warm pictures without per-frame requests', async ({ page }) => {
	test.setTimeout(300_000)
	const cli = build('../..', '--bin', 'imagegrid-next')
	const bridge = build('src-tauri', '--example', 's2_bridge')
	const tmp = mkdtempSync(join(tmpdir(), 'ig-pan-'))
	const project = join(tmp, 'project')
	const input = join(tmp, 'input')
	execFileSync('python3', ['../../tests/fixtures/generate.py', input])
	const ig = (...args: string[]) =>
		JSON.parse(execFileSync(...offline(cli, '--json', ...args), { encoding: 'utf8' }))
	ig('project', 'create', project, 'study', 'Проверка холста')
	const shelf = join(input, 'posters')
	for (let i = 0; i < 500; i++)
		copyFileSync(
			join(shelf, String(1 + (i % 12)).padStart(2, '0') + '.png'),
			join(shelf, 'test-' + i + '.png'),
		)
	const ids: string[] = ig('import', project, 'seed', shelf).added
	expect(ids).toHaveLength(512)
	ig('selection', 'create', project, 'main', 'Афиша')
	const native = await start(bridge, project)
	let calls = 0
	const reads = new Set<string>()
	try {
		await page.exposeFunction('nativeFixture', async (cmd: string, args: any) => {
			calls++
			const answer = await native.call(cmd, args)
			if (cmd === 'open_project') {
				const nodes = ids.map((item, i) => ({
					content: { kind: 'photo', item },
					x: (i % 32) * 240,
					y: Math.floor(i / 32) * 240,
					width: 210,
					turns: 0,
					group: null,
				}))
				const saved = await native.call('studio', {
					session: answer.ok.session,
					action: {
						op: 'save_canvas',
						selection: 'main',
						revision: answer.ok.revision,
						nodes,
					},
				})
				expect(saved.ok).toBeTruthy()
			}
			if (cmd === 'thumbnail' && answer.ok) {
				if (args.side === 128) reads.add(args.item)
				answer.ok = Buffer.from(answer.ok).toString('base64')
			}
			return answer
		})
		const outside = await connect(page)
		await page.goto('/')
		await page.getByRole('button', { name: 'Открыть проект…' }).click()
		await page.getByRole('button', { name: 'Холст', exact: true }).click()
		await expect(page.locator('.cv-status')).toContainText('512 / 512')
		await expect.poll(() => reads.size, { timeout: 60_000 }).toBe(512)
		const startCalls = calls
		const result = await page.locator('.cv-stage canvas').evaluate(async (el) => {
			const b = el.getBoundingClientRect()
			const phases: number[] = []
			const next = () => new Promise<number>((done) => requestAnimationFrame(done))
			let last = await next()
			for (let i = 0; i < 132; i++) {
				el.dispatchEvent(
					new WheelEvent('wheel', {
						clientX: b.x + b.width / 2,
						clientY: b.y + b.height / 2,
						deltaX: i % 2 ? 7 : -7,
						cancelable: true,
					}),
				)
				const time = await next()
				if (i >= 12) phases.push(time - last)
				last = time
			}
			phases.sort((a, b) => a - b)
			return { frames: phases.length, median: phases[59], p95: phases[113] }
		})
		console.log(
			'Warm canvas, headless Chrome',
			JSON.stringify(result),
			'IPC calls during pan',
			calls - startCalls,
		)
		expect(calls).toBe(startCalls)
		expect(outside).toEqual([])
	} finally {
		await native.close()
		rmSync(tmp, { recursive: true, force: true })
	}
})
