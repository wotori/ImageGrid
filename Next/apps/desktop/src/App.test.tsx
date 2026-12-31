// @vitest-environment jsdom
import { afterEach,expect,it } from 'vitest'
import { cleanup,render,screen,fireEvent } from '@testing-library/react'
import { App } from './App'
import {client} from './bridge/client'
afterEach(cleanup)

it('opens both offline examples and returns to the start screen',async()=>{
  render(<App native={false}/>)
  expect(screen.queryByText('Открыть проект…')).toBeNull()
  for (const [title,card] of [['Город на плёнке','Пауза в очереди'],['Тихий порт','Солнце']]){
    fireEvent.click(screen.getByText(title))
    await screen.findByText(card)
    fireEvent.click(screen.getByText('← К проектам'))
    await screen.findByText('Проекты')
  }
})
it('recovers after an open error without exposing internal paths',async()=>{
  render(<App api={{...client,open:async()=>{throw new Error('/private/value')}}} native/>)
  fireEvent.click(screen.getByText('Открыть проект…'))
  expect((await screen.findByRole('alert')).textContent).not.toContain('private')
  expect(screen.getByText('Проекты')).toBeTruthy()
})
