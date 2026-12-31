import { useState } from 'react'
import { client, desktop, examples, names, ribbons, type Client, type Example, type View } from './bridge/client'
import { Artwork } from './Artwork'

export function App({api=client, native=desktop}:{api?:Client,native?:boolean}) {
  const [view,setView] = useState<View|null>(null)
  const [busy,setBusy] = useState(false)
  const [error,setError] = useState('')
  async function open(example?:Example) {
    setBusy(true)
    setError('')
    try { setView(await api.open(example)) }
    catch (e) { setError(typeof e==='string'?e:'Не удалось открыть проект. Попробуйте ещё раз.') }
    finally { setBusy(false) }
  }
  async function close() {
    if (!view) return
    try { await api.close(view); setView(null); setError('') }
    catch { setError('Не удалось закрыть проект.') }
  }
  return <>
    <header>
      <div className="brand"><svg viewBox="0 0 30 28" fill="currentColor"><path d="M0 1h10v7H0zm13 0h17v7H13zM0 11h20v7H0zm23 0h7v7h-7zM0 21h6v7H0zm9 0h21v7H9z"/></svg>ImageGrid <span>Next</span></div>
      {view?<button onClick={close}>← К проектам</button>:<span className="local"><i/>Локальный режим</span>}
    </header>
    {error && <div role="alert">{error}</div>}
    {busy ? <div className="empty" role="status">Открываем проект…</div>: view ?
      <main className="workspace">
        <div className="title"><h1>{view.title}</h1><span>{view.count} карточек</span></div>
        {view.cards ? [...ribbons].reverse().map((r,i)=><section key={r}>
          <h2>{names[2-i]}</h2><div className="strip">
          {view.cards?.filter(c=>c.ribbon===r).map(c=><article key={c.id}>
            {c.text ? <p>{c.text}</p> : <Artwork kind="posters" variant={Number(c.id)}/>}
            <b><small>{c.id}</small>{c.title}</b></article>)}
          </div></section>):<p className="empty">{view.count?'Проект открыт':'В проекте пока нет карточек'}</p>}
      </main>:
      <main className="home">
        <div className="title"><h1>Проекты</h1>
          {native && <button className="primary" onClick={()=>open()}>Открыть проект…</button>}
        </div>
        <h2>Примеры</h2>
        <div className="examples">{(['interview','posters'] as const).map(kind=>
          <button key={kind} className="example" onClick={()=>open(kind)}>
            <Artwork kind={kind}/>
            <span className="caption"><strong>{examples[kind].title}</strong><span>↗</span></span>
            <span className="meta">{kind==='interview'?'12 реплик  ·  Тизер и фильм':'12 афиш  ·  Печать и экран'}</span>
          </button>)}</div>
        <p>Примеры открываются без сети. Изменения в них действуют до закрытия проекта.</p>
      </main>}
  </>
}
