---
name: help
description: Explica como o plugin FullChico Harness (fullchico) funciona — instalação, projeto novo e projeto existente, a preparação do projeto, o ciclo de cada demanda, o registro modular, a cafeína, o doctor, a memória, o que o motor impõe e os comandos. Use quando o dono perguntar o que o plugin faz, como usar, por onde começar, o que é cada skill fullchico:* ou cada comando do fullchico.
---

# Como o FullChico Harness funciona

Responda ao dono em português, curto, a partir deste texto; responda só ao ramo que ele perguntou. Se ele perguntar sobre o estado do projeto, rode o comando indicado em vez de supor.

## A ideia
O plugin é um facilitador nativo do Claude Code: configura agentes, skills, ganchos, guardrails, MCP e memória do jeito que a doc oficial manda, e amarra o ciclo do Matt Pocock (skills `mattpocock-skills`) com ganchos. **O dono só participa da entrevista**; depois do "ok" o ciclo segue sozinho até a retro. Toda materialização e todo gate passam pelo prompt de permissão do dono.

## Instalação (no terminal, dentro da pasta do projeto)
`fullchico setup .` — assistente: cria a pasta e o git se faltarem, confere as **ferramentas** (Matt, ponytail, headroom, rtk, graphify) nas versões travadas, liga o plugin, grava as regras (modelo da sessão, subagentes em Sonnet, aceite do dono pelo prompt), liga as ferramentas no projeto e mostra o doctor. Tudo o que grava vira commit `chore(fullchico): preparação …`. Projeto com uma instalação anterior do harness: `fullchico install --fresh` mostra o plano e `--yes` o executa.

## Projeto novo (pasta vazia)
```bash
mkdir ~/www/<projeto> && cd ~/www/<projeto>
fullchico setup .     # já faz o setup do Matt (tracker em docs/specs/) e pergunta CLAUDE.md ou AGENTS.md
claude                # sessão nova
```
O **primeiro passo é o pedido** ("quero construir um sistema de clínica para gatos"). A entrevista do Matt (`grill-with-docs`) entende a ideia, modela o domínio (glossário e ADRs) e decide a stack, que vira o primeiro ticket (a fundação). `/fullchico:scan` e `/fullchico:registry` ficam para depois da 1ª entrega, quando já há stack: o fechamento sugere, não trava.

## Projeto existente (já tem código): a preparação do projeto
Uma vez por projeto, nesta ordem, antes da primeira demanda (antes disso o Claude não pergunta nada de produto nem escreve código):
| # | Preparação | Como rodar | O que faz |
|---|---|---|---|
| 1 | Análise | `fullchico analyze` | levanta stack, sinais (API, tela, banco), scripts, processo concorrente e o grafo |
| 2 | Fluxo do Matt | `/fullchico:flow` (só o dono dispara) | remove o processo concorrente (ex.: OpenSpec) item por item e roda o setup do Matt (`docs/agents/`, tracker em `docs/specs/`) |
| 3 | Scan + radar | `/fullchico:scan` (só o dono) | melhorias de CLAUDE.md, permissões, domínio e arquitetura; código vira demanda sugerida; o radar sugere skills |
| 4 | Registro modular | `/fullchico:registry` (só o dono) | entrevista geral: o que o projeto precisa garantir vira skill, agente, gate, gancho, guardrail ou MCP (veja "Registro modular"); o aceite é seu, no prompt de permissão |

A memória é automática: a retro de cada demanda grava o que ela ensinou; o `fullchico:dreams` consolida a cada 5 demandas ou com o índice acima de 70%.

## Cada demanda (o ciclo)
Peça em linguagem natural. O ciclo (`fullchico:cycle`) decide a etapa só por arquivos: `interview` (entrevista, `grill-with-docs`, e a `spec.md`) → `tickets` → `delivery` (implementadores em worktree, branch `NNN-slug` com código citando os tickets e dois revisores, um por eixo do `code-review` do Matt: `review-standards.md` (`## Standards`) e `review-spec.md` (`## Spec`, `TESTS: pass`), cada um com `VERDICT: ok` e `Commit: <sha>`; sem PR) → `closing` (um arquivo por passo do loop, ex.: `audit.md`, a `retro.md`, a memória e os dreams quando devidos) → `end`.
- O gancho `Stop` lista de uma vez tudo o que falta da etapa e aponta para `/fullchico:cycle`; com 3 bloqueios seguidos sem o conjunto de faltas mudar, marca a demanda como fracasso; a saída é `fullchico cancel <demanda>` (a pasta fica como histórico) e recomeçar numa demanda nova.
- A evidência (`review-standards.md`, `review-spec.md`, `<passo>.md`) só vem de subagente e vale sobre o código final da branch; commitá-la (ou outros `docs/`) não a derruba, código novo sim.
- Guards: sem código antes da spec; a sessão principal nunca escreve código nem evidência (nem pelo terminal); `docs/` sem caminho de máquina, e-mail ou chave; demanda em fracasso não recebe código nem PR; o aceite do registro e os gates (`loop`) só pelo prompt de permissão (veja "Registro modular").
- Falha que já existia antes da demanda vira demanda sugerida e não trava o ciclo.
- Achados e sugestões chegam ao dono junto com a retro.

