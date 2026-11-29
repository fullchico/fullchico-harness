import { expect, mock, test } from 'claude-code/testing'

import { columnsSvg, gatesLine, isAgentName, needsOwner } from './register'
import type { Snapshot, Trip } from './types'

const TRIP: Trip = {
  demand: 'financeiro', trip: 'financeiro-3fa91c', folder: 'financeiro', here: true, branch: 'financeiro',
  accepted: true, planned: true, departed: true, departedAt: 0,
  models: { orchestrator: 'claude:sonnet', executors: 'codex:terra', reviewers: 'claude:sonnet' },
  delivered: false,
  tickets: { done: 3, total: 3 }, adjustments: { done: 1, total: 2, open: ['adjust-02-x'] }, stage: 'arrival',
  gates: [
    { name: 'build', state: 'ok', rejections: 0, limit: 3, by: 'command', note: '', terminal: '' },
    { name: 'e2e', state: 'rejected', rejections: 2, limit: 3, by: 'command', note: 'gate e2e: FALHOU', terminal: '' },
    { name: 'bugs', state: 'reviewing', rejections: 1, limit: 3, by: 'tr:bug-hunter', note: '', terminal: '' },
  ],
  work: [{ name: '01-x', kind: 'ticket', state: 'done', by: 'codex:terra', terminal: 'exec-01-x-terra' }],
  agents: [
    { name: 'orq-financeiro-sonnet', role: 'orchestrator', state: 'working', tail: ['waiting'], model: 'sonnet' },
    { name: 'exec-02-x-terra', role: 'executor', state: 'owner', tail: ['Trust this folder?'], model: 'terra' },
  ],
}
const SNAPSHOT: Snapshot = { project: 'app', at: 0, station: false, trips: [TRIP], delivered: [], memoryPending: [], fired: ['16:25:53  gravação do dono: gates --accept'] }

const BAND = {
  plugin: 'tr',
  component: 'AbovePrompt',
  props: { hasSurvey: false, isWorking: false, maxRows: 12, bodyColumns: 100, scroll: { offset: 0, bodyRows: 12 }, view: {} },
} as const
test('the desktop columns are one drawing with dividers, and no text breaks out of it', () => {
  const svg = columnsSvg([
    { label: 'trip', value: '<b>x</b>', sub: 'at arrival', tone: 'warning' },
    { label: 'tickets', value: '4/4', sub: 'no adjustments' },
  ])
  expect(svg.split('<line').length).toBe(3) // a linha de cima e uma divisória entre as duas colunas
  expect(svg).toContain('&lt;b&gt;x&lt;/b&gt;')
  expect(svg).not.toContain('<b>x')
})

test('the summary of the gates counts the certified and the rejected', () => {
  expect(gatesLine(TRIP.gates)).toBe('gates 1/3 ✗1')
  expect(needsOwner(TRIP)).toBe(true)
  expect(needsOwner({ ...TRIP, agents: [] })).toBe(false)
})

const start = async ($: Parameters<Parameters<typeof test>[1]>[0], on: Parameters<Parameters<typeof test>[1]>[1], data: unknown, role = '') => {
  mock.clock(on)
  mock.store(on)
  on('command.register', () => ({ value: { command: 'tr-studio' } }))
  on('process.run', (_, e) =>
    ({ value: { exitCode: 0, stdout: String(e.argv[2]).includes('TR_ROLE') ? role : JSON.stringify(data), stderr: '' } }) as never)
  on('session.start', (_, e) => ({ cwd: e.cwd }))
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
}

test('the band is icons and counters when compact, opens its columns on Details and never disappears', async ($, on) => {
  await start($, on, { ...SNAPSHOT, trips: [TRIP, { ...TRIP, demand: 'lista-de-espera', here: false }] })

  for (const surface of ['terminal', 'desktop'] as const) {
    const ui = await $.ui.mount({ ...BAND, surface })
    expect(await ui.find({ type: 'Text', text: /financeiro/ })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: /☑ 3\/3/ })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: /◆ 1\/3/ })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: /✗ 1/ })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: /⚠ 1/ })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: /\+1 elsewhere/ })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: /lista-de-espera/ })).toBeUndefined() // a outra pasta não entra na faixa
    expect(await ui.find({ key: 'studio' })).toBeDefined()

    await ui.press({ key: 'details' })
    expect(await ui.find({ type: 'Text', text: /FullChico Harness/ })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: /1 trip · \+1 elsewhere/ })).toBeDefined()
    if (surface === 'desktop') {
      expect(await ui.find({ type: 'Svg' })).toBeDefined()
    } else {
      expect(await ui.find({ type: 'Text', text: /✗ rejected: e2e/ })).toBeDefined()
      expect(await ui.find({ type: 'Text', text: /⚠ waiting for you: exec-02-x-terra/ })).toBeDefined()
    }
    expect(await ui.find({ key: 'studio' })).toBeDefined()

    await ui.press({ key: 'details' })
    expect(await ui.find({ type: 'Text', text: /⚠ 1/ })).toBeDefined()
    await ui.unmount()
  }
})

