import { invoke } from '@tauri-apps/api/core'
import { useEffect, useState } from 'react'

type Job = { active: boolean; run: () => Promise<void> }
const waiting: Job[] = []
let running = 0
function next() {
	while (running < 2 && waiting.length) {
		const job = waiting.shift()!
		if (!job.active) continue
		running++
		void job.run().finally(() => {
			running--
			next()
		})
	}
}

export function Thumbnail({ session, item }: { session: string; item: string }) {
	const [src, setSrc] = useState<string>()
	const [error, setError] = useState(false)
	useEffect(() => {
		let url: string | undefined
		setSrc(undefined)
		setError(false)
		const job: Job = {
			active: true,
			run: async () => {
				try {
					const data = await invoke<ArrayBuffer>('thumbnail', {
						session,
						item,
						side: 384,
					})
					if (!job.active) return
					url = URL.createObjectURL(new Blob([data], { type: 'image/png' }))
					setSrc(url)
				} catch {
					if (job.active) setError(true)
				}
			},
		}
		waiting.push(job)
		next()
		return () => {
			job.active = false
			if (url) URL.revokeObjectURL(url)
		}
	}, [session, item])
	return src ? (
		<img className="thumb" src={src} alt="" />
	) : (
		<span className="thumb placeholder">{error ? 'Оригинал недоступен' : 'Загрузка…'}</span>
	)
}