## Registro modular
Núcleo + seis submódulos. O **núcleo**: o mapa `.claude/fullchico-map.json` (o que o dono decidiu, ids `<submódulo>.<nome>`), o **aceite** (`registry --save`), o **aplicar** (`apply`, com commit) e a **conferência** (`doctor`). Cada submódulo tem a sua skill de entrada, que o Claude chama a partir de um pedido normal:
| Pedido do dono | Skill | Grava em |
|---|---|---|
| buscar, importar ou criar uma skill | `/fullchico:skills` | `.claude/skills/` |
| um agente ("revise X") | `/fullchico:agents` | `.claude/agents/` (Sonnet; Opus é recusado) |
| uma garantia obrigatória em cada demanda | `/fullchico:gates` | chave `loop` do mapa, só por `loop add/remove` (etapa `spec`, `delivery` ou `closing`) |
| uma automação por evento | `/fullchico:hooks` | `.claude/settings.json` |
| barrar, perguntar ou liberar algo | `/fullchico:guardrails` | `.claude/settings.json` (`deny`/`ask`/`allow`) |
| uma ferramenta externa | `/fullchico:mcp` | `.mcp.json` (segredo só como `${VAR}`) |
**Mapa de skills e quem dispara.** Só o dono, por comando (`disable-model-invocation`): `/fullchico:flow`, `/fullchico:scan`, `/fullchico:registry` e `/fullchico:radar` (interna). Por pedido em linguagem natural, você chama a skill: `skills`, `agents`, `gates`, `hooks`, `guardrails`, `mcp`, `help`, `cycle` (também o gancho `Stop`), `dreams` (também o fechamento) e `caffeine`. Quando o dono pede algo de registro em linguagem natural ("um agente que revise X e que seja portão no fim"), chame a skill do submódulo, não grave pelo contexto. Ela entrevista pela `grilling` e grava só por `registry --save`, `apply` e `loop add`, cada um com o prompt do dono.

**Agente ≠ gate.** O agente criado pelo registro fica disponível, não obrigatório. O gate liga o agente (ou skill) a uma etapa e só então ele vira passo obrigatório. Etapas com gate: `spec` (gate de início: julga a spec, antes dos tickets), `delivery` (na entrega, depois dos dois revisores) e `closing` (no fechamento, junto com a retro e a memória). Ganchos e guardrails valem sempre; MCP é meio para um agente ou skill.

`/fullchico:registry` é a entrevista geral que encaminha para essas, na ordem gate → agente → skill. O radar (`fullchico radar`) é fonte interna da busca de skills, junto com o skills.sh; não o ofereça como entrada. A busca começa por `fullchico skills context --json` (stack, sinais, glossário, ADRs, módulos, skills instaladas).

**Só entre demandas:** com demanda aberta, `registry --save`, `apply` e `loop add/remove` recusam ("registro recusado"); conduza a entrevista, guarde as decisões e grave depois do fechamento.

**Garantia:** `registry --save`, `apply` e `loop add/remove` pedem o prompt do dono; a chave `loop` não se escreve à mão; a escrita fora do prompt no aceite e no `loop` é detectada e desfeita. **Nenhum arquivo local é à prova de um agente com terminal**: a garantia é o prompt. O gate de agente só aceita a evidência escrita pelo próprio agente do passo (`agent_type`) e, com `block`, só fecha com `VERDICT: ok`.

