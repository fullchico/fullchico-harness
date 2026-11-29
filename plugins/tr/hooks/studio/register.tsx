// O estúdio do tr dentro do Claude Code: uma faixa acima do prompt, que abre a página do estúdio no navegador.
// A faixa só mostra; o estúdio mostra e abre o terminal de cada agente, onde o dono pode olhar e intervir.
import { atom, read, update } from 'claude-code'
import type { EngineInterface, Register } from 'claude-code'

import type { Gate, Snapshot, Trip } from './types'

const snapshot = atom({ plugin: 'tr', key: 'snapshot' } as const, null, { shape: 'snapshot-1' })
const isDetailed = atom({ plugin: 'tr', key: 'isDetailed' } as const, false)

const STAGE = { station: 'at the station', path: 'on the way', arrival: 'at arrival' } as const

// `./tr` é a CLI do projeto; dentro da sessão o `tr-harness` do plugin também serve.
const CLI = { argv: (args: string) => ['sh', '-c', `./tr ${args} 2>/dev/null || tr-harness ${args} 2>/dev/null`], init: {} }

export type Col = { label: string; value: string; sub: string; tone?: 'success' | 'error' | 'warning' }

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
const fit = (s: string, max: number) => (s.length > max ? `${s.slice(0, Math.max(1, max - 1))}…` : s)
const FONT = "-apple-system, BlinkMacSystemFont, 'Segoe UI', system-ui, sans-serif"
// shortcut: a imagem segue o tema do sistema, não o do app; passar o tema se um dia diferirem.
const STYLE = `.l,.s{fill:#87867f;font:12px ${FONT}}.v{fill:#1f1e1d;font:600 16px ${FONT}}.d{stroke:#1f1e1d;stroke-opacity:.12}.warning{fill:#a86400}.success{fill:#2e7d32}.error{fill:#c62828}@media (prefers-color-scheme:dark){.v{fill:#ecebe6}.d{stroke:#fff;stroke-opacity:.14}.warning{fill:#e3a03d}.success{fill:#6abf69}.error{fill:#ef6a5a}}`

// As colunas de uma viagem num desenho só, para a tela gráfica: a linha de cima e as divisórias de 1 px, com
// colunas exatas. Em texto, num tipo proporcional, as colunas não se alinham e não há como traçar a divisória.
export function columnsSvg(cols: Col[], width = 720): string {
  const height = 64
  const colW = width / Math.max(1, cols.length)
  let body = `<line class="d" x1="0" y1="0.5" x2="${width}" y2="0.5"/>`

  cols.forEach((c, i) => {
    const x = i * colW + (i === 0 ? 0 : 12)
    const tone = c.tone ? ` ${c.tone}` : ''

    if (i > 0) {
      body += `<line class="d" x1="${i * colW}" y1="14" x2="${i * colW}" y2="${height - 2}"/>`
    }

    body += `<text class="l" x="${x}" y="24">${esc(c.label)}</text>`
    body += `<text class="v${tone}" x="${x}" y="44">${esc(fit(c.value, Math.floor((colW - 16) / 9)))}</text>`
    body += `<text class="s${c.tone === 'warning' || c.tone === 'error' ? tone : ''}" x="${x}" y="61">${esc(fit(c.sub, Math.floor((colW - 16) / 6.2)))}</text>`
  })

  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}"><style>${STYLE}</style>${body}</svg>`
}

export const gatesLine = (gates: Gate[]): string => {
  const ok = gates.filter(g => g.state === 'ok').length
  const bad = gates.filter(g => g.state === 'rejected' || g.state === 'owner').length

  return `gates ${ok}/${gates.length}` + (bad > 0 ? ` ✗${bad}` : '')
}

export const needsOwner = (trip: Trip): boolean =>
  trip.agents.some(a => a.state === 'owner') || trip.gates.some(g => g.state === 'owner')

// O estúdio é servido nesta máquina pelo plugin: o comando o sobe (se preciso) e o abre no navegador.
async function openStudio($: EngineInterface): Promise<boolean> {
  const run = await $.process.run(CLI.argv('studio'), { ...CLI.init, timeoutMs: 30000 }).catch(() => undefined)

  return run !== undefined && run.exitCode === 0
}

