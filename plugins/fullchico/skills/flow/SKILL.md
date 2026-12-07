---
name: flow
description: Instala o coração do FullChico Harness no projeto — o fluxo do Matt — depois da análise. Confirma com o dono o processo concorrente que a análise achou, remove-o item por item e roda o setup do Matt. Use quando o dono pedir o fluxo ou quando a análise apontar processo concorrente ou setup do Matt pendente.
disable-model-invocation: true
---

# Fluxo (preparação do projeto existente)

**Regra da entrevista (vale para toda rodada desta skill):** cada rodada de perguntas vai pela ferramenta `AskUserQuestion` — não escreva as perguntas em texto. Até 4 perguntas por chamada, 2 a 4 opções cada, a recomendada em primeiro com "(Recomendado)" no rótulo. Só pergunta aberta (sem opções possíveis) fica em texto. O `grilling` decide o que perguntar; a `AskUserQuestion` é como perguntar. Sem a ferramenta (sessão `-p`), texto.

1. Rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" flow --json`. Se ele pedir a análise, rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" analyze` e repita.
2. **Chame a skill `grilling` do Matt** (ferramenta Skill, `mattpocock-skills:grilling` — é o que o `grill-me` faz por baixo) e conduza a entrevista por ela: a pauta abaixo é a árvore de decisões; rodadas numeradas, recomendação em cada pergunta, "sim" aceita. Cada pergunta cita os caminhos e trechos da pauta — são sinais, não conclusões: confirme no próprio arquivo antes de recomendar.
3. **Primeiro confirme o processo**: "os sinais X, Y, Z são um processo que faz o trabalho do ciclo do Matt?". Pergunte à parte cada sinal ambíguo (ex.: uma pasta de planos que pode ser do dono e não do processo).
4. **Remoção, item por item, só com o "sim"** — o fluxo do Matt substitui o processo concorrente. **Limite**: esta etapa só **apaga** — arquivos inteiros do processo, a seção dele num documento, ou um bloco/função inteiro e isolado que só serve a ele (ex.: a função de checagem dentro de um gancho, com a chamada a ela). Qualquer outra mudança em script, teste ou código (reescrever lógica, renomear em massa) **não** é feita aqui: vira demanda em `demands`, para rodar pelo ciclo.
   - `instructions`: proponha o trecho exato a tirar ou trocar no `CLAUDE.md`/`AGENTS.md` — **só a seção do processo** (troque pela referência ao ciclo do Matt); não troque vocabulário do time no resto do arquivo; nunca reescreva o arquivo inteiro;
   - `commands`: as skills/comandos do processo (liste os caminhos; links e cópias juntos);
   - `hooks`: o gancho que exige o processo e o script dele — avise que a garantia equivalente volta no `/fullchico:registry`;
   - `ci`: o passo do workflow que valida o processo;
   - `artifacts`: **não apague**; os concluídos ficam como histórico. Para os em andamento, pergunte se viram demanda do Matt (vão para `demands`).
5. **Setup do Matt**: o `setup-matt-pocock-skills` só o usuário dispara — leia o `SKILL.md` dele (no plugin `mattpocock-skills`) e siga o método dentro desta entrevista. O tracker é o local em `docs/specs/NNN-slug/` (versionado; `spec.md` e `issues/NN-<slug>.md`, com `Status:` no topo): grave o `docs/agents/issue-tracker.md` apontando-o, com o "sim" do dono, escrevendo nele a linha estrutural do modelo do Matt, `- One feature per directory: `docs/specs/<feature-slug>/`` (o gancho lê essa linha, não texto solto: citar `docs/specs` em outro lugar do arquivo não vale) e estas regras do contrato:
   - cada demanda é uma pasta `docs/specs/NNN-slug/` com NNN de 3 dígitos; **a próxima é o maior NNN existente + 1**; só é demanda a pasta que tem `spec.md`; dois diretórios com o mesmo NNN é erro (o doctor acusa e a branch que chegou por último renumera);
   - a demanda nasce local e **vai ao GitHub só pelo PR** (spec e tickets na mesma branch da entrega): sem espelho em GitHub Issues, uma fonte de verdade.
   Outro lugar (`.scratch/`, GitHub/GitLab) o gancho não acompanha: o doctor acusa e o gancho falha fechado pedindo `/fullchico:flow`. Nunca o do processo removido.
6. Aplique só o que o dono aprovou; não commite à mão: o `flow --save` commita os arquivos desta preparação (`CLAUDE.md`, `AGENTS.md`, `docs/agents/`, …) e mais nada do que estiver no índice. No fim, grave com `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" flow --save` (stdin) `{"decisions": [{"id": "<id da pauta>", "answer": "yes|no|<text>", "applied": ["<arquivos criados/alterados>"], "removed": ["<arquivos removidos>"]}], "demands": [{"title": "...", "evidence": "..."}]}` — **toda** decisão da pauta, inclusive as recusadas. Mostre ao dono, arquivo por arquivo, o que mudou e o que foi removido.
