---
name: fullchico
description: Instala e configura o harness do projeto por linguagem natural. Sem argumento, faz o doctor (analisa, acerta o setup e confere a saúde, para projeto novo ou existente). Com um pedido ("quero barrar o .env", "conecte o Figma", "um agente que revise"), escolhe a skill certa pelo mapa. Só o dono invoca.
argument-hint: "[pedido em linguagem natural]"
disable-model-invocation: true
allowed-tools: Bash(DISABLE_TELEMETRY=1 npx -y skills@latest add mattpocock/skills *), Bash(DISABLE_TELEMETRY=1 npx -y skills@latest add https://github.com/vercel-labs/skills *), Bash(*/bin/fullchico* add *), Bash(*/bin/fullchico* remove *)
---

# FullChico: harness por linguagem natural

Pedido do dono: `$ARGUMENTS`

- Vazio: faça o **doctor** (abaixo).
- Com texto: faça o **Roteamento** (abaixo).

**Entrevista (vale para tudo aqui):** a entrevista é a skill `grilling` do Matt (ferramenta Skill). Monte as perguntas **a partir do projeto** (análise), não genéricas. Cada rodada vai pela `AskUserQuestion` (até 4 perguntas, 2 a 4 opções, a recomendada primeiro com "(Recomendado)"); sem a ferramenta (`-p`), texto. Grave só o que o dono aceitou.

## Mapa de skills (todas só do dono)
| Pedido do dono | Skill | Grava em |
|---|---|---|
| iniciar o projeto, "o projeto saiu dos trilhos", conferir a saúde do harness | `doctor` | tudo abaixo, com o seu sim |
| avisar, obrigar ou rodar algo num evento ("lembre a entrevista", "rode o teste ao editar", "não termine sem revisão") | `hooks` | `.claude/settings.json` |
| barrar, perguntar ou liberar ("proteja o .env", "pergunte antes do push") | `guardrails` | `.claude/settings.json` |
| um agente ("revise X", "valide Y") | `agents` | `.claude/agents/` |
| integrar uma ferramenta ("conecte Figma/Linear/banco") | `mcp` | `.mcp.json` |
| buscar, instalar ou criar skills | `skills` | `.claude/skills/` e `.agents/skills/` |
| "o que falta no projeto?", sugestões, sem gravar | `analyze` | nada (relatório) |
| "essa skill do plugin está ruim", ajustar o próprio plugin | `f` | o texto da skill, no repositório do plugin (pede a permissão do dono) |

## Roteamento
1. Ache o pedido na tabela. Se mais de uma linha serve, pergunte ao dono qual. Se nenhuma serve, diga isso e não grave nada.
2. Leia `${CLAUDE_PLUGIN_ROOT}/skills/<skill>/SKILL.md` e siga-o com o pedido do dono. Não grave pelo contexto: toda peça sai pelo comando `fullchico add` (ou `remove`) daquela skill.

## Doctor (sem texto)
Leia `${CLAUDE_PLUGIN_ROOT}/skills/doctor/SKILL.md` e siga-o inteiro: mínimo forçado do acervo (Matt: `grilling`, `domain-modeling`, `grill-with-docs`; mais `find-skills`, globais por `npx skills`), análise como projeto existente, saúde das peças, comparação do acervo com as fontes, recomendações em duas etapas (processo e economia, com o ponytail opcional), correção com o sim do dono e fechamento. Projeto novo ou existente é o mesmo caminho.
