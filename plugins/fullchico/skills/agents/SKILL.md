---
name: agents
description: Cria agentes do projeto (.claude/agents) a partir de um pedido em linguagem natural — revisor de código, validador, especialista da stack. Só o dono invoca (/fullchico:agents ou /fullchico <pedido>).
argument-hint: "[o agente que você quer]"
disable-model-invocation: true
allowed-tools: Bash(*/bin/fullchico* add *), Bash(*/bin/fullchico* remove *)
---

# Agentes do projeto

Pedido do dono: `$ARGUMENTS`

Um agente é um subagente nativo em `.claude/agents/<nome>.md`. Ele define **quem** faz; **quando** rodar é um hook (`/fullchico:hooks`). Sonnet é o padrão; **Opus é recusado** pelo motor.

## 1. Entrevista (`grilling`, perguntas do projeto)
- **Missão:** o que ele confere ou produz, em uma frase.
- **Ferramentas:** o mínimo, com os nomes da doc oficial (`Read`, `Grep`, `Glob`, `Bash`, `Write`, `WebFetch`). Revisor que só lê não leva `Edit`.
- **Skills do projeto** que ele deve ler (campo `skills`): só funcionam se a skill existe em `.claude/skills/<nome>/` e não é só do dono.
- **Modelo:** sonnet, salvo pedido diferente. Pedir Opus: recuse e explique.

## 2. Gravar (um comando)
```bash
echo '{"description":"<quando usar>","model":"sonnet","tools":["Read","Grep","Glob"],"instructions":"<o que ele faz e como entrega o relatório>"}' | "${CLAUDE_PLUGIN_ROOT}/bin/fullchico" add agent <nome>
```
Rode o `add` como comando simples, sem `bash -c`, `eval` nem `$(…)`. O motor recusa ferramenta inexistente e `model: opus`, grava no mapa e gera `.claude/agents/<nome>.md`.

## Modelos prontos
- **`code-reviewer`** (só lê): confere o código alterado contra o `CLAUDE.md` e os `docs/agents/`; entrega achados com arquivo:linha, severidade e correção, ou diz que não há.
- **`validator`** (lê e roda): confere que cada hook do projeto roda (executa o comando à mão e anota o código de saída), que as regras `deny`/`ask` têm sintaxe válida, que cada agente tem `name`, `description` e `tools`, e roda o teste do projeto. Termina com tabela `item | resultado | evidência` e `STATUS: ok` ou `STATUS: findings`. Não edita arquivos.

## 3. Mostrar ao dono
O caminho `.claude/agents/<nome>.md`, o texto final e as ferramentas. Para chamá-lo no fim de cada pedido: `/fullchico:hooks`. O agente novo vale na hora; se o lançamento não o achar, abra uma sessão nova. Que ele revise bem só se prova rodando-o.
