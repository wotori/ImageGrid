import type { Page } from '@playwright/test'
import { execFileSync, spawn } from 'node:child_process'
import { createInterface } from 'node:readline'
export function build(cwd: string, kind: string, name: string) {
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
export function offline(binary: string, ...args: string[]): [string, string[]] {
	if (!process.env.IG_S2_NO_NETWORK) return [binary, args]
	if (process.platform !== 'darwin')
		throw Error('IG_S2_NO_NETWORK requires sandbox-exec on macOS')
	return [
		'/usr/bin/sandbox-exec',
		['-p', '(version 1)(allow default)(deny network*)', binary, ...args],
	]
}
export async function start(binary: string, dir: string) {
	const child = spawn(...offline(binary, dir), { stdio: ['pipe', 'pipe', 'inherit'] })
	const waiting: ((result: any) => void)[] = []
	const lines = createInterface({ input: child.stdout })
	lines.on('line', (line) => waiting.shift()?.(JSON.parse(line)))
	let ended = false
	const stop = () => {
		ended = true
		waiting.splice(0).forEach((done) => done({ error: 'process ended' }))
	}
	child.on('error', stop)
	child.stdin.on('error', stop)
	const closed = new Promise<void>((done) =>
		child.once('close', () => {
			stop()
			done()
		}),
	)
	const call = (cmd: string, args: unknown) =>
		new Promise<any>((resolve) => {
			if (ended) {
				resolve({ error: 'process ended' })
				return
			}
			waiting.push(resolve)
			child.stdin.write(JSON.stringify({ cmd, args }) + '\n')
		})
	const close = () => {
		if (!child.stdin.writableEnded) child.stdin.end()
		return closed
	}
	// On a fresh build the OS can spend several seconds starting a sandboxed
	// binary. Start timing UI actions only once this process can answer.
	const ready = await call('recent_project', {})
	if (ready.ok !== null) {
		await close()
		throw Error('Native fixture did not start')
	}
	return { call, close }
}

export async function connect(page: Page) {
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
	return outside
}