test('in Details each open agent is a button that opens its terminal', async ($, on) => {
  const ran: string[] = []
  mock.clock(on)
  mock.store(on)
  on('command.register', () => ({ value: { command: 'tr-studio' } }))
  on('process.run', (_, e) => {
    ran.push(String(e.argv[2]))

    return { value: { exitCode: 0, stdout: String(e.argv[2]).includes('TR_ROLE') ? '' : JSON.stringify(SNAPSHOT), stderr: '' } } as never
  })
  on('session.start', (_, e) => ({ cwd: e.cwd }))
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })

  const ui = await $.ui.mount({ ...BAND, surface: 'desktop' })
  expect(await ui.find({ key: 'open-exec-02-x-terra' })).toBeUndefined() // no compacto não há botões de terminal
  await ui.press({ key: 'details' })
  expect(await ui.find({ key: 'open-orq-financeiro-sonnet' })).toBeDefined()
  await ui.press({ key: 'open-exec-02-x-terra' })
  expect(ran.some(line => line.includes('a exec-02-x-terra --window'))).toBe(true)
  await ui.unmount()

  expect(isAgentName('exec-02-x-terra')).toBe(true)
  expect(isAgentName('x; rm -rf ~')).toBe(false)
})

test('Estúdio opens the page through the project CLI', async ($, on) => {
  const ran: string[] = []
  mock.clock(on)
  mock.store(on)
  on('command.register', () => ({ value: { command: 'tr-studio' } }))
  on('process.run', (_, e) => {
    ran.push(String(e.argv[2]))

    return { value: { exitCode: 0, stdout: String(e.argv[2]).includes('TR_ROLE') ? '' : JSON.stringify(SNAPSHOT), stderr: '' } } as never
  })
  on('session.start', (_, e) => ({ cwd: e.cwd }))
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })

  const ui = await $.ui.mount({ ...BAND, surface: 'desktop' })
  await ui.press({ key: 'studio' })
  expect(ran.some(line => line.includes('./tr studio'))).toBe(true)
  await ui.unmount()
})

test('with no trip, or a reading that failed, the band stays out of the way', async ($, on) => {
  on('ui.render', ($, e) => {
    const { Text } = $.ui.resolve(e)

    return <Text>engine</Text>
  })
  await start($, on, { error: 'RegistryError' })

  const ui = await $.ui.mount({ ...BAND, surface: 'terminal' })
  expect((await ui.find({ type: 'Text', text: /engine/ }))?.text).toBe('engine')
  await ui.unmount()
})

test('a fish terminal gets no band: the studio is the maestro\'s', async ($, on) => {
  on('ui.render', ($, e) => {
    const { Text } = $.ui.resolve(e)

    return <Text>engine</Text>
  })
  await start($, on, SNAPSHOT, 'orchestrator')

  const ui = await $.ui.mount({ ...BAND, surface: 'terminal' })
  expect((await ui.find({ type: 'Text', text: /engine/ }))?.text).toBe('engine')
  await ui.unmount()
})

test('a delivered demand whose memory was not updated stays on the band', async ($, on) => {
  await start($, on, { ...SNAPSHOT, trips: [], memoryPending: ['financeiro'] })

  const ui = await $.ui.mount({ ...BAND, surface: 'desktop' })
  expect(await ui.find({ type: 'Text', text: /memory pending/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /financeiro/ })).toBeDefined()
  await ui.unmount()
})

test('from the station the maestro sees every trip of the project', async ($, on) => {
  const other = { ...TRIP, demand: 'lista-de-espera', here: false }
  await start($, on, { ...SNAPSHOT, station: true, trips: [other, { ...other, demand: 'financeiro' }] })

  const ui = await $.ui.mount({ ...BAND, surface: 'terminal' })
  await ui.press({ key: 'details' })
  expect(await ui.find({ type: 'Text', text: /2 trips/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /lista-de-espera/ })).toBeDefined()
  await ui.unmount()
})

test('a folder whose own trip is over shows only that other trips exist', async ($, on) => {
  await start($, on, { ...SNAPSHOT, trips: [{ ...TRIP, demand: 'lista-de-espera', here: false }] })

  const ui = await $.ui.mount({ ...BAND, surface: 'desktop' })
  expect(await ui.find({ type: 'Text', text: /\+1 elsewhere/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /lista-de-espera/ })).toBeUndefined()
  expect(await ui.find({ key: 'studio' })).toBeDefined()
  await ui.unmount()
})

test('a delivered trip that still has a terminal says so, in green', async ($, on) => {
  await start($, on, { ...SNAPSHOT, trips: [{ ...TRIP, delivered: true, gates: TRIP.gates.map(g => ({ ...g, state: 'ok' as const })), agents: TRIP.agents.slice(0, 1) }] })

  const ui = await $.ui.mount({ ...BAND, surface: 'terminal' })
  expect((await ui.find({ type: 'Text', text: /^✓ 1$/ }))?.props.color).toBe('success')
  await ui.press({ key: 'details' })
  expect(await ui.find({ type: 'Text', text: /✓ delivered · terminals can be closed/ })).toBeDefined()
  await ui.unmount()
})

test('the band counts the deliveries of the project and how often a gate rejected, even after it was redone', async ($, on) => {
  await start($, on, { ...SNAPSHOT, delivered: [{ demand: 'a', trip: 'a-1', at: 1 }, { demand: 'b', trip: 'b-1', at: 2 }],
    trips: [{ ...TRIP, delivered: true, gates: TRIP.gates.map(g => ({ ...g, state: 'ok' as const, rejections: 1 })) }] })
  const ui = await $.ui.mount({ ...BAND, surface: 'terminal' })
  expect((await ui.find({ type: 'Text', text: /^✓ 2$/ }))?.props.color).toBe('success')
  expect(await ui.find({ type: 'Text', text: new RegExp(`↻ ${TRIP.gates.length}`) })).toBeDefined()
  await ui.unmount()
})
