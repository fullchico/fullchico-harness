---
name: hooks
description: Cria hooks do projeto (.claude/settings.json) a partir de um pedido em linguagem natural — lembrar uma skill ou processo, rodar um teste ao editar, bloquear o fim da conversa até um passo. Só o dono invoca (/fullchico:hooks ou /fullchico <pedido>).
argument-hint: "[o que o hook deve fazer]"
disable-model-invocation: true
allowed-tools: Bash(*/bin/fullchico* add *), Bash(*/bin/fullchico* remove *)
---

# Hooks do projeto

Pedido do dono: `$ARGUMENTS`

Um hook é um comando que o **Claude Code** (não o modelo) executa num evento. Escolha o tipo pelo que o dono quer:

| Quer | Tipo | Força? |
|---|---|---|
| lembrar uma skill ou regra | injeta contexto (`SessionStart`, `UserPromptSubmit`) | não: é lembrete |
| rodar teste ou lint ao editar | `PostToolUse` (`Edit\|Write`) com script | só informa o Claude |
| impedir uma ação | `PreToolUse` que sai com 2 | sim |
| só terminar depois de um passo | `Stop` que bloqueia | sim, com saída (abaixo) |

## 1. Entrevista (`grilling`, perguntas do projeto)
Evento, matcher (`Edit|Write`, `Bash`), o que o hook faz, e se **só avisa ou força**. Prefira avisar: bloqueio errado trava o projeto. Em dúvida sobre evento ou campos, leia code.claude.com/docs/en/hooks.

## 2. Gravar (um comando)
```bash
echo '{"event":"PostToolUse","matcher":"Edit|Write","command":"npm test --silent --if-present >&2 || exit 2","timeout":60}' | "${CLAUDE_PLUGIN_ROOT}/bin/fullchico" add hook <id>
```
O motor confere que o programa do comando existe, grava no mapa e em `.claude/settings.json`, e recusa o que estiver errado (diga o motivo ao dono). Rode o `add` como comando simples, sem `bash -c`, `eval` nem `$(…)` em volta.

## Modelos prontos
- **Hook que instrui** (sem script): o comando devolve contexto em JSON. Só em `SessionStart` e `UserPromptSubmit`:
  `printf '%s\n' '{"hookSpecificOutput":{"hookEventName":"UserPromptSubmit","additionalContext":"<texto>"}}'`
  Texto da entrevista a cada pedido (medido: 2 de 10 para 9 de 10 no pedido seguinte): "Se este pedido é uma funcionalidade nova ou muda o comportamento do sistema, antes de spec ou código chame a skill grilling (ferramenta Skill) e entreviste o dono. Pergunta, explicação ou correção pontual: responda direto, sem entrevista."
- **Teste ao editar:** sai 0 se passou e 2 com a saída em stderr se falhou. Nunca `|| true`, que esconde a falha.
- **Script do projeto:** caminho sempre `"$CLAUDE_PROJECT_DIR"/caminho/do/script`; relativo falha (127) fora da raiz.
- **Stop que bloqueia:** o script lê o JSON de entrada e **sai 0 se `stop_hook_active` for true** (senão prende a conversa); o Claude Code corta após 8 bloqueios seguidos.

## 3. Mostrar ao dono
Evento, matcher, comando e a entrada em `.claude/settings.json`. Prove rodando o comando à mão e mostrando a saída. Que o evento chega e o Claude obedece só se vê numa **sessão nova**.

**Espelho no Codex (automático).** O mesmo `add` grava o gancho em `.codex/hooks.json` (comando com `$CLAUDE_PROJECT_DIR` trocado por `$(git rev-parse --show-toplevel)`, e `Edit|Write` ganha `apply_patch`), apontando para o **mesmo script**. Evento que o Codex não conhece é dito e não espelhado. Avise o dono: o Codex pede aprovação do gancho novo (`/hooks`), e o script precisa estar commitado para valer nos worktrees.
