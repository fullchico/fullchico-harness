---
name: analyze
description: Analisa o projeto e sugere o que o harness poderia ter — hooks, guardrails, agentes, MCP e skills — sem gravar nada. Só o dono invoca (/fullchico:analyze ou /fullchico "o que falta no projeto?").
argument-hint: "[foco opcional]"
disable-model-invocation: true
---

# Análise do projeto

Foco pedido pelo dono (opcional): `$ARGUMENTS`

Só lê e sugere. Não grava nada.

## 1. Levantar
Rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" analyze` e `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" skills context --json`. Leia `CLAUDE.md`/`AGENTS.md`, o manifesto da stack (`package.json` ou equivalente), a pasta de testes e `.claude/settings.json`, `.claude/agents/`, `.mcp.json`, `.agents/skills/`.

## 2. Dizer o que entendeu (3 linhas)
Stack, como roda o teste e o lint, e o que já existe de hook, guardrail, agente, MCP e skill.

## 3. Sugerir, em tabela, só o que o projeto pede
| Peça | Sugestão | Por quê (sinal do projeto) | Skill para criar |
|---|---|---|---|
| guardrail | ... | ex.: existe `.env` | `/fullchico:guardrails` |
| hook | ... | ex.: há `npm test` | `/fullchico:hooks` |
| gate | ... | ex.: publica sem exigir o teste | `/fullchico:gates` |
| agente | ... | ex.: sem revisão | `/fullchico:agents` |
| MCP | ... | ex.: usa Figma | `/fullchico:mcp` |
| skill | ... | ex.: stack X sem skill | `/fullchico:skills` |

Cada linha cita o sinal que a motivou; sem sinal, não sugira. Sem lacuna, diga que não há.

## 3b. Acervo de skills (só sugere)
Compare as skills instaladas (`npx skills list`, `skills-lock.json`) com o que as fontes têm hoje (`DISABLE_TELEMETRY=1 npx -y skills@latest add <fonte> --list`): `mattpocock/skills` (processo), `vercel-labs/skills` (`find-skills`) e `DietrichGebert/ponytail` (economia, opcional). Aponte skill **removida ou obsoleta** (instalada, mas já fora da fonte), **nova** que serve ao projeto e **desatualizada**. Cada sugestão cita o sinal do projeto; para instalar, `/fullchico:doctor`.

## 4. Fechar
Pergunte quais o dono quer e mande rodar `/fullchico <pedido>` para cada uma.
