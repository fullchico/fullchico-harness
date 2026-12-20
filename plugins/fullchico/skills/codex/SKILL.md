---
name: codex
description: Mapa de equivalência entre o harness do Claude Code e o do Codex (instruções, skills, hooks, guardrails, gates, agentes, MCP, config). Lê o projeto, mostra o mapa do que porta, do que perde e do que diverge, e só cria as adaptações que o dono aceitar. Só o dono invoca: no Claude Code informa o mapa (/fullchico:codex); no Codex cria as adaptações ($codex).
argument-hint: "[o que mapear: tudo, agentes, mcp, ...]"
disable-model-invocation: true
allowed-tools: Bash(*/bin/fullchico* apply*), Bash(*/bin/fullchico* doctor*), Bash(codex --version), Bash(codex mcp list*), Bash(codex execpolicy check *)
---

# Mapa Claude Code ↔ Codex

Pedido do dono: `$ARGUMENTS` (vazio = mapear tudo).

Esta skill é **conceito**, não receita de um projeto: o mesmo texto vale para qualquer projeto e roda nos dois agentes (formato padrão: `name` e `description` no frontmatter, o resto é instrução). O fluxo é **ler → informar o mapa → perguntar → adaptar só o aceito → provar**. Nunca grave antes do "sim"; nunca finja equivalência que não existe.

## Quem faz o quê
- **No Claude Code (onde o harness nasce): informa.** Faz os passos 1 a 3 e **não grava nada** além de, com o sim do dono, deixar esta skill onde o Codex a ache (`.agents/skills/codex/`, cópia de `${CLAUDE_PLUGIN_ROOT}/skills/codex`). Termina dizendo: "abra o Codex neste projeto e invoque `$codex`".
- **No Codex: cria.** Invocada lá (`$codex`), a skill refaz a leitura e o mapa a partir dos arquivos (não depende da conversa do Claude), pergunta e faz os passos 4 a 6. Quem cria é o Codex porque ele prova no próprio ambiente: confiança do projeto, `/hooks`, `codex mcp list`.
- Se o dono pedir ao Claude para criar ali mesmo, faça os passos 4 a 6 também, e diga que o Codex ainda precisa confiar no projeto e aprovar os hooks.
- Descubra em qual agente está: no Codex não há `${CLAUDE_PLUGIN_ROOT}` nem a ferramenta `AskUserQuestion`.

## 1. Ler (só leitura)
Veja o que o projeto tem **hoje** nos dois lados, citando a saída: `CLAUDE.md` / `AGENTS.md`; `.claude/settings.json` (hooks, permissions, model, env); `.claude/agents/`; `.mcp.json`; `.claude/skills/` e `.agents/skills/`; `.codex/` inteiro; `codex --version`.

## 2. Informar o mapa
Mostre ao dono **uma linha por peça achada**: peça | onde fica no Codex | situação (**já existe e confere**, **falta**, **diverge**: mostre as duas versões, **sem equivalente**). Base documentada do Codex (conferida em 2026-12-20; reconfira na dúvida):

| Conceito | Claude Code | Codex | O que se perde ou muda |
|---|---|---|---|
| Instruções | `CLAUDE.md` (aceita `@import`) | `AGENTS.md` (global → raiz → pasta; `AGENTS.override.md` substitui) | `CLAUDE.md` e `@import` não são documentados: traga o conteúdo para dentro |
| Skills | `.claude/skills/` | `.agents/skills/` (`name` e `description` bastam) | `allowed-tools` e `disable-model-invocation` não são documentados; "só o dono invoca" = `agents/openai.yaml` com `policy.allow_implicit_invocation: false` |
| Hooks | `settings.json` → `hooks` | `.codex/hooks.json` (evento → matcher → handler `command`) | `ask` em `PreToolUse` não é suportado (o hook falha); handlers `prompt` e `agent` são ignorados; o dono aprova cada hook em `/hooks` |
| Guardrails | `permissions.deny/ask/allow` | `.codex/rules/*.rules` (`prefix_rule`: `allow`, `prompt`, `forbidden`) e arquivo `none` em perfil de `config.toml` | sem globo (`Bash(npm run *)`): só prefixo; regras são experimentais |
| Gates | hooks que travam (`Stop`, `PreToolUse` deny, `exit 2`) | os mesmos `hooks.json` | `deny` e `exit 2` valem; `ask` não: cada gate com `ask` é **sem equivalente** |
| Agentes | `.claude/agents/<n>.md` (`tools`, `model`) | `.codex/agents/<n>.toml` (`name`, `description`, `developer_instructions`) | `tools` não existe; `sandbox_mode`, `approval_policy` e `mcp_servers` do agente não sobrescrevem os do pai; `model` só com um modelo do Codex dado pelo dono |
| MCP | `.mcp.json` | `[mcp_servers.<n>]` em `.codex/config.toml` | só em projeto confiável; segredo nunca no arquivo (`env_vars`, `bearer_token_env_var`) |
| Config | `model`, `env`, `permissions.allow` | `model`, `approval_policy`, `sandbox_mode` em `config.toml` | sem 1 a 1: decisão do dono |

