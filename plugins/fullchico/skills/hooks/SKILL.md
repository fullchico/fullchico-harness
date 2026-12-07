---
name: hooks
description: Ganchos personalizados do projeto do FullChico (hooks do Claude Code em .claude/settings.json). Use quando o dono pedir uma automação ligada a um evento ("rode o linter depois de cada edição", "avise quando a sessão terminar", "bloqueie X antes de Y").
---

# Ganchos do projeto

Um gancho é um comando que o **Claude Code** (não o modelo) executa num evento. O harness grava `hooks.<id>` no mapa e o `apply` o escreve em `.claude/settings.json`.

**Entrevista:** cada rodada vai pela `AskUserQuestion` (até 4 perguntas, 2 a 4 opções, a recomendada primeiro com "(Recomendado)"); aberta em texto; sem a ferramenta, texto. Conduza pela `mattpocock-skills:grilling` e pergunte só o que falta.

## 1. Entrevista curta
- **Evento:** um da doc oficial (`PreToolUse`, `PostToolUse`, `UserPromptSubmit`, `Stop`, `SessionStart`...); em dúvida, leia code.claude.com/docs/en/hooks.
- **Matcher** (eventos de ferramenta): a ferramenta ou padrão (`Edit|Write`, `Bash`).
- **Comando:** o programa **tem de existir**; o motor recusa o que não encontra. Prefira um script do projeto versionado (ex.: `scripts/lint-on-edit.sh`). Script é código: a sessão principal não o escreve nem o commita. Se ele não existe, dispare um subagente (ferramenta Agent) que o escreve **e o commita**, mostre o script ao dono e só então grave o aceite. O `apply` não commita o script de propósito (seria código entrando por fora da regra); ele só avisa, e o `doctor` aponta o script fora do Git.
- **Efeito:** só observa (saída 0) ou bloqueia? `Stop` com bloqueio exige saída válida (decisão em JSON) para não prender a sessão; o motor recusa o `Stop` sem ela.
- **Timeout:** em segundos, se o comando é lento.

## 2. Gravar
Mostre ao dono o JSON e, no "sim", grave (o motor pede o prompt):
```bash
echo '{"decisions":[{"id":"hooks.<id>","answer":"yes","content":{"event":"PostToolUse","matcher":"Edit|Write","command":"scripts/lint-on-edit.sh","timeout":30}}]}' | "${CLAUDE_PLUGIN_ROOT}/bin/fullchico" registry --save
```
`matcher` e `timeout` são opcionais. Escreva o mesmo objeto em `hooks.<id>` no `.claude/fullchico-map.json` (preserve o resto; nunca a chave `loop`) e rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" apply`.

## 3. Provar
Rode o comando à mão com uma entrada típica e mostre a saída ao dono. Critério de pronto: o comando executa e sai com o código esperado.

## 4. Mostrar ao dono
Evento, matcher, comando, e a entrada que ficou em `.claude/settings.json`; resultado do `apply`.

## Limites
- O gancho só dispara numa **sessão nova** do Claude Code.
- Prova de efeito (que o evento chega e o gancho age) só vale em sessão real; o teste do comando à mão não a substitui.
- Gancho de `PreToolUse` que bloqueia pode travar o trabalho se estiver errado: ofereça `ask` em vez de `deny` quando a dúvida for real.

## Quando passa a valer

Na hora, na mesma sessão: o Claude Code observa `.claude/agents/`, `.claude/skills/` e o `.claude/settings.json` e recarrega sozinho (doc oficial: sub-agents, skills e settings). Se uma skill nova não aparecer, `/reload-skills`; se o lançamento do agente novo não o encontrar, abra uma sessão nova antes da demanda.