## O que é imposto e o que é orientação
- **Imposto pelo motor:** código só depois da spec; a sessão principal sem código nem evidência; exposição em `docs/` barrada; ordem spec → tickets → entrega; entrega provada por arquivos (tickets fechados, branch `NNN-slug` com código, os dois revisores com `VERDICT: ok` e `Commit:` atual); gates; aceite e `loop` só pelo prompt e só entre demandas; gate de início (`spec`) antes dos tickets (ticket novo negado sem a evidência dele, pelas ferramentas de escrita; a evidência cai quando a spec muda, vista na primeira leitura depois da escrita); fracasso no 3º `Stop` igual; guards fechados quando o Matt não está instalado.
- **Orientação das skills, que o motor não confere:** que a spec saiu da `to-spec`; que o `SKILL.md` do Matt foi lido; que a entrevista usou o `grilling`; o conteúdo da retro além das cinco seções; que o revisor leu tudo. Não apresente isso como garantido.

## Limites conhecidos
Diga quando perguntarem se algo "está garantido": o hook do rtk nunca foi provado reescrevendo de verdade; as skills são prosa sem teste de conteúdo; MCP novo no `.mcp.json` pode exigir sessão nova (a doc oficial não diz); `agent_type` foi observado em sessão real, sem registro no repositório; o `apply` não commita o script de um gancho (é código: um subagente o escreve e commita), só avisa; gancho do projeto foi provado disparando numa sessão aberta depois do registro (na mesma sessão do registro não foi testado; na dúvida, sessão nova); as ferramentas de agente são validadas pela lista da doc de hoje; o tokenizador do guard do registro não entende `sudo -u x fullchico ...` nem script por arquivo.

## Cafeína
`/fullchico:caffeine` ou `fullchico awake <período>` (`3h`, `90m`, de 1 s a 24 h), `awake off`, `awake status`. Mantém o Mac acordado para controle remoto; tampa fechada ainda dorme. Enquanto o Claude trabalha, a automática já renova sozinha (desligue no projeto com `env.FULLCHICO_AWAKE=off`). É da máquina, não do projeto.

## Doctor
As **ferramentas** (mattpocock-skills, ponytail, headroom, rtk, graphify) são ligadas e desligadas por projeto com `fullchico plugin on|off <nome|all>`; `plugin list` mostra, por item, instalado · ligado · ativo. `off` nunca desinstala nem mexe na máquina: desliga pelo `claude plugin disable --scope project` e desfaz só o que o item gravou no projeto (headroom: roteamento e ganchos; ponytail: modo ultra; rtk e graphify: chave `env.FULLCHICO_RTK` / `env.FULLCHICO_GRAPHIFY` = `off` em `.claude/settings.json`, que o gancho do rtk e o `analyze` leem). O doctor mostra uma linha por item; ferramenta que falha é obrigatória, com a correção `fullchico plugin on <nome>`.

`fullchico doctor` cuida só da **saúde do harness**: plugin e dependências instalados e atualizados, regras do install, ganchos, artefatos nativos válidos, memória ligada e índice no limite, e arquivos em formato antigo. Não analisa o projeto (isso é `fullchico analyze`).

## Comandos da CLI
No terminal do dono: `fullchico <comando>` (link em `~/.local/bin`). Dentro do Claude Code, sempre pelo caminho completo: `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" <comando>`.

`awake <período>|off|status` (cafeína) · `skills context|list` (contexto para buscar skills; lista do mapa) · `status` (demanda e etapa atuais) · `next` (próximo passo) · `install [--fresh [--yes]]` (liga as ferramentas no projeto ao fim) · `plugin [list]` · `plugin on|off <mattpocock-skills|ponytail|headroom|rtk|graphify|all>` (liga ou desliga o item só neste projeto; vale na próxima sessão) · `doctor` · `analyze` · `flow` · `scan` · `radar` · `loop [add|remove]` (passos do loop; add/remove pedem o prompt) · `registry --save` (aceite do registro; pede o prompt de permissão) · `apply` (materializa o mapa aceito: agentes, skills, ganchos, guardrails, MCP; pede o prompt e sai 1 se há item declarado sem aceite) · `memory none "<motivo>"|backup|dream-done` · `cancel <demanda>` (só demanda em fracasso) · `setup <projeto>` · `dev-sync <projeto>` (chamados direto usam o binário já compilado; `tools/setup` e `tools/dev-sync` recompilam antes) · `private-check <pasta> <termos>` · `help`.

## Onde fica cada coisa
- Processo (skills, ganchos, motor): no plugin, igual em todos os projetos.
- Decisões e estado do projeto: `<.git>/fullchico/` (só nesta máquina).
- Mapa e artefatos nativos do projeto: `.claude/fullchico-map.json`, `.claude/agents/`, `.claude/settings.json`, `.mcp.json` (podem ir para o git do time).
- Memória do Claude: `~/.claude/projects/<projeto>/memory/` (nativa, desta máquina); regra de negócio fica no glossário e nos ADRs do Matt.
