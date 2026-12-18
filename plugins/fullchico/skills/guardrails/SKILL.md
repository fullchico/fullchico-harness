---
name: guardrails
description: Cria guardrails do projeto (regras de permissão deny/ask/allow em .claude/settings.json) a partir de um pedido em linguagem natural — proteger o .env, barrar rm -rf, perguntar antes do push. Só o dono invoca (/fullchico:guardrails ou /fullchico <pedido>).
argument-hint: "[o que barrar, perguntar ou liberar]"
disable-model-invocation: true
allowed-tools: Bash(*/bin/fullchico* add *), Bash(*/bin/fullchico* remove *)
---

# Guardrails do projeto

Pedido do dono: `$ARGUMENTS`

Um guardrail é uma regra de permissão do Claude Code na sintaxe oficial: `deny` (nunca), `ask` (pergunta ao dono) ou `allow` (libera). Recomende `deny` para segredo e `ask` para ação irreversível.

## 1. Entrevista (`grilling`, perguntas do projeto)
O que proteger (arquivo, comando, ferramenta, domínio), qual lista e a regra exata. Sugira pelo que a análise achou: `.env`, `secrets/`, chaves, e comandos perigosos da stack. Sintaxe: `Read(./.env)`, `Read(./secrets/**)`, `Bash(rm -rf*)`, `Bash(git push*)`. Em dúvida, code.claude.com/docs/en/permissions.

## 2. Gravar (um comando por regra)
```bash
"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" add guardrail deny 'Read(./.env)'
```
Listas: `deny`, `ask`, `allow`. O motor grava no mapa e em `.claude/settings.json`, sem duplicar.

## 3. Diga ao dono, em regra de segredo ou arquivo
**O limite do Bash:** `Read`/`Edit` em `deny` valem para as ferramentas de arquivo e, no Bash, só para comandos que o Claude Code reconhece (`cat`, `head`, `sed`, redirecionamentos). Um `grep -r` ou um script Node que abre o arquivo ainda o lê. O que fecha o Bash é o **sandbox nativo** (`/sandbox`): ligá-lo é decisão e ação do dono; você não o liga.

## 4. Mostrar ao dono
As regras por lista, como ficaram em `.claude/settings.json`, e o limite acima. A regra vale numa **sessão nova**. `allow` amplo reduz a proteção: confirme cada uma. Guardrail não é cofre: segredo já lido ou commitado precisa ser trocado.

**Espelho no Codex (automático).** O mesmo `add` já grava o equivalente em `.codex/`, e o motor diz linha a linha o que espelhou e o que não tem equivalente (não esconda esse relato do dono):
- `deny` de `Read`/`Edit`/`Write` com caminho vira bloqueio de arquivo (`none`) no perfil `fullchico` de `.codex/config.toml`, só na raiz do projeto como no Claude. `ask`/`allow` de arquivo não existem no Codex.
- `Bash(prefixo*)` vira `prefix_rule` em `.codex/rules/fullchico.rules` (`deny`→`forbidden`, `ask`→`prompt`, `allow`→`allow`). `allow` de comando exato não é espelhado (viraria prefixo, mais largo).
- Diga ao dono que o Codex só lê o `config.toml` do projeto se **confiar no projeto**, e que um `default_permissions` do time no mesmo arquivo faz o motor recusar o espelho de arquivo.
