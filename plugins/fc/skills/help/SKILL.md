---
name: help
description: Explica como o plugin FullChico Harness (fc) funciona — as seis camadas, o ciclo de cada demanda, o doctor, a memória e os comandos. Use quando o dono perguntar o que o plugin faz, como usar, em que ordem rodar as camadas, o que é cada skill fc:* ou cada comando do mattloop.
---

# Como o FullChico Harness funciona

Responda ao dono em português, curto, a partir deste texto. Se ele perguntar sobre o estado do projeto, rode o comando indicado em vez de supor.

## A ideia
O plugin é um facilitador nativo do Claude Code: configura agentes, skills, ganchos, guardrails, MCP e memória do jeito que a doc oficial manda, e amarra o ciclo do Matt Pocock (skills `mattpocock-skills`) com ganchos. **O dono só participa da entrevista**; depois do "ok" o ciclo segue sozinho até a retro. Tudo o que o dono aceita passa por ele — o aceite da fábrica só vale pelo prompt de permissão.

## As seis camadas (uma vez por projeto, nesta ordem)
| # | Camada | Como rodar | O que faz |
|---|---|---|---|
| 1 | Instalação | `claude plugin install fc@<marketplace> --scope project` e `mattloop install` | traz as dependências (Matt, ponytail, headroom) e grava modelo da sessão, subagentes em Sonnet, proibição de subagente Opus e as regras que fazem o aceite (registro e `--fresh`) passar pelo prompt. Projeto que veio de versão antiga (v5): `mattloop install --fresh` mostra o plano e `--yes` o executa (backup, tira os restos, volta para a `main`; o histórico e as branches ficam) |
| 2 | Análise do projeto | `mattloop analyze` | levanta stack, sinais (API, tela, banco), scripts, processo concorrente e o grafo; grava `analysis.json` |
| 3 | Fluxo do Matt | `/fc:flow` (só o dono dispara) | remove o processo concorrente (ex.: OpenSpec) item por item, mantém o histórico e confere o setup do Matt |
| 4 | Scan + radar | `/fc:scan` (só o dono) | melhorias de CLAUDE.md, permissões, domínio e arquitetura; código vira demanda sugerida; o radar sugere skills dos marketplaces (`/fc:radar`) |
| 5 | Fábrica | `/fc:registry` (só o dono) | entrevista o que o projeto precisa garantir e cria nativo (agente, gancho, guardrail, MCP), ligando cada um a um passo do loop; mapa em `.claude/fc.json` |
| 6 | Memória | automática no fechamento | a retro grava o que a demanda ensinou na memória nativa do Claude; o `fc:dreams` consolida a cada 5 demandas ou com o índice acima de 70% |

## Cada demanda (o ciclo)
Peça em linguagem natural. O ciclo (`fc:cycle`) segue: entrevista (`grill-with-docs`) → `to-spec` → `to-tickets` → `implement-spec` (implementadores em worktree, TDD e code-review do Matt) → `pr` → passos do loop na entrega → retro, audit, memória (e dreams quando devido) no fechamento.
- O gancho `Stop` puxa a próxima etapa; com 3 bloqueios seguidos sem avançar, libera (ou, se um passo `block` travou, fecha o passo e segue).
- Passo `block`: o agente termina com `VERDICT: ok|findings`; com achados, corrige e roda de novo; na 2ª volta o achado vira demanda sugerida.
- Falha que já existia antes da demanda vira demanda sugerida e não trava o ciclo.
- Achados e sugestões chegam ao dono junto com a retro.

## Doctor
O **cinto** (mattpocock-skills, ponytail, headroom, rtk, graphify) é ligado e desligado por projeto com `mattloop plugin on|off <nome|all>`; `plugin list` mostra, por item, instalado · ligado · ativo. `off` nunca desinstala nem mexe na máquina: desliga pelo `claude plugin disable --scope project` e desfaz só o que o item gravou no projeto (headroom: roteamento e ganchos; ponytail: modo ultra; rtk e graphify: chave `env.FC_RTK` / `env.FC_GRAPHIFY` = `off` em `.claude/settings.json`, que o gancho do rtk e o `analyze` leem). O doctor mostra uma linha por item; plugin do cinto que falha é obrigatório, com a correção `mattloop plugin on <nome>`.

`mattloop doctor` cuida só da **saúde do harness**: plugin e dependências instalados e atualizados, regras do install, ganchos, artefatos nativos válidos, memória ligada e índice no limite, e arquivos em formato antigo. Não analisa o projeto (isso é `mattloop analyze`).

## Comandos do motor (`"${CLAUDE_PLUGIN_ROOT}/bin/mattloop" <comando>`)
`status` (demanda e etapa atuais) · `next` (próximo passo) · `install [--fresh [--yes]]` (liga o cinto no projeto ao fim) · `plugin [list]` · `plugin on|off <mattpocock-skills|ponytail|headroom|rtk|graphify|all>` (liga ou desliga o item só neste projeto; vale na próxima sessão) · `doctor` · `analyze` · `flow` · `scan` · `radar` · `loop [add|remove]` (passos do loop) · `registry --save` (aceite; pede o prompt de permissão) · `apply` (materializa o mapa aceito) · `memory none "<motivo>"|backup|dream-done`.

## Onde fica cada coisa
- Processo (skills, ganchos, motor): no plugin, igual em todos os projetos.
- Decisões e estado do projeto: `<.git>/mattloop/` (só nesta máquina).
- Mapa e artefatos nativos do projeto: `.claude/fc.json`, `.claude/agents/`, `.claude/settings.json`, `.mcp.json` (podem ir para o git do time).
- Memória do Claude: `~/.claude/projects/<projeto>/memory/` (nativa, desta máquina); regra de negócio fica no glossário e nos ADRs do Matt.
