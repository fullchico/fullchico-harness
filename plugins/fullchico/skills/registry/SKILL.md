---
name: registry
description: A fábrica do harness (preparação do projeto). Entrevista geral que descobre o que o projeto precisa garantir a cada demanda e encaminha para as skills de submódulo (skills, agents, gates, hooks, guardrails, mcp). Só o dono dispara.
disable-model-invocation: true
---

# Registro (a entrevista geral)

Esta skill **pergunta e encaminha**; quem grava cada coisa são as skills de submódulo, cada uma com o seu JSON e os seus limites.

**Entrevista:** cada rodada vai pela `AskUserQuestion` (até 4 perguntas, 2 a 4 opções, a recomendada primeiro com "(Recomendado)"); pergunta aberta fica em texto; sem a ferramenta (`-p`), texto. Conduza pela skill `mattpocock-skills:grilling` (ferramenta Skill): a pauta abaixo é a árvore de decisões, recomendação em cada pergunta, "sim" aceita.

## 1. Ler o projeto
`"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" analyze --no-graph` e `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" skills context --json` (stack, sinais, glossário, ADRs, módulos, skills instaladas), `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" loop` (passos atuais) e `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" radar --json` (lacunas e catálogo). Critério de pronto: você sabe o que o projeto é e o que o ciclo já garante.

## 2. Perguntar o que garantir
Comece por: **o que este projeto precisa garantir a cada demanda?** Recomende pelos sinais (tem tela → validar a interface; API com autenticação → revisão de segurança; sem CI → checagem na chegada; muito padrão próprio → skill do projeto + agente que o confere). Não proponha o que o ciclo do Matt já garante (tdd, code-review).

## 3. Encaminhar, na ordem das dependências
Cada garantia aceita vira uma cadeia; percorra-a de baixo para cima, chamando a skill (ferramenta Skill) e voltando aqui ao fim de cada uma:

| Precisa de | Skill | Quando |
|---|---|---|
| uma skill (padrão do projeto, método de terceiros) | `fullchico:skills` | buscar, importar ou criar |
| um agente que a aplica | `fullchico:agents` | revisor, qualidade, segurança, design |
| um passo obrigatório no loop | `fullchico:gates` | agente (`block`/`suggest`) ou skill (`suggest`) em `spec`, `delivery` ou `closing` |
| automação por evento | `fullchico:hooks` | linter, aviso, bloqueio |
| barrar, perguntar ou liberar | `fullchico:guardrails` | segredos, comandos perigosos |
| ferramenta externa | `fullchico:mcp` | Figma, Linear, banco |

Se o mapa ainda não tem `loop`, mantenha o audit: aceite `loop.audit` e rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" loop add audit --stage closing --skill ponytail-audit --suggest`.

## 4. Fechar
Rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" doctor` e `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" loop`, e mostre ao dono item por item: o que foi criado (caminho nativo) e o loop final. Critério de pronto: cada garantia aceita aparece no doctor como instalada e válida, ou você diz qual falhou e por quê. O `apply` e o `loop add/remove` commitam a preparação; não commite à mão.

## O aceite é do dono (vale para todas as skills de submódulo)
O comando `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" registry --save` (stdin `{"decisions":[{"id":"<submódulo>.<nome>","answer":"yes|no","content":<JSON>}]}`; passe por heredoc com aspas, que não quebra com apóstrofo no texto: `cat <<'EOF' | "${CLAUDE_PLUGIN_ROOT}/bin/fullchico" registry --save`, o JSON e `EOF` em linha própria), o `apply`, o `loop add` e o `loop remove` pedem o "sim" no prompt de permissão do Claude Code; deixe o prompt aparecer para ele e nunca o contorne. Só o que o dono aceitou na entrevista vira `yes`, e todo `yes` leva `content` (o JSON do item exatamente como vai ficar no mapa). Se o mapa mudar depois do aceite, o `apply` relata "o mapa mudou depois do aceite": mostre o que mudou e grave um novo `yes`. `no` para um id aceito o revoga (o artefato já aplicado fica; o doctor o aponta). `apply` sai 1 quando há item sem aceite vigente.

**Só entre demandas:** com uma demanda aberta (com spec, já tocada pelo ciclo, não fechada nem cancelada; pasta antiga de projeto existente não conta), `registry --save`, `apply` e `loop add/remove` recusam com "registro recusado" e saem 1. O registro muda o processo; no meio de uma demanda ele a mudaria e commitaria na branch dela. Rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" status` antes de começar; se houver demanda aberta, conduza a entrevista e guarde as decisões, mas grave só depois do fechamento.

**Garantia e limite:** toda materialização e todo gate passam pelo prompt do dono; a escrita fora dele (no `registry.json` ou na chave `loop` do mapa) é negada ou desfeita pelo gancho seguinte. Nenhum arquivo local é à prova de um agente com terminal; a garantia real é o prompt, então nunca tente contorná-lo. As outras chaves do mapa (`skills`, `agents`, `hooks`, `guardrails`, `mcp`) você edita livre, preservando o resto.