Todo o `.codex/` só é lido se o dono **confiar no projeto** no Codex.

## 3. Perguntar
**No Claude:** termine o mapa dizendo o que o Codex vai criar (cada arquivo que nasce e o que se perde), pergunte se o dono quer deixar a skill no projeto para o Codex achar e encerre com o convite a invocar `$codex` no Codex. **No Codex:** termine o mapa pedindo a decisão: **"Crio estas adaptações?"**, listando cada uma (arquivo que nasce e o que se perde). Pelo Claude, use a skill `grilling` do Matt (`AskUserQuestion`, a recomendada primeiro); no Codex ou sem ferramenta de pergunta, texto numerado, cada pergunta com a resposta recomendada. O recomendado é portar o que tem equivalente e **não** inventar o que não tem. Pergunte à parte o que só o dono sabe: o modelo do Codex de cada agente, a política de aprovação/sandbox, o destino dos gates com `ask`, e qual lado vale quando há divergência.

## 4. Adaptar (só o aceito)
- **Hooks e guardrails:** se o projeto usa o motor fullchico (`.claude/fullchico-map.json`), rode `fullchico apply`: ele espelha e diz o que não espelhou. Sem o motor, escreva `.codex/hooks.json` e `.codex/rules/*.rules` à mão, segundo o mapa acima.
- **Agentes:** um `.codex/agents/<nome>.toml` por agente; `developer_instructions` recebe o corpo do `.md` (string de várias linhas `'''`). Não apague o original.
- **MCP:** bloco `# >>> codex-mcp` … `# <<< codex-mcp` em `.codex/config.toml`, sem repetir `[mcp_servers.<n>]` que já exista (se existir, mostre e pergunte).
- **Instruções e skills próprias:** `AGENTS.md` (conteúdo dos imports embutido, sem duplicar o que já está) e `.agents/skills/<nome>/` (link ou cópia); para "só o dono invoca", `agents/openai.yaml` com `policy.allow_implicit_invocation: false`.
- Se o sandbox do Codex barrar a escrita em `.codex/` (modo não interativo), prepare tudo em `codex-port/` com a mesma estrutura, prove o que der e entregue o comando de cópia: nunca diga "criado" para o que ficou só preparado.
- Não faça commit: o dono versiona.

## 5. Provar (com a saída)
Cada `.toml` abre (`python3 -c "import tomllib,sys;tomllib.load(open(sys.argv[1],'rb'))" <arquivo>`); `codex mcp list` mostra os servidores; `codex execpolicy check --pretty --rules <arquivo> -- <comando>` mostra a decisão de um comando proibido e de um liberado; `diff <(ls .claude/skills) <(ls .agents/skills)` não acusa skill faltando. O que não pôde rodar (projeto não confiável, sem o binário `codex`) é **"não provado"**, nunca "portado".

## 6. Fechar
Tabela final: **portada e provada** (com o comando) | **sem equivalente** (com a perda dita) | **com o dono**. Diga o que ele precisa fazer no Codex: **confiar no projeto** e **aprovar os hooks em `/hooks`**. Sem "pronto" enquanto houver linha "não provado".
