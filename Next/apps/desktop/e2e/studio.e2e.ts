import { test, expect } from '@playwright/test'
import { execFileSync, spawn } from 'node:child_process'
import { createInterface } from 'node:readline'
import { mkdtempSync, rmSync, readFileSync, readdirSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
const scenario: typeof import('../../../tests/scenarios/S2.json') = JSON.parse(
	readFileSync('../../tests/scenarios/S2.json', 'utf8'),
)

function build(cwd: string, kind: string, name: string) {
	const log = execFileSync(
		'cargo',
		['build', '--locked', '--offline', '--message-format=json', kind, name],
		{ cwd, encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 },
	)
	return log
		.trim()
		.split('\n')
		.map((line) => JSON.parse(line))
		.find((x) => x.executable).executable as string
}
function offline(binary: string, ...args: string[]): [string, string[]] {
	if (!process.env.IG_S2_NO_NETWORK) return [binary, args]
	if (process.platform !== 'darwin')
		throw Error('IG_S2_NO_NETWORK requires sandbox-exec on macOS')
	return [
		'/usr/bin/sandbox-exec',
		['-p', '(version 1)(allow default)(deny network*)', binary, ...args],
	]
}
function start(binary: string, dir: string) {
	const child = spawn(...offline(binary, dir), { stdio: ['pipe', 'pipe', 'inherit'] })
	const waiting: ((result: any) => void)[] = []
	const lines = createInterface({ input: child.stdout })
	lines.on('line', (line) => waiting.shift()!(JSON.parse(line)))
	child.on('exit', () => waiting.splice(0).forEach((done) => done({ error: 'process ended' })))
	return {
		call: (cmd: string, args: unknown) =>
			new Promise<any>((resolve) => {
				waiting.push(resolve)
				child.stdin.write(JSON.stringify({ cmd, args }) + '\n')
			}),
		close: () =>
			new Promise<void>((resolve) => {
				if (child.exitCode !== null) return resolve()
				child.once('exit', () => resolve())
				child.stdin.end()
			}),
	}
}

test('S2 with the native session and a real process restart', async ({ page }, info) => {
	test.setTimeout(300_000)
	page.setDefaultTimeout(7500)
	const cli = build('../..', '--bin', 'imagegrid-next')
	const bridge = build('src-tauri', '--example', 's2_bridge')
	const tmp = mkdtempSync(join(process.env.IG_S2_TEST_ROOT || tmpdir(), 'ig-s2-'))
	const project = join(tmp, 'project')
	const input = join(tmp, 'input')
	execFileSync('python3', ['../../tests/fixtures/generate.py', input])
	const ig = (...args: string[]) =>
		JSON.parse(execFileSync(...offline(cli, '--json', ...args), { encoding: 'utf8' }))
	ig('project', 'create', project, 'harbor', scenario.project)
	const ids = ig('import', project, 'seed', join(input, 'posters')).added
	const selection = scenario.expected.outputSelection
	ig('selection', 'create', project, selection, 'Афиша')
	ig('selection', 'create', project, 'working', 'Рабочий')
	ig('focus', project, 'working', ids[6])
	const arrivals: number[][] = []
	let native = start(bridge, project)
	const calls: string[] = []
	try {
		await page.exposeFunction('nativeFixture', async (cmd: string, args: any) => {
			if (cmd === 'studio') calls.push(args.action.op)
			const answer = await native.call(cmd, args)
			if (cmd === 'studio' && args.action.op === 'launch') arrivals.push([])
			if (cmd === 'studio' && args.action.op === 'process') {
				const order = arrivals.at(-1)!
				order.push(args.action.number)
				if (order.length === 4) {
					// The simulator delivers the second completed result again.
					const replay = await native.call(cmd, {
						...args,
						action: { ...args.action, number: 2 },
					})
					expect(replay).toEqual(answer)
					order.push(2)
				}
			}
			if (cmd === 'thumbnail' && answer.ok)
				answer.ok = Buffer.from(answer.ok).toString('base64')
			return answer
		})
		await page.addInitScript(() =>
			Object.assign(window, {
				isTauri: true,
				__TAURI_INTERNALS__: {
					transformCallback: () => 1,
					async invoke(cmd: string, args: object) {
						const { ok, error } = await (window as any).nativeFixture(cmd, args)
						if (error) throw error
						return cmd === 'thumbnail'
							? Uint8Array.from(atob(ok), (c) => c.charCodeAt(0)).buffer
							: ok
					},
				},
			}),
		)
		const outside: string[] = []
		await page.route('**/*', (route) => {
			const url = route.request().url()
			if (url.startsWith('http://127.0.0.1:1421/') || url.startsWith('blob:'))
				return route.continue()
			outside.push(url)
			return route.abort()
		})
		const button = (name: string) => page.getByRole('button', { name, exact: true })
		const click = (name: string) => button(name).click({ timeout: 8000 })
		const label = (name: string) => page.getByLabel(name, { exact: true })
		const strip = page.locator('.studio-strip')
		const open = async () => {
			await page.goto('/')
			await click('Открыть проект…')
			await click('Визуальный проект')
			await expect(label('Черновик')).toBeVisible()
		}
		const stable = async () => {
			await expect(page.locator('.studio [role=status]')).toHaveText('На диске')
			await expect(page.locator('.studio [role=alert]')).toHaveCount(0)
		}
		const run = async (i: number) => {
			const series = scenario.runs[i]
			await label('Что изменить').fill(series.promptBlocks[2])
			await stable()
			await click('Проверить запрос')
			await expect(page.locator('.review pre')).toHaveText(series.prompt)
			await click('Создать демо-серию')
			await expect(strip.getByRole('button', { name: series.id + '1 · Готово' })).toBeVisible(
				{ timeout: 18000 },
			)
			await expect(button('← К отбору')).toBeEnabled()
			await stable()
		}
		await open()
		await label('Задача').fill(scenario.brief.v1)
		await click('Сохранить версию B1')
		await expect(page.getByText('Бриф эскиза · B1', { exact: false })).toBeVisible()
		await click('+ Взять выбранную работу')
		await label('Что сохранить').fill('личная заметка <script>test</script>')
		await page.getByText('Стиль, объект, свет и камера', { exact: true }).click()
		await label('Стиль').fill(scenario.runs[0].promptBlocks[1])
		await click('Закрепить · Стиль')
		await expect(label('Стиль')).toBeDisabled()
		await click('06.png')
		await click('07.png')
		await stable()
		await click('← К отбору')
		await click('← К проектам')
		await native.close()
		native = start(bridge, project)
		await open()
		await expect(label('Что сохранить')).toHaveValue('личная заметка <script>test</script>')
		expect(calls.filter((c) => c === 'launch')).toHaveLength(0)
		await expect(page.locator('.studio script')).toHaveCount(0)
		await label('Что сохранить').fill('Тёплый круг солнца и силуэт маяка.')
		await run(0)
		await page.getByText('Бриф · B1', { exact: true }).click()
		await label('Задача').fill(scenario.brief.v2)
		await click('Сохранить версию B2')
		await click('Посмотреть B2')
		await click('Применить B2')
		await run(1)
		await click('Убрать референс 1')
		await label('Серия').selectOption({ label: 'Серия A' })
		await click('A2 · Готово')
		await expect(page.locator('.studio-canvas strong').first()).toHaveText('A2')
		await click('Показать в отборе')
		await expect(page.locator('.card[aria-pressed=true]')).toContainText('A2')
		await click('Финал')
		await expect(page.locator('.lane.active')).toHaveAttribute('aria-label', 'Финал')
		await click('Визуальный проект')
		await click('+ Взять выбранную работу')
		await label('Роль 1').selectOption('палитра')
		await label('Серия').selectOption({ label: 'Серия B' })
		await click('B3 · Готово')
		await expect(page.locator('.studio-canvas strong').first()).toHaveText('B3')
		await click('+ Взять выбранную работу')
		await page.getByRole('combobox', { name: 'Число вариантов' }).selectOption('1')
		await run(2)
		await click('C1 · Готово')
		await expect(page.locator('.studio-canvas strong').first()).toHaveText('C1')
		await expect(page.locator('.still img')).toBeVisible()
		await page.screenshot({ path: info.outputPath('studio.png') })
		await click('История')
		await click('Источник · A2 · палитра')
		await expect(page.locator('.history article')).toHaveCount(2)
		await expect(page.locator('.history article img')).toHaveCount(2)
		await page.screenshot({ path: info.outputPath('history.png') })
		await click('Источник · 07.png · основа')
		await click('К выбранной работе')
		await click('Источник · B3 · композиция')
		await click('Источник · 07.png · основа')
		await expect(page.locator('.history article').last().locator('h3')).toContainText('07.png')
		await click('Начать ветку отсюда')
		await stable()
		await expect(label('Серия').locator('option:checked')).toHaveText('Серия C')
		await expect(label('Черновик').locator('option:checked')).toHaveText('Ветка · 07.png')
		await expect(label('Роль 1')).toHaveValue('основа')
		await page.getByText('Шаблоны и название', { exact: true }).click()
		await click('Сохранить шаблон')
		await click('Из шаблона 1 · Ветка · 07.png')
		await expect(label('Черновик').locator('option:checked')).toHaveText('Эскиз 3')
		await label('Что изменить').fill('Отдельный замысел')
		await label('Черновик').selectOption({ label: 'Эскиз 1' })
		await expect(label('Что изменить')).toHaveValue(scenario.runs[2].promptBlocks[2])
		await stable()
		await click('← К отбору')
		await expect(page.locator('.card[aria-pressed=true]')).toContainText('A2')
		await click('Кандидаты')
		await expect(page.locator('.lane.active')).toHaveAttribute('aria-label', 'Кандидаты')
		await click('Заметки и теги')
		await page.getByLabel('Заметка о референсе').fill('Из A2 взяли палитру.')
		await click('Сохранить')
		await click('Афиша')
		await expect(button('Афиша')).toHaveAttribute('aria-pressed', 'true')
		await click('Визуальный проект')
		await label('Серия').selectOption({ label: 'Серия C' })
		await click('C1 · Готово')
		await expect(page.locator('.studio-canvas strong').first()).toHaveText('C1')
		await click('Показать в отборе')
		await expect(page.locator('.card[aria-pressed=true]')).toContainText('C1')
		await click('Финал')
		await expect(page.locator('.lane.active')).toHaveAttribute('aria-label', 'Финал')
		await page.keyboard.press('u')
		await expect(page.locator('.lane.active')).toHaveAttribute('aria-label', 'Материал')
		await page.keyboard.press('Shift+u')
		await expect(page.locator('.lane.active')).toHaveAttribute('aria-label', 'Финал')
		const items = ig('items', project).items
		expect(items).toHaveLength(21)
		expect(items.slice(12).map((i: any) => i.title)).toEqual(
			scenario.runs.flatMap((r) => r.expectedSlots),
		)
		const final = ig('show', project, selection).ribbons.final
		expect(final).toEqual([items[20].id])
		expect(arrivals).toEqual(scenario.runs.map((r) => r.arrival))
		const working = ig('show', project, 'working')
		expect(working.ribbons.final).toEqual([])
		expect(working.ribbons.candidates).toEqual([items[13].id])
		expect(JSON.stringify(working)).toContain('Из A2 взяли палитру.')
		const deliver = async (history: boolean) => {
			await click('Экспорт…')
			if (history) await click('История проекта')
			else await page.locator('dialog select').selectOption('png')
			await click('Выбрать место…')
			await expect(page.getByText(/^Готово · ImageGrid/)).toBeVisible()
			await click('Закрыть')
		}
		await deliver(false)
		await deliver(true)
		const publicDir = join(tmp, 'ImageGrid Final')
		const manifest = JSON.parse(readFileSync(join(publicDir, 'manifest.json'), 'utf8'))
		expect(manifest.items).toHaveLength(1)
		expect(manifest.items[0].id).toBe(final[0])
		expect(Object.keys(manifest.items[0]).sort()).toEqual(['file', 'id', 'position', 'sha256'])
		expect(readdirSync(publicDir).sort()).toEqual([manifest.items[0].file, 'manifest.json'])
		const archive = join(tmp, 'ImageGrid History')
		const data = JSON.parse(readFileSync(join(archive, 'history.json'), 'utf8'))
		expect(data.simulated).toBe(true)
		expect(data.studio.briefs).toHaveLength(2)
		expect(data.runs).toHaveLength(3)
		expect(data.focus).toBe(final[0])
		for (const [i, r] of data.runs.entries()) {
			const spec = scenario.runs[i]
			expect(r.historical).toBe(true)
			expect(r.snapshot.request.prompt).toBe(spec.prompt)
			expect(r.snapshot.request.params).toMatchObject(spec.parameters)
			expect(
				r.snapshot.draft.refs.map((ref: any) => ({
					role: ref.role,
					item: items.find((x: any) => x.id === ref.item).title.replace('.png', ''),
				})),
			).toEqual(spec.refs)
		}
		const text = readFileSync(join(archive, 'history.txt'), 'utf8')
		for (const s of ['Симуляция', 'A2', 'B3', '07.png', 'B1', 'B2', 'Тёплый круг солнца'])
			expect(text).toContain(s)
		await click('← К проектам')
		await native.close()
		native = start(bridge, project)
		await page.goto('/')
		await click('Восстановить историю…')
		await expect(page.locator('.card[aria-pressed=true]')).toContainText('C1')
		await click('Визуальный проект')
		await click('История')
		await expect(button('Источник · A2 · палитра')).toBeVisible()
		await expect(button('Источник · B3 · композиция')).toBeVisible()
		await click('← Вернуться к лентам')
		await label('Серия').selectOption({ label: 'Серия A' })
		await expect(page.getByText('Серия A · B1 · архив')).toBeVisible()
		await click('Скопировать запрос')
		await stable()
		await expect(label('Черновик').locator('option:checked')).toHaveText('Копия серии A')
		await expect(label('Роль 1')).toHaveValue('основа')
		await click('Проверить запрос')
		await expect(page.locator('.review pre')).toHaveText(scenario.runs[0].prompt)
		await click('К черновику')
		const restored = join(tmp, 'restored')
		expect(ig('items', restored).items).toEqual(items)
		const workingAgain = ig('show', restored, 'working')
		expect(workingAgain.ribbons).toEqual(working.ribbons)
		expect(JSON.stringify(workingAgain)).toContain('Из A2 взяли палитру.')
		expect(ig('show', restored, selection).ribbons.final).toEqual(final)
		expect(ig('verify', restored).unreferenced).toEqual([])
		const again = ig('history', restored, final[0], join(tmp, 'again'))
		expect(again.objects).toEqual(
			JSON.parse(readFileSync(join(archive, 'manifest.json'), 'utf8')).objects,
		)
		const recovered = JSON.parse(readFileSync(join(tmp, 'again', 'history.json'), 'utf8'))
		const copy = recovered.studio.book.drafts.at(-1)
		const original = data.runs[0].snapshot.draft
		expect(copy.id).not.toBe(original.id)
		expect(copy.refs[0].project).not.toBe(original.refs[0].project)
		expect(copy).toEqual({
			...original,
			id: copy.id,
			title: 'Копия серии A',
			refs: [{ ...original.refs[0], project: copy.refs[0].project }],
		})
		expect(recovered.runs).toEqual(data.runs)
		expect(recovered.events).toEqual(data.events)
		expect(recovered.studio.briefs).toEqual(data.studio.briefs)
		expect(calls.filter((c) => c === 'launch')).toHaveLength(3)
		expect(outside).toEqual([])
		expect(ig('verify', project).unreferenced).toEqual([])
		console.log(
			execFileSync('python3', ['../../tests/e2e/s2/check.py', tmp], {
				encoding: 'utf8',
			}).trim(),
		)
		if (process.env.IG_S2_TEST_ROOT) console.log('S2 retained in ' + tmp)
	} finally {
		await native.close()
		if (!process.env.IG_S2_TEST_ROOT) rmSync(tmp, { recursive: true, force: true })
	}
})
