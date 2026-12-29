---
name: fullchico
description: Instala e configura o harness do projeto por linguagem natural. Sem argumento, mostra os comandos (para iniciar o projeto é `/fullchico:init`). Com um pedido ("quero barrar o .env", "conecte o Figma", "um agente que revise"), escolhe a skill certa pelo mapa. Só o dono invoca.
argument-hint: "[pedido em linguagem natural]"
disable-model-invocation: true
allowed-tools: Bash(DISABLE_TELEMETRY=1 npx -y skills@latest add mattpocock/skills *), Bash(DISABLE_TELEMETRY=1 npx -y skills@latest add https://github.com/vercel-labs/skills *), Bash(DISABLE_TELEMETRY=1 npx -y skills@latest add https://github.com/dietrichgebert/ponytail *), Bash(*/bin/fullchico* add *), Bash(*/bin/fullchico* remove *)
---

# FullChico: harness por linguagem natural

Pedido do dono: `$ARGUMENTS`

- Vazio: faça o **Menu** (abaixo).
- Com texto: faça o **Roteamento** (abaixo).

**Entrevista (vale para tudo aqui):** a entrevista é a skill `grilling` do Matt (ferramenta Skill). Monte as perguntas **a partir do projeto** (análise), não genéricas. Cada rodada vai pela `AskUserQuestion` (até 4 perguntas, 2 a 4 opções, a recomendada primeiro com "(Recomendado)"); sem a ferramenta (`-p`), texto. Grave só o que o dono aceitou.

## Mapa de skills (todas só do dono)
| Pedido do dono | Skill | Grava em |
|---|---|---|
| iniciar o projeto (novo ou existente) | `init` | tudo abaixo, com o seu sim |
| "o projeto saiu dos trilhos", conferir a saúde do harness | `doctor` | tudo abaixo, com o seu sim |
| avisar, obrigar ou rodar algo num evento ("lembre a entrevista", "rode o teste ao editar", "não termine sem revisão") | `hooks` | `.claude/settings.json` |
| barrar, perguntar ou liberar ("proteja o .env", "pergunte antes do push") | `guardrails` | `.claude/settings.json` |
| exigir prova antes de um passo ("não publique sem o teste passar", "não construa sem ler o guia", "não encerre sem olhar a captura") | `gates` | `.claude/settings.json` e `.claude/hooks/fullchico-gate.py` |
| um agente ("revise X", "valide Y") | `agents` | `.claude/agents/` |
| integrar uma ferramenta ("conecte Figma/Linear/banco") | `mcp` | `.mcp.json` |
| buscar, instalar ou criar skills | `skills` | `.claude/skills/` e `.agents/skills/` |
| levar o harness para o Codex ("porte para o Codex", "o que não tem equivalente") | `codex` | `.codex/` e `AGENTS.md` (hooks e guardrails pelo motor) |
| "porte para o Codex" | `codex` | `.codex/`, `.agents/skills/` e `AGENTS.md` |
| "o que falta no projeto?", sugestões, sem gravar | `analyze` | nada (relatório) |
| "essa skill do plugin está ruim", ajustar o próprio plugin | `f` | o texto da skill, no repositório do plugin (pede a permissão do dono) |

## Roteamento
1. Ache o pedido na tabela. Se mais de uma linha serve, pergunte ao dono qual. Se nenhuma serve, diga isso e não grave nada.
2. Leia `${CLAUDE_PLUGIN_ROOT}/skills/<skill>/SKILL.md` e siga-o com o pedido do dono. Não grave pelo contexto: toda peça sai pelo comando `fullchico add` (ou `remove`) daquela skill.

## Menu (sem texto)
Não grave nada. Diga ao dono, em uma linha cada: `/fullchico:init` inicia o projeto (novo ou existente), `/fullchico:doctor` confere a saúde e reanalisa quando o projeto sai dos trilhos, `/fullchico <pedido>` cria uma peça (hook, guardrail, gate, agente, MCP, skill), `/fullchico:codex` porta o harness para o Codex, `/fullchico:analyze` só sugere e `/fullchico:f` ajusta o próprio plugin. Pergunte o que ele quer fazer.
