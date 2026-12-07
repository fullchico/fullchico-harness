---
name: mcp
description: Servidores MCP do projeto do FullChico (.mcp.json). Use quando o dono pedir uma integração por MCP ("conecte o Figma/Linear/banco ao projeto", "adicione o servidor MCP de X"), ou quando um agente ou gate precisar de uma ferramenta externa.
---

# MCP do projeto

Um servidor MCP dá ferramentas externas ao Claude. O harness grava `mcp.<nome>` no mapa e o `apply` o escreve em `.mcp.json`.

**Entrevista:** cada rodada vai pela `AskUserQuestion` (até 4 perguntas, 2 a 4 opções, a recomendada primeiro com "(Recomendado)"); aberta em texto; sem a ferramenta, texto. Conduza pela `mattpocock-skills:grilling` e pergunte só o que falta.

## 1. Entrevista curta
- **Servidor:** qual e para quê (que agente ou etapa vai usá-lo). Confira a doc do servidor para o comando ou a URL corretos; não invente.
- **Transporte:** processo local (`command` + `args`) ou remoto (`type` `http`/`sse` + `url`).
- **Segredos:** token, chave, URL privada entram **só** como `${VAR}`; nunca o valor. Diga ao dono quais variáveis ele define no ambiente dele; você não as pede nem as grava.

## 2. Gravar
Mostre o JSON ao dono e, no "sim" (o motor pede o prompt):
```bash
echo '{"decisions":[{"id":"mcp.<nome>","answer":"yes","content":{"command":"npx","args":["-y","<pacote>"]}}]}' | "${CLAUDE_PLUGIN_ROOT}/bin/fullchico" registry --save
```
Remoto: `"content":{"type":"http","url":"https://<host>/mcp"}`. Escreva o mesmo objeto em `mcp.<nome>` no `.claude/fullchico-map.json` (preserve o resto; nunca a chave `loop`) e rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" apply`. O motor recusa segredo literal.

## 3. Mostrar ao dono
O trecho que ficou em `.mcp.json`, as variáveis `${VAR}` que ele precisa definir e o resultado do `apply`. Para usar o servidor numa etapa: `/fullchico:agents` (o agente lista as ferramentas) e `/fullchico:gates`.

## Limites
- Servidor de projeto pede a **aprovação do dono** na primeira sessão do Claude Code; o harness não a dá por ele.
- Se a conexão funciona só se prova numa sessão real (`/mcp`, ou `fullchico doctor` para o estado); gravar o arquivo não prova isso.
- Autenticação (OAuth) é do dono, pelo `/mcp`.

## Quando passa a valer

A doc oficial não diz se um servidor novo no `.mcp.json` vale na sessão aberta: diga ao dono para abrir uma sessão nova e aprovar o servidor (o Claude Code pede aprovação de MCP de projeto no primeiro uso).
