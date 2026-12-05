---
name: scan
description: Scan de melhorias (camada 4), depois da análise e do fluxo — CLAUDE.md, permissões, domínio (glossário/ADR), arquitetura opcional, demandas de código e sugestões de skills do radar — numa entrevista no formato do Matt. Use quando o dono pedir o scan.
disable-model-invocation: true
---

# Scan

1. Rode `"${CLAUDE_PLUGIN_ROOT}/bin/mattloop" scan --json`. Se ele pedir a análise, rode `"${CLAUDE_PLUGIN_ROOT}/bin/mattloop" analyze` e repita. A pauta vem em ordem: `claude`, `domain`, `architecture` (opcional), `demand`. Se ele mandar rodar o fluxo primeiro (processo concorrente sem `flow.json`), pare e peça ao dono para rodar `/fc:flow` antes (só o dono dispara essa skill).
2. Conduza **uma** entrevista no formato do `grilling` do Matt: rodadas numeradas, cada pergunta com a sua recomendação, redigida para que "sim" aceite a recomendação. Cada pergunta cita a evidência da pauta. Junte na mesma rodada tudo o que não depende de resposta anterior.
3. Itens com `skill` são das skills do Matt que só o usuário dispara: não chame pela ferramenta Skill; leia o `SKILL.md` delas (o caminho vem do gancho ou de `mattloop status`; ou procure em `skills/*/<skill>/SKILL.md` do plugin `mattpocock-skills`) e siga o método como está, dentro desta mesma entrevista:
   - `domain` → `grill-with-docs` (que chama `grilling` e `domain-modeling`);
   - `architecture` → `improve-codebase-architecture`, **só se o dono disser sim** à pergunta final "quer olhar a arquitetura agora?"; use os ciclos e os centrais da pauta como ponto de partida.
4. Itens `claude`: proponha a mudança exata (o trecho a acrescentar ou corrigir no `CLAUDE.md`, no `AGENTS.md` ou em `permissions.allow`). Depois do "sim", aplique só aquilo — acrescentar e corrigir, nunca reescrever o arquivo nem apagar o que o time escreveu.
5. **Skills (radar)**: na mesma entrevista, siga a skill `radar` para as lacunas por etapa e inclua as sugestões como perguntas.
6. Itens `demand` são código: **não corrija**. Liste-os como demandas sugeridas; o dono escolhe depois quais viram demanda pelo ciclo.
7. No fim, grave o resultado: passe para `"${CLAUDE_PLUGIN_ROOT}/bin/mattloop" scan --save` (pelo stdin) um JSON `{"decisions": [{"id": "<id da pauta>", "answer": "yes|no|<text>", "applied": ["<arquivos alterados>"]}], "demands": [{"title": "...", "evidence": "..."}], "skills": [{"plugin": "<nome>@<marketplace>", "gap": "<etapa e motivo>", "answer": "yes|no"}]}` (as skills sugeridas do radar, com a resposta do dono; marketplace desconhecido ou `plugin` sem `@` dá saída 2; a instalação é de outra camada). O `--save` valida os ids contra a pauta que o `--json` mostrou, então não rode `--json` de novo depois de aplicar. Registre **toda** decisão da pauta, inclusive as aplicadas sem arquivo novo (`applied` vazio) e as recusadas; o que não estiver no `--save` some do registro. Mostre ao dono o que foi aplicado (arquivo por arquivo) e as demandas sugeridas.
