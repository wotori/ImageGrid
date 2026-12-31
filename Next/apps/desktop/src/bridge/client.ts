import { invoke, isTauri } from '@tauri-apps/api/core'
import s1 from '../../../../tests/scenarios/S1.json'

export type Example = 'interview' | 'posters'
export interface Card {
  id: string
  title: string
  text?: string
  startMs?: number
  endMs?: number
  ribbon: string
}
export interface View {
  session: string
  title: string
  revision: number
  count: number
  cards?: Card[]
  example?: Example
}
export interface Client {
  open(example?: Example): Promise<View | null>
  close(view: View): Promise<void>
}
export const examples = s1
export const desktop = isTauri()
export const ribbons = ['material', 'candidates', 'final'] as const
export const names = ['Материал', 'Кандидаты', 'Финал']

export const client: Client = {
  async open(example) {
    if (!example) return invoke<View | null>('open_project')
    const data = s1[example]
    const positions = Object.values(data.selections)[0]
    return {
      session: crypto.randomUUID(), title: data.title, count: data.items.length, revision: 0, example,
      cards: data.items.map((item, i) => ({...item, ribbon:ribbons[positions[i]]})),
    }
  },
  async close(view) {
    if (!view.example) await invoke('close_project', {session: view.session})
  }
}
