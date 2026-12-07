<img src="https://fullchico.github.io/fullchico-harness/mascote.png" alt="" width="72" align="right">

# FullChico Harness (v5, obsoleta)

> [!WARNING]
> **Obsoleta: esta branch não é mantida, não recebe correções e não é recomendada.** Ela guarda a v5 só como
> histórico. A versão atual está na branch [`main`](https://github.com/fullchico/fullchico-harness/tree/main).

[![npm](https://img.shields.io/npm/v/@fullchico/harness?label=npm&color=1d1b16)](https://www.npmjs.com/package/@fullchico/harness)
[![ci](https://github.com/fullchico/fullchico-harness/actions/workflows/ci.yml/badge.svg)](https://github.com/fullchico/fullchico-harness/actions/workflows/ci.yml)

[Página do projeto](https://fullchico.github.io/fullchico-harness/) · [Pacote no npm](https://www.npmjs.com/package/@fullchico/harness)

**Um plugin por projeto para Claude Code e Codex.** Você faz o pedido e responde a uma entrevista; o plugin
escreve o critério, distribui o trabalho entre agentes em paralelo e só declara a entrega depois que
revisores independentes conferem o resultado contra o que você aceitou.

```bash
npx @fullchico/harness@latest install
```

Rode na pasta do projeto. O pacote só instala: não é biblioteca para importar no app.

## Como funciona

A entrega é um trem, com início e fim. Você só é chamado nas bordas.

| Momento | O que acontece |
|---|---|
| **Embarque** | a entrevista vira spec e tickets; você aceita o critério escrito e escolhe os modelos da viagem |
| **Viagem** | os tickets correm em paralelo, cada executor no seu worktree e no seu terminal, sem portão no caminho |
| **Chegada** | todos os portões de fim rodam de uma vez; cada revisor confere o entregue contra o critério aceito |
| **Ajuste** | cada reprovação vira um ajuste; só o portão que reprovou é revalidado |
| **Limite** | passou do limite de reprovações de um portão (3 por padrão), a decisão volta para você |

<img src="https://fullchico.github.io/fullchico-harness/img/elefante-peixes-tubarao.png" alt="O elefante conduz, os peixinhos executam, o tubarão valida" width="720">

| Papel | Quem é | O que faz |
|---|---|---|
| **Maestro** | a sua sessão do Claude Code | conversa com você, fecha a definição e guarda o que foi entregue |
| **Orquestrador** | um agente montado para a demanda | coordena executores e revisores, integra e relata ao maestro |
| **Executores** | um agente por ticket | executa o ticket e é desmontado ao relatar |
| **Revisores** | um agente por portão | valida na chegada e assina o certificado |

- **Modelos por viagem.** A cada partida você escolhe o modelo do orquestrador, o dos executores e o dos
  revisores, em Claude ou Codex. O nome do modelo é um apelido para a versão mais nova.
- **Quem planeja não executa.** Com tickets abertos, o maestro e o orquestrador não escrevem código.
- **O agente fica na caixa.** O orquestrador age só dentro do projeto e o executor só dentro da demanda. Se
  precisar de algo fora disso, o executor pede ao orquestrador, que concede ou recusa sem interromper você.
- **Quem produziu não assina.** O revisor recebe o critério e o código, nunca a explicação de quem escreveu.

## Começar

A máquina precisa de Git, Node 18+, Python 3.9+, **tmux**, **rtk** e do Claude Code. O Codex só é necessário
para quem usar modelos dele. O instalador confere tudo no fim e diz o que falta.

```bash
npx @fullchico/harness@latest install        # Claude Code, Codex ou ambos (ambos é o padrão)
claude                                       # abra a sessão no projeto
```

Dentro da sessão:

1. **`/tr:configure`**, uma vez por projeto: analisa scripts, CI e ferramentas, entrevista você e propõe os
   portões. O instalador não cria portão nenhum; quem grava o registro é você.
2. **`/tr:process-plan`**, a cada demanda: entrevista, spec, tickets, o seu aceite e a partida.

Cada clone do projeto roda o `install` uma vez: ligar o plugin nas configurações não o baixa. Para atualizar,
rode o `install` de novo entre uma demanda e outra.

## Acompanhar

**Faixa no Claude Code.** Acima do prompt, uma linha mostra a viagem da pasta em que a sessão está:

```
🚆 FullChico Harness   perfil   ✓ 2   ☑ 4/4   ◆ 3/3   ↻ 1   +1
```

| Ícone | Significa |
|---|---|
| `✓` | viagem entregue; o número é o total de entregas do projeto |
| `☑` | tickets concluídos / total |
| `◆` | portões de fim aprovados / total |
| `✗` | portões reprovados agora |
| `↻` | vezes que um portão reprovou e o trabalho foi refeito |
| `⚠` | algo esperando a sua resposta |
| `✎` | entregas com a memória ainda por atualizar |
| `+N` | outras viagens do projeto, em outras pastas |

**Estúdio.** `./tr studio` abre uma página local com todas as viagens do projeto: etapas, andamento, portões,
quem executou cada ticket e, a um clique, o terminal de cada agente. Cada entrega deixa um retrato local da
viagem, e a lista de entregues abre a página de qualquer viagem passada; `Delete` apaga uma entrega do histórico, com confirmação.
O maestro anota na viagem o que vale achar depois (o link do PR, do deploy, de um ticket): um nome e um valor,
e um valor que é endereço vira link. É opcional; a skill `studio` diz ao agente o que vale anotar.

<img src="https://fullchico.github.io/fullchico-harness/img/estudio.png" alt="O estúdio mostra os indicadores, as etapas e o andamento de uma viagem" width="720">

**No terminal.** O instalador cria o `./tr` na raiz do projeto:

| Comando | O que faz |
|---|---|
| `./tr l` | o que está executando agora: tickets, etapa, portões e cada terminal |
| `./tr w` | o mesmo, ao vivo |
| `./tr studio` | abre o estúdio no navegador |
| `./tr v` | todos os agentes lado a lado, só para olhar |
| `./tr a [nome]` | entra no terminal de um agente (`Ctrl-b d` sai sem encerrar) |
| `./tr trip` | detalhes de uma viagem entregue: `detail "PR" "<link>"`, `show`, `list` |
| `./tr doctor` | a máquina e o projeto têm o que o plugin precisa? |
| `./tr deliver` | valida os portões da entrega; serve para pre-push ou CI (no CI, `fetch-depth: 0`) |
| `./tr cost` | tokens e custo estimado da entrega |
| `./tr gates`, `models`, `demand` | portões do projeto, modelos padrão e demandas em paralelo |

Cada agente é um terminal tmux com o papel, o assunto e o modelo no nome (`orq-perfil-opus`,
`exec-02-api-haiku`, `rev-bugs-sonnet`). Uma segunda demanda em paralelo viaja na própria pasta
(`./tr demand open <nome>`), com assinatura própria: os agentes de uma viagem não se misturam com os de outra.

## Portões

Portão é uma etapa obrigatória. O plugin não escolhe o seu lint nem o seu teste: exige que a etapa aconteça.
O registro fica em `.claude/harness.json`, protegido contra edição pelo agente.

```json
{
  "gates": {
    "process": { "stage": "start", "signs": "artifact", "artifact": "docs/specs/*/spec.md" },
    "quality": { "stage": "end", "signs": "command", "command": "pnpm lint && pnpm test" },
    "bugs":    { "stage": "end", "signs": "agent", "agent": "tr:bug-hunter" },
    "e2e":     { "stage": "end", "signs": "command", "command": "pnpm test:e2e", "always": false, "exclusive": true }
  }
}
```

| Campo | Valores | Para quê |
|---|---|---|
| `stage` | `start`, `middle`, `end` | antes de escrever código, num ticket específico ou na chegada |
| `signs` | `command`, `agent`, `artifact` | passa quando o comando passa, o agente aprova ou o arquivo existe |
| `always` | `true` (padrão), `false` | `false`: só vale para a demanda ou o ticket que o pede |
| `attempts` | número (padrão 3) | reprovações antes de a decisão voltar para você |
| `approval` | `auto` (padrão), `human` | `human`: exige a sua aprovação do estado já validado |
| `exclusive` | `true` ou a ordem (`1`, `2`…) | roda sozinho, depois dos outros; com ordem, um por vez |

Você grava e muda portões sem sair da sessão: o comando vira um pedido de permissão com a linha exata. Pelo
terminal, `./tr gates --register <arquivo>`, `--set <nome> "<comando>"`, `--remove <nome>` e `--check`.

Cada ticket declara o que pede:

```text
# docs/specs/perfil/issues/02-api.md
Status: open
Blocked by: 01
Middle: contract
Gates: e2e
Files: apps/api/src/perfil
```

`Blocked by:` forma o grafo: um ticket só parte quando os bloqueadores terminaram.

## Certificado

A prova de cada portão é um certificado escrito no próprio documento da demanda (o apêndice
`## Certificates` da spec) e assinado pelo commit de quem validou.

- **O que prova:** este estado do código passou por este portão, contra o critério que você aceitou. Mudou o
  código ou o critério, o certificado cai.
- **Quem assina:** você assina o critério; cada revisor assina o próprio veredito; quem executa não assina.
- **Onde vale:** em qualquer máquina, agente ou CI, porque está no Git. Nada da sua máquina entra nele.

<img src="https://fullchico.github.io/fullchico-harness/img/certificado-cartoon.png" alt="O dono assina o primeiro selo e o revisor carimba o último" width="720">

## Memória

O plugin `memory` guarda um mapa do código e notas conferidas contra ele, por projeto, carregados no começo
de cada sessão. Fica na máquina, fora do Git.

| Momento | O que acontece |
|---|---|
| Fim do `/tr:configure` | cria o mapa do código |
| Começo de cada demanda | confere o mapa e refaz só o que envelheceu |
| Cada entrega | fica devendo a atualização; o maestro é lembrado e roda `/tr:memory-dream` |

A memória não bloqueia a entrega. `/tr:memory-map` e `/tr:memory-learn` existem para rodar à mão.

## Claude Code e Codex

O maestro é sempre uma sessão do Claude Code. Orquestrador, executores e revisores podem ser Claude ou Codex,
escolhidos a cada viagem.

- **Claude Code:** plugins `tr` e `memory` ligados só no projeto, com os hooks que aplicam os trilhos.
- **Codex:** os mesmos scripts, em `.codex/harness/`. Os hooks só rodam depois que você confia neles no
  Codex; sem isso, o trabalho de um agente Codex não conta, e o plugin diz como resolver.

O instalador também traz o que o fluxo usa:

| Ferramenta | Papel |
|---|---|
| [Matt Pocock skills](https://www.skills.sh/mattpocock/skills) | entrevista, modelagem, spec, tickets, TDD e revisão; o `tr` as invoca, sem cópia adaptada |
| [Ponytail](https://www.skills.sh/dietrichgebert/ponytail) | mudanças mínimas e revisão |
| [rtk](https://github.com/rtk-ai/rtk) | compacta a saída dos comandos; obrigatório |
| [Graphify](https://github.com/Graphify-Labs/graphify) | grafo do código para a busca na memória; opcional |

## Limites honestos

- Os trilhos valem dentro das sessões em que o plugin está instalado. Fora delas, `./tr deliver` confere a
  entrega, mas nada impede uma edição direta.
- O agente e os hooks rodam como o mesmo usuário da máquina. O certificado se sustenta por três camadas: o
  hook barra o agente de escrevê-lo, tudo aparece no diff, e qualquer um recalcula os hashes.
- O certificado prova que a etapa aconteceu contra o critério aceito, não que o revisor foi bom.
- Sem o sandbox nativo (`install --sandbox`), os portões são controle de fluxo, não isolamento do sistema.
- O Codex trabalha como o Claude: sem a prisão do sistema, com o trilho nos hooks do `tr`. O Codex só roda hook
  confiado: uma vez por máquina, abra `codex` no projeto e confie nos hooks do plugin `tr` (`./tr doctor`
  confere). Sem isso, o trabalho de um agente Codex não conta. Os plugins e skills do usuário no Codex ainda
  carregam nos agentes.
- Uma tela que só uma pessoa responde (confiar numa pasta nova, revisar um hook que mudou) para o agente até
  você responder.
- O estúdio e o histórico de entregas são locais: não vão para outra máquina nem para o Git.
- Testado em macOS. O botão de abrir terminal do estúdio usa o Terminal do macOS.

## Licença

MIT.
