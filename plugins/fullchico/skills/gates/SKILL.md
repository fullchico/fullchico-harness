---
name: gates
description: Gates do loop do FullChico — ligar um agente ou skill a um passo da entrega ou do fechamento, bloqueando ou só sugerindo. Use quando o dono quiser uma garantia obrigatória em cada demanda ("toda entrega passa por revisão de X", "bloqueie se o agente achar problema") ou quiser remover um passo.
---

# Gates do loop

Um gate é um passo do loop: **quem roda** (agente ou skill) · **onde** (`spec`, `delivery` ou `closing`) · **efeito** (`block` ou `suggest`). Dependência: gate → agente → skill; se o agente ou a skill não existem, comece por `/fullchico:agents` ou `/fullchico:skills`.

**Entrevista:** cada rodada vai pela `AskUserQuestion` (até 4 perguntas, 2 a 4 opções, a recomendada primeiro com "(Recomendado)"); aberta em texto; sem a ferramenta, texto. Conduza pela `mattpocock-skills:grilling`.

## 1. Ler o estado
`"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" loop` (passos atuais), os `agents` e `skills` do mapa. Não proponha passo para o que o ciclo do Matt já garante (tdd, code-review).

## 2. Entrevista curta
- **Garantia:** o que tem de ser verdade a cada demanda? (qualidade de código, modularização, segurança, validação de interface...)
- **Quem roda:** agente ou skill. `block` só existe para agente (ele devolve `VERDICT`); skill é sempre `suggest`: roda obrigatoriamente, o achado não impede a entrega. Diga isso ao dono.
- **Onde:** `spec` (gate de início: julga a spec, depois dela e antes dos tickets), `delivery` (antes de a entrega ser dada como pronta) ou `closing` (no fechamento, com retro e memória).
- **Quando registrar:** só entre demandas. Com demanda aberta, `registry --save`, `apply` e `loop add/remove` recusam (o registro mudaria o processo no meio e commitaria na branch dela); diga ao dono e registre depois do fechamento.
- **Efeito:** `block` fecha só com `VERDICT: ok`; com `VERDICT: findings` o código volta para implementador e merger e o passo refaz. `suggest`: os achados viram demanda.
- **Id:** curto, em inglês, sem espaço (ex.: `quality`, `modularity`).

## 3. Gravar
Mostre ao dono o passo inteiro e, no "sim", o aceite primeiro (o motor pede o prompt):
```bash
cat <<'EOF' | "${CLAUDE_PLUGIN_ROOT}/bin/fullchico" registry --save
{"decisions":[{"id":"loop.<id>","answer":"yes","content":{"id":"<id>","stage":"delivery","run":{"agent":"<nome>"},"enforce":true,"on_findings":"block"}}]}
EOF
```
(`run` é `{"skill":"<nome>"}` e `on_findings` `"suggest"` para skill.) Depois, o passo:
```bash
"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" loop add <id> --stage spec|delivery|closing --agent <nome> --block
"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" loop add <id> --stage closing --skill <nome> --suggest
```
Remover: `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" loop remove <id>`. Ambos pedem o prompt do dono. **A chave `loop` do mapa nunca é escrita à mão**: o motor nega; só `loop add/remove`.

**Atenção:** o primeiro `loop add` cria o `loop` no mapa e o passo padrão `audit` deixa de valer. Se o dono quiser manter o audit, registre-o também (aceite `loop.audit` e `loop add audit --stage closing --skill ponytail-audit --suggest`). O agente de um gate precisa de `Read` e `Write` em `tools` (o `loop add` avisa quando falta `Write`).

## 4. Como o gate é cumprido
Em cada demanda, o agente do passo escreve `docs/specs/<demanda>/<id>.md` com o relatório, `Commit: <sha da ponta da branch>` e `VERDICT: ok|findings`; quem escreve é o próprio agente do passo (a sessão principal e outros subagentes são barrados). Código novo depois dele invalida a evidência: o passo refaz.

## 5. Mostrar ao dono
`fullchico loop` (a lista final), com cada passo: onde, quem, efeito. Diga o que acontece no `findings`.

## Limites
- O harness força que a etapa aconteça e que a evidência venha do agente certo; **não** garante que o agente enxergue tudo. O `VERDICT: ok` é a opinião dele.
- Nenhum arquivo local é à prova de um agente com terminal: a garantia é o prompt do dono. Escrita fora dele é desfeita pelo gancho seguinte, com aviso.
