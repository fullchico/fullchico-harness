---
name: doctor
description: Analisa o projeto, acerta o setup e confere a saúde do harness — de uma tacada só, para projeto novo ou existente. Use também quando sentir que o projeto saiu dos trilhos: ele reanalisa como projeto existente, acha o que quebrou ou ficou de fora e corrige com a sua aprovação. Só o dono invoca (/fullchico:doctor, ou /fullchico sem texto).
argument-hint: "[o que você sentiu que saiu dos trilhos]"
disable-model-invocation: true
allowed-tools: Bash(DISABLE_TELEMETRY=1 npx -y skills@latest add DietrichGebert/ponytail *), Bash(DISABLE_TELEMETRY=1 npx -y skills@latest add mattpocock/skills *)
---

# Doctor: analisar, acertar e conferir

O que o dono sentiu (opcional): `$ARGUMENTS`

O mesmo caminho serve para projeto **novo** (não há nada instalado: o doctor monta) e **existente** (o doctor reanalisa e corrige a deriva). Sempre parte do estado de agora, nunca do que se lembra.

**Entrevista:** a skill `grilling` do Matt, com perguntas montadas **do que a análise achou** (a diferença entre o projeto e o harness), nunca genéricas. Cada rodada pela `AskUserQuestion` (até 4 perguntas, 2 a 4 opções, a recomendada primeiro com "(Recomendado)"); sem a ferramenta (`-p`), texto. Cada peça só é gravada ou removida depois do "sim" do dono àquela peça.

## 1. Ferramentas do projeto
`"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" doctor` mostra o que falta. Para o que faltar, mostre ao dono o que será instalado e de onde, e rode, exatamente nesta forma (Node 22.20 ou mais novo):
- ponytail: `DISABLE_TELEMETRY=1 npx -y skills@latest add DietrichGebert/ponytail --skill ponytail -a claude-code -a codex -y`
- Matt: `DISABLE_TELEMETRY=1 npx -y skills@latest add mattpocock/skills --skill grilling --skill domain-modeling --skill setup-matt-pocock-skills -a claude-code -a codex -y`
O rtk é da máquina (`which rtk`); não instale. Se o Claude Code negar a instalação, não contorne: mostre os comandos ao dono e siga sem as skills.

## 2. Analisar como projeto existente
Rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" analyze` e `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" skills context --json`. Leia `CLAUDE.md`/`AGENTS.md`, o manifesto da stack, a pasta de testes, `git log --oneline -20` e o estado do harness: `.claude/settings.json`, `.claude/fullchico-map.json`, `.claude/agents/`, `.mcp.json`, `.agents/skills/`. Diga ao dono, em 3 linhas, o que o projeto é hoje e o que o harness cobre.

## 3. Saúde do que já está instalado
Confira peça por peça, com prova (rode, não suponha):
| Peça | Como conferir | Estado |
|---|---|---|
| hook | execute o comando à mão com uma entrada típica e anote o código de saída; o script existe? | ok, quebrado ou ausente |
| guardrail | sintaxe válida; o arquivo protegido ainda existe ou é esperado | ok ou velho |
| agente | tem `name`, `description`, `tools`; modelo não é Opus | ok ou inválido |
| MCP | `.mcp.json` válido, segredos só `${VAR}` | ok ou inválido |
| skills | `.claude/skills/<nome>` e `skills-lock.json` batem | ok ou faltando |
| teste do projeto | rode (`npm test` ou equivalente) | passa, falha ou não existe |
Peça que referencia algo que sumiu (script apagado, comando que não existe mais) é **velha**: candidata a `remove` ou a recriar.

## 4. Lacunas e deriva
Compare o que a análise achou com o que o harness cobre: stack ou ferramenta nova sem hook, `.env` ou chave nova sem guardrail, teste sem hook, revisão sem agente, integração sem MCP. Se o dono disse o que sentiu, comece por aí: traduza em peça (ex.: "o Claude pula a entrevista" vira o hook de lembrete a cada pedido; "mexe no que não devia" vira guardrail). Cada lacuna cita o sinal que a motivou; sem sinal, não sugira.

## 5. Corrigir
Para cada item, pergunte (`grilling`) e, no "sim", grave pela skill do tipo (leia `${CLAUDE_PLUGIN_ROOT}/skills/<skill>/SKILL.md`):
- criar ou trocar: `fullchico add ...` (`hooks`, `guardrails`, `agents`, `mcp`, `skills`);
- tirar o velho: `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" remove hook|agent|mcp|skill <nome>` ou `remove guardrail <lista> <regra>`. O motor só apaga o que ele mesmo escreveu; o que o dono escreveu à mão fica.
- **Fixo: ponytail.** Garanta o hook `SessionStart` que o ativa ("Use a skill ponytail (nível ultra) em toda tarefa de código"); se faltar, grave.
- Fluxo do Matt (tracker, glossário, ADRs): ofereça `/setup-matt-pocock-skills` se o dono quiser.

## 6. Fechar
Tabela `peça | estado antes | o que foi feito | estado agora`. Rode de novo o que provou a saúde (hooks à mão e teste) e mostre o resultado. Diga que hooks, regras e agentes novos valem numa **sessão nova**: peça ao dono para abri-la e conferir.
