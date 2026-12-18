---
name: doctor
description: Analisa o projeto, acerta o setup e confere a saúde do harness — de uma tacada só, para projeto novo ou existente. Use também quando sentir que o projeto saiu dos trilhos: ele reanalisa como projeto existente, compara o acervo de skills com as fontes, acha o que quebrou, ficou velho ou de fora e corrige com a sua aprovação. Só o dono invoca (/fullchico:doctor, ou /fullchico sem texto).
argument-hint: "[o que você sentiu que saiu dos trilhos]"
disable-model-invocation: true
allowed-tools: Bash(DISABLE_TELEMETRY=1 npx -y skills@latest add mattpocock/skills *), Bash(DISABLE_TELEMETRY=1 npx -y skills@latest add https://github.com/vercel-labs/skills *), Bash(DISABLE_TELEMETRY=1 npx -y skills@latest add https://github.com/dietrichgebert/ponytail *), Bash(*/bin/fullchico* add *), Bash(*/bin/fullchico* remove *)
---

# Doctor: analisar, acertar e conferir

O que o dono sentiu (opcional): `$ARGUMENTS`

O mesmo caminho serve para projeto **novo** (não há nada instalado: o doctor monta) e **existente** (o doctor reanalisa e corrige a deriva). Sempre parte do estado de agora, nunca do que se lembra.

**Entrevista:** a skill `grilling` do Matt, com perguntas montadas **do que a análise achou**, nunca genéricas. Cada rodada pela `AskUserQuestion` (até 4 perguntas, 2 a 4 opções, a recomendada primeiro com "(Recomendado)"); sem a ferramenta (`-p`), texto. Cada peça só é gravada, instalada ou removida depois do "sim" do dono àquela peça.

## Acervo (as fontes completas do skills.sh)
| Fonte | Papel | Mínimo forçado no init |
|---|---|---|
| `mattpocock/skills` (skills.sh/mattpocock/skills) | processo | `grilling`, `domain-modeling`, `grill-with-docs` |
| `vercel-labs/skills` | achar outras skills (`find-skills`) | `find-skills` |
| `DietrichGebert/ponytail` | economia de tokens | `ponytail` |

## 1. Mínimo, forçado (no projeto, Claude Code e Codex)
Tudo mora **no projeto**: as skills ficam em `.agents/skills/` (Codex) com links em `.claude/skills/` (Claude Code), e o `skills-lock.json` registra fonte e commit; o dono versiona isso com o projeto. Veja o que já existe em `.agents/skills/` e no `skills-lock.json`. Para o que faltar do mínimo acima, mostre ao dono o que será instalado e de onde, e rode exatamente nesta forma (Node 22.20 ou mais novo):
- `DISABLE_TELEMETRY=1 npx -y skills@latest add mattpocock/skills --skill grilling --skill domain-modeling --skill grill-with-docs -a claude-code -a codex -y`
- `DISABLE_TELEMETRY=1 npx -y skills@latest add https://github.com/vercel-labs/skills --skill find-skills -a claude-code -a codex -y`
- `DISABLE_TELEMETRY=1 npx -y skills@latest add https://github.com/dietrichgebert/ponytail --skill ponytail -a claude-code -a codex -y`
Os três comandos já instalam **para o Claude Code e para o Codex** de uma vez (`.agents/skills/` e links em `.claude/skills/`): o dono não precisa portar nada à mão. Confira que cada skill do mínimo existe nas duas pastas. O `grilling` entrevista; a `domain-modeling` monta e mantém o `GLOSSARY.md` e os ADRs (`docs/adr/`); a `grill-with-docs` chama as duas. O rtk é da máquina (`which rtk`); não instale. Se o Claude Code negar a instalação, não contorne: mostre os comandos ao dono e siga.
Depois rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" doctor` para o que falta.

## 2. Analisar como projeto existente
`"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" analyze` e `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" skills context --json`. Leia `CLAUDE.md`/`AGENTS.md`, o manifesto da stack, a pasta de testes, `git log --oneline -20` e o harness: `.claude/settings.json`, `.claude/fullchico-map.json`, `.claude/agents/`, `.mcp.json`, `.agents/skills/`. Diga ao dono, em 3 linhas, o que o projeto é hoje e o que o harness cobre.

## 3. Saúde do que está instalado
Confira peça por peça, com prova (rode, não suponha):
| Peça | Como conferir | Estado |
|---|---|---|
| hook | execute o comando à mão com uma entrada típica; o script existe? | ok, quebrado ou ausente |
| guardrail | sintaxe válida; o arquivo protegido ainda existe | ok ou velho |
| agente | tem `name`, `description`, `tools`; modelo não é Opus | ok ou inválido |
| MCP | `.mcp.json` válido, segredos só `${VAR}` | ok ou inválido |
| teste do projeto | rode (`npm test` ou equivalente) | passa, falha ou não existe |
Peça que referencia algo que sumiu é **velha**: candidata a `remove` ou a recriar.

## 4. Acervo contra as fontes (acha o errado e o obsoleto) — OBRIGATÓRIO
Rode **os três comandos, nesta ordem, e guarde a saída de cada um** (é a evidência do passo):
1. instalado: `npx skills list` (do projeto) e o `skills-lock.json` (fonte e commit de cada skill);
2. na fonte, **uma vez por fonte do acervo** (`mattpocock/skills`, `https://github.com/vercel-labs/skills`, `https://github.com/dietrichgebert/ponytail`): `DISABLE_TELEMETRY=1 npx -y skills@latest add <fonte> --list` (a lista atual completa, com descrição; é a leitura do skills.sh/<fonte>);
3. atrasada: `DISABLE_TELEMETRY=1 npx -y skills@latest check` (sai 1 se há atualização).
Aponte três coisas: **removida ou obsoleta** (instalada, mas já não existe na fonte: o skills.sh pode mostrar nomes antigos que o repositório já não tem), **nova** que serve ao projeto, e **desatualizada**. Atualizar é `npx skills update <nome>` e tirar é `npx skills remove <nome>` (no projeto), cada um com o "sim" do dono.

## 5. Rodada fechada de recomendações, em duas etapas — OBRIGATÓRIA, mesmo que a resposta seja "nenhuma"
Sugira só o que o projeto pede, citando o sinal que motivou; perguntas fechadas (`AskUserQuestion`).
1. **Processo (Matt).** Parta da lista que o `--list` de `mattpocock/skills` acabou de mostrar (passo 4): monte uma tabela **skill da lista | sinal do projeto | recomendar (sim/não)**, uma linha para cada skill que o projeto poderia usar (ex.: TypeScript, biblioteca com docs, tickets, bugs difíceis). Se nenhuma serve, escreva "nenhuma, porque <sinal>". Instale as aceitas **no projeto** com `--skill <nome> -a claude-code -a codex -y` (sem `-g`).
2. **Economia.** O **ponytail** já veio no mínimo (passo 1): confirme que `.agents/skills/ponytail` e `.claude/skills/ponytail` existem e diga ao dono. Ofereça, se ele quiser, o hook `SessionStart` que o ativa em toda sessão ("Use a skill ponytail (nível ultra) em toda tarefa de código"). Não ofereça outra skill de economia.
Dali em diante, quando surgir uma necessidade nova, use a `find-skills` (`npx skills find <consulta>`) e mostre o `SKILL.md` ao dono antes do "sim" (`/fullchico:skills`).

## 6. Lacunas do harness e correção
Compare o projeto com o harness: stack ou ferramenta nova sem hook, `.env` ou chave nova sem guardrail, teste sem hook, revisão sem agente, integração sem MCP. Se o dono disse o que sentiu, comece por aí (ex.: "o Claude pula a entrevista" vira o hook de lembrete a cada pedido). No "sim" a cada peça, grave pela skill do tipo (`${CLAUDE_PLUGIN_ROOT}/skills/<skill>/SKILL.md`): criar ou trocar por `fullchico add ...`; tirar o velho por `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" remove hook|agent|mcp|skill <nome>` ou `remove guardrail <lista> <regra>` (o motor só apaga o que escreveu).

## 7. Fechar, com a prova de cada passo
Termine com a tabela de passos, **uma linha para cada passo de 1 a 6**, nesta forma: `passo | comando rodado | o que a saída mostrou | feito`. Passo sem comando rodado e sem saída é **"não feito"**, e você o diz ao dono: nunca marque feito por achar que já sabe. Depois a tabela `peça | estado antes | o que foi feito | estado agora`, incluindo o acervo (instalada, removida, atualizada). Rode de novo o que provou a saúde e mostre. Hooks, regras e agentes novos valem numa **sessão nova**: peça ao dono para abri-la e conferir.