// Abre uma janela de terminal dentro do terminal do agente: é ali que o dono olha o trabalho e, se quiser, intervém.
async function openTerminal($: EngineInterface, name: string): Promise<void> {
  const run = await $.process.run(CLI.argv(`a ${name} --window`), { ...CLI.init, timeoutMs: 20000 }).catch(() => undefined)

  if (run === undefined || run.exitCode !== 0) {
    $.ui.toast(`Could not open ${name}; try ./tr a ${name} in a terminal`)
  }
}

// O nome vem do tmux, que só dá letras, dígitos, `-` e `_`; qualquer outra coisa não vira botão nem comando.
export const isAgentName = (name: string): boolean => /^[A-Za-z0-9_-]{1,80}$/.test(name)

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    // O estúdio é do maestro. Um peixe (orquestrador, executor, revisor) também carrega o plugin, mas não
    // tem a quem mostrar: nele não há faixa nem leitura a cada cinco segundos.
    const role = await $.process
      .run(['sh', '-c', 'printf %s "$TR_ROLE$FULLCHICO_ROLE$TR_REPORT"'], { timeoutMs: 5000 })
      .catch(() => undefined)

    if (role !== undefined && role.stdout.trim() !== '') {
      return next(e)
    }

    const refresh = async () => {
      const run = await $.process.run(CLI.argv('l --json'), { ...CLI.init, timeoutMs: 20000 }).catch(() => undefined)

      if (run === undefined || run.stdout.trim() === '') {
        return
      }

      try {
        const data = JSON.parse(run.stdout) as Snapshot | { error: string }

        if (!('error' in data)) {
          await update($, snapshot, () => data)
        }
      } catch {
        // uma leitura que falhou não apaga a anterior
      }
    }

    await $.command.register({ name: 'tr-studio', description: 'Open the tr studio in the browser: the trips of this project, live' })
    await refresh()
    $.clock.every(5000, () => void refresh())

    return next(e)
  })

  on('command.run', { command: 'tr-studio' }, async $ => ({
    text: (await openStudio($))
      ? 'Studio opened in the browser: every trip live, and each agent terminal one click away.'
      : 'Could not open the studio. Try in a terminal, in the project folder: ./tr studio',
  }))

  on('ui.render', { component: 'AbovePrompt' }, async ($, e, next) => {
    const data = await read($, snapshot)
    const all = (data?.trips ?? []).filter(t => t.departed || t.planned)
    // A faixa é da sessão, e a sessão está numa pasta: mostra a viagem desta pasta. As outras do projeto viram um
    // contador, e seguem a um clique no Studio. Da estação (pasta sem demanda própria) o maestro vê todas.
    const live = data?.station ? all : all.filter(t => t.here)
    const elsewhere = all.length - live.length
    const owing = data?.memoryPending ?? []

    if (e.props.hasSurvey || (live.length === 0 && owing.length === 0 && elsewhere === 0)) {
      return next(e)
    }

    // Nada desta pasta em viagem: a faixa fica só com o que sobra saber (memória por atualizar, viagens de
    // outras pastas) e com o caminho para o estúdio.
    if (live.length === 0) {
      const { Box, Button, Text } = $.ui.resolve(e)
      const under = await next(e)
      const line = (
        <Box flexDirection="row" alignItems="center" gap={2} width={e.surface === 'terminal' ? e.props.bodyColumns : undefined}>
          <Text bold>🚆 FullChico Harness</Text>
          {owing.length > 0 && <Text color="warning">✎ memory pending: {owing.join(', ')}</Text>}
          {elsewhere > 0 && <Text dimColor>+{elsewhere} elsewhere</Text>}
          <Box flexGrow={1} />
          <Button key="studio" plain label="Studio" onPress={async () => { await openStudio($) }} />
        </Box>
      )

      return under ? <Box flexDirection="column">{line}{under}</Box> : line
    }

    const { Box, Button, Text } = $.ui.resolve(e)
    const below = await next(e)
    const stack = (mine: NonNullable<typeof below>) => (below ? <Box flexDirection="column">{mine}{below}</Box> : mine)
    // bodyColumns conta células do terminal; numa tela gráfica os botões são mais largos e a linha quebraria.
    const width = e.surface === 'terminal' ? e.props.bodyColumns : undefined
    const toggle = () => update($, isDetailed, now => !now)
    const studio = async () => {
      if (!(await openStudio($))) {
        $.ui.toast('Could not open the studio; try ./tr studio in a terminal')
      }
    }
    const rework = (trip: Trip) => trip.gates.reduce((sum, g) => sum + g.rejections, 0)
    const failed = (trip: Trip) => trip.gates.some(g => g.state === 'rejected' || g.state === 'owner')
    const tone = (trip: Trip) => (needsOwner(trip) ? 'warning' : failed(trip) ? 'error' : 'success')

    // A faixa nunca some enquanto há viagem: encolhe para uma linha (compacto) ou abre as colunas (detalhes).
    // Nos dois modos o começo e o fim da linha são botões, nos mesmos lugares: é o que a mantém alinhada com
    // as faixas dos outros plugins e sem pular de posição ao trocar de modo.
    const detailed = await read($, isDetailed)
    const first = live.find(t => t.here) ?? live[0]!
    const head = (
      <Button key="tr" plain onPress={toggle}>
        <Text bold>🚆 FullChico Harness</Text>
      </Button>
    )
    // Botões soltos na linha, um ao lado do outro: agrupados num fragmento a tela gráfica os empilha.
    const studioButton = <Button key="studio" plain label="Studio" onPress={studio} />
    const modeButton = <Button key="details" plain label={detailed ? 'Compact' : 'Details'} onPress={toggle} />

    if (!detailed) {
      // Compacto: só ícone e contagem. O que cada número quer dizer aparece ao abrir Details.
      const rejected = first.gates.filter(g => g.state === 'rejected' || g.state === 'owner').length
      const waiting = first.agents.filter(a => a.state === 'owner').length + first.gates.filter(g => g.state === 'owner').length
      // ↻ é o histórico: quantas vezes um portão reprovou nesta viagem, mesmo que já tenha sido refeito e aprovado.
      const rework = first.gates.reduce((sum, g) => sum + g.rejections, 0)
      const deliveries = (data.delivered || []).length

      return stack(
        <Box flexDirection="row" alignItems="center" gap={2} width={width}>
          {head}
          <Text bold color={tone(first)}>{first.demand}</Text>
          {/* Entregue: ✓ com o total de entregas do projeto, no lugar da etapa. Em viagem: a etapa aqui e o total, apagado, no fim. */}
          {first.delivered ? <Text color="success">✓ {Math.max(deliveries, 1)}</Text> : <Text dimColor>{STAGE[first.stage]}</Text>}
          <Text color="suggestion">☑ {first.tickets.done}/{first.tickets.total}</Text>
          {first.stage === 'arrival' && (
            <Text color="merged">◆ {first.gates.filter(g => g.state === 'ok').length}/{first.gates.length}</Text>
          )}
          {rejected > 0 && <Text color="error">✗ {rejected}</Text>}
          {rework > 0 && <Text color="claude">↻ {rework}</Text>}
          {waiting > 0 && <Text color="warning">⚠ {waiting}</Text>}
          {owing.length > 0 && <Text color="remember">✎ {owing.length}</Text>}
          {live.length + elsewhere > 1 && (
            <Text dimColor>+{live.length - 1 + elsewhere}{elsewhere > 0 && live.length === 1 ? ' elsewhere' : ''}</Text>
          )}
          {!first.delivered && deliveries > 0 && <Text dimColor>✓ {deliveries}</Text>}
          <Box flexGrow={1} />
          {studioButton}
          {modeButton}
        </Box>,
      )
    }

    const columnsOf = (trip: Trip): Col[] => {
      const bad = trip.gates.filter(g => g.state === 'rejected' || g.state === 'owner').map(g => g.name)
      const waiting = trip.agents.filter(a => a.state === 'owner').map(a => a.name)

      return [
        { label: trip.here ? 'trip · this folder' : 'trip', value: trip.demand,
          sub: trip.delivered ? '✓ delivered · terminals can be closed' : STAGE[trip.stage], tone: tone(trip) },
        { label: '☑ tickets', value: `${trip.tickets.done}/${trip.tickets.total}`,
          sub: trip.adjustments.total > 0 ? `adjustments ${trip.adjustments.done}/${trip.adjustments.total}` : 'no adjustments' },
        { label: '◆ gates', value: trip.stage === 'arrival' ? `${trip.gates.filter(g => g.state === 'ok').length}/${trip.gates.length}` : '—',
          sub: (bad.length > 0 ? `✗ rejected: ${bad.join(', ')}` : trip.stage === 'arrival' ? 'none rejected' : 'run at arrival')
            + (rework(trip) > 0 ? ` · ↻ ${rework(trip)} redone` : ''),
          ...(bad.length > 0 ? { tone: 'error' as const } : {}) },
        { label: 'agents', value: String(trip.agents.length),
          sub: waiting.length > 0 ? `⚠ waiting for you: ${waiting.join(', ')}` : needsOwner(trip) ? '⚠ a gate waits for your decision' : trip.models.orchestrator || 'none open',
          ...(needsOwner(trip) ? { tone: 'warning' as const } : {}) },
      ]
    }
    // No terminal as colunas são texto, com a largura em células; na tela gráfica, um desenho com as divisórias.
    const row = (trip: Trip) => {
      const cols = columnsOf(trip)

      if (e.surface === 'desktop') {
        const { Svg } = $.ui.resolve(e)

        return <Svg source={columnsSvg(cols)} alt={cols.map(c => `${c.label} ${c.value}, ${c.sub}`).join('; ')} />
      }

      return (
        <Box flexDirection="row">
          {cols.map(c => (
            <Box flexDirection="column" {...(width === undefined ? { width: '25%' } : { width: Math.max(12, Math.floor(width / 4) - 2) })}>
              <Text dimColor>{c.label}</Text>
              <Text bold color={c.tone}>{c.value}</Text>
              <Text dimColor wrap="truncate-end">{c.sub}</Text>
            </Box>
          ))}
        </Box>
      )
    }

    return stack(
      <Box flexDirection="column" width={width} gap={e.surface === 'desktop' ? 1 : 0}>
        <Box flexDirection="row" alignItems="center" gap={2}>
          {head}
          <Text dimColor>{live.length} {live.length === 1 ? 'trip' : 'trips'}{elsewhere > 0 ? ` · +${elsewhere} elsewhere` : ''}{(data.delivered || []).length > 0 ? ` · ✓ ${data.delivered.length} delivered` : ''}</Text>
          {owing.length > 0 && <Text color="warning">✎ memory pending: {owing.join(', ')}</Text>}
          <Box flexGrow={1} />
          {studioButton}
          {modeButton}
        </Box>
        {width !== undefined && <Text dimColor wrap="truncate-end">{'─'.repeat(width)}</Text>}
        {live.slice(0, 4).map(trip => {
          const open = trip.agents.filter(a => a.state !== 'ended' && isAgentName(a.name))

          // Uma viagem com terminais de pé ganha a linha deles: um clique abre o terminal do agente.
          return open.length === 0 ? row(trip) : (
            <Box flexDirection="column">
              {row(trip)}
              <Box flexDirection="row" alignItems="center" gap={1}>
                <Text dimColor>terminals</Text>
                {open.map(agent => (
                  <Button
                    key={`open-${agent.name}`}
                    plain
                    label={`${agent.state === 'owner' ? '⚠ ' : agent.role === 'orchestrator' ? '▸ ' : ''}${agent.name}`}
                    onPress={() => openTerminal($, agent.name)}
                  />
                ))}
              </Box>
            </Box>
          )
        })}
      </Box>,
    )
  })
}
