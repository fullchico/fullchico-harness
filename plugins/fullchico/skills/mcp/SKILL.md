---
name: mcp
description: Conecta servidores MCP ao projeto (.mcp.json) a partir de um pedido em linguagem natural — Figma, Linear, banco, qualquer integração. Só o dono invoca (/fullchico:mcp ou /fullchico <pedido>).
argument-hint: "[a integração que você quer]"
disable-model-invocation: true
allowed-tools: Bash(*/bin/fullchico* add *), Bash(*/bin/fullchico* remove *)
---

# MCP do projeto

Pedido do dono: `$ARGUMENTS`

Um servidor MCP dá ferramentas externas ao Claude.

## 1. Entrevista (`grilling`, perguntas do projeto)
- **Servidor:** qual e para quê. Confira a doc do servidor para o comando ou a URL corretos; não invente.
- **Transporte:** processo local (`command` + `args`) ou remoto (`type` `http`/`sse` + `url`).
- **Segredos:** token, chave e URL privada entram **só** como `${VAR}`; nunca o valor. Diga ao dono quais variáveis ele define no ambiente dele; você não as pede nem as grava.

## 2. Gravar (um comando)
```bash
echo '{"command":"npx","args":["-y","<pacote>"]}' | "${CLAUDE_PLUGIN_ROOT}/bin/fullchico" add mcp <nome>
```
Remoto: `{"type":"http","url":"https://<host>/mcp"}`. Rode o `add` como comando simples. O motor grava no mapa e em `.mcp.json`, e recusa segredo literal.

## 3. Mostrar ao dono
O trecho que ficou em `.mcp.json` e as variáveis `${VAR}` que ele precisa definir.

## Limites
- Servidor de projeto pede a **aprovação do dono** na primeira sessão; o harness não a dá por ele. Abra uma sessão nova e aprove.
- Que a conexão funciona só se prova numa sessão real (`/mcp`); gravar o arquivo não prova isso. Autenticação (OAuth) é do dono, pelo `/mcp`.
