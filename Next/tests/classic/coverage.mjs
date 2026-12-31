// Node test reporter for a disposable Classic snapshot, also a standalone map checker.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { basename } from 'node:path'
import { pathToFileURL } from 'node:url'

export default async function* report(events) {
  for await (const { type, data } of events) {
    if (type !== 'test:pass' && type !== 'test:fail') continue
    const result = data.skip ? 'skip' : data.todo ? 'todo' : type === 'test:pass' ? 'pass' : 'fail'
    const { file, line, name } = data
    yield JSON.stringify({ file: basename(file), line, name, result }) + '\n'
  }
}

function read(relativePath) {
  return readFileSync(new URL(relativePath, import.meta.url), 'utf8')
}

// Parameterized tests can share a source line. Match the complete key in any run order.
function key(file, line, name) {
  return JSON.stringify([file, line, name])
}

function review() {
  const { commit } = JSON.parse(read('baseline.json'))
  const tasks = new Set([...read('../../TODO.md').matchAll(/^- \[[ x]\] (\w\d\d) /gm)].map(m => m[1]))
  const files = new Set()
  const cases = new Set()
  const counts = { Plan: 0, Adapt: 0, Exclude: 0, Gap: 0 }
  const table = read('../../docs/qa/coverage.md')
  let file
  for (const row of table.split(/\r?\n/)) {
    const section = row.match(/^### \[([a-z-]+\.test\.js)\]/)
    if (section) {
      file = section[1]
      assert(row.endsWith('/' + commit + '/Viewer/test/' + file + ')'), 'Unpinned source ' + file)
      assert(!files.has(file), 'Duplicate section ' + file)
      files.add(file)
    }
    if (!/^\| C\d/.test(row)) continue
    const cols = row.slice(2, -2).split(' | ')
    assert.equal(cols.length, 7, row)
    const [id, line, name, status, target, owner, rationale] = cols
    assert.equal(id, 'C' + String(cases.size + 1).padStart(3, '0'))
    assert(file && /^[1-9]\d*$/.test(line) && name && owner.trim() && rationale.trim(), row)
    assert(Object.hasOwn(counts, status), row)
    if (status === 'Plan' || status === 'Adapt') assert(tasks.has(target), row)
    else assert.equal(target, '—', row)
    const source = key(file, Number(line), name.replaceAll('\\|', '|'))
    assert(!cases.has(source), 'Duplicate source ' + source)
    cases.add(source)
    counts[status]++
  }
  for (const [status, count] of Object.entries(counts)) {
    assert(table.includes('| ' + status + ' | ' + count + ' |'), 'Stale summary for ' + status)
  }
  assert.equal(files.size, 18)
  assert.equal(cases.size, 178)
  console.log('Reviewed ' + files.size + ' files and ' + cases.size + ' Classic cases', counts)
  return cases
}

function compare(cases, observed) {
  for (const line of readFileSync(observed, 'utf8').trim().split(/\r?\n/)) {
    const { file, line: number, name, result } = JSON.parse(line)
    const source = key(file, number, name)
    assert(cases.delete(source), 'Unmapped or repeated case ' + source)
    assert.equal(result, 'pass', 'Unexpected result ' + result + ' for ' + source)
  }
  assert.equal(cases.size, 0, 'Missing case ' + cases.values().next().value)
  console.log('All observed Classic results passed and match the map.')
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const cases = review()
  if (process.argv[2]) compare(cases, process.argv[2])
}
