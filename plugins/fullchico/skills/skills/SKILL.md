---
name: skills
description: Buscar, importar e criar skills do projeto — a entrada única do dono para skills. Use quando o dono pedir para buscar, procurar ou achar skills para o projeto ("quero buscar skills", "tem skill para X?"), importar uma skill (do skills.sh ou de um marketplace) ou criar uma skill do padrão do projeto ("crie uma skill do nosso padrão de Y"), ou quando um agente ou gate precisar de uma skill que o projeto ainda não tem.
---

# Skills do projeto

Três saídas: **importar** uma skill do skills.sh ou dos marketplaces, **criar** uma local, ou concluir que nada falta. Skill de terceiros é instrução que o Claude vai obedecer: o dono lê o `SKILL.md` dela antes do "sim".

**Entrevista:** cada rodada vai pela `AskUserQuestion` (até 4 perguntas, 2 a 4 opções, a recomendada primeiro com "(Recomendado)"); pergunta aberta fica em texto; sem a ferramenta (`-p`), texto. Conduza pela skill `mattpocock-skills:grilling` e pergunte só o que o projeto não responde sozinho.

## 1. Entender o projeto
Rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" skills context --json` (se `stack` vier vazio, rode antes `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" analyze` e repita) (stack, `signals`, `terms` do glossário, `decisions` dos ADRs, `modules` do grafo, `installed`) e `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" skills list`. Critério de pronto: você diz em uma frase o que o projeto é (domínio + stack + o que o dono quer garantir) e o que `installed` já cobre.

## 2. Buscar
Monte de 2 a 4 consultas pelo que o projeto **é** (ex.: "agenda veterinária Fastify SQLite", não só "Fastify"), usando `terms`, `decisions` e `modules`.
- skills.sh: chame a skill `find-skills` (instalada em `~/.agents/skills/find-skills/`) e rode `npx skills find <consulta>`.
- marketplaces: `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" radar --json` (`catalog`, onde `installed: false`).
Descarte o que já está em `installed` e o que concorre com o ciclo do Matt (outro processo de planejar, executar ou revisar).

## 3. Mostrar cada candidata (obrigatório)
Para cada candidata (no máximo 3), **leia o `SKILL.md` inteiro** (no skills.sh: abra o repositório da skill pelo link que o `find` mostra; no marketplace: o `path` do radar) e apresente ao dono: nome e fonte (`skills.sh:<dono/repo@skill>`), o que ela manda o Claude fazer, em passos, e o que ela toca (comandos, arquivos, rede). Sinalize qualquer instrução que saia do que ele pediu. Critério de pronto: nenhuma candidata chega ao "sim" sem o resumo do texto dela.

## 4. Importar ou criar
- **Importar** (só depois do "sim" do dono àquela skill): `npx skills add <dono/repo@skill> -a claude-code -y` (pela `find-skills`; sem `-g` instala no projeto, e `-a claude-code` põe em `.claude/skills/`). O nome no mapa (`skills.<nome>`) tem de ser igual à parte depois do `@`. Confira que `.claude/skills/<nome>/SKILL.md` existe e leia o que entrou.
- **Criar** (nada serviu e o dono quer): chame `mattpocock-skills:writing-for-agents` e escreva `.claude/skills/<nome>/SKILL.md`, em contexto de projeto (nomes do glossário, caminhos reais). Entrevista curta do que falta: qual regra, quando dispara, o que é "feito". Mostre o arquivo ao dono antes de gravar.

## 5. Registrar no mapa
Depois do "sim", grave pelo núcleo (o motor pede o prompt do dono; deixe-o aparecer):
```bash
cat <<'EOF' | "${CLAUDE_PLUGIN_ROOT}/bin/fullchico" registry --save
{"decisions":[{"id":"skills.<nome>","answer":"yes","content":{"source":"skills.sh:<dono/repo@skill>","description":"<uma linha>"}}]}
EOF
```
`source` é `"local"` para skill criada. Depois acrescente `skills.<nome>` com o mesmo objeto em `.claude/fullchico-map.json` (preservando o resto; nunca a chave `loop`) e rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" apply`. Para recusar uma candidata, grave `"answer":"no"`.

## 6. Mostrar ao dono
Skill por skill: nome, fonte, caminho em `.claude/skills/`, e o resultado de `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" skills list`. Se um agente ou gate vai usá-la, aponte para `/fullchico:agents` e `/fullchico:gates`.

## Limites
- Busca no skills.sh e `npx` precisam de rede e do Node; sem eles, diga e siga só com marketplaces ou com a criação.
- Ler o `SKILL.md` mostra o que a skill declara; scripts que ela traz podem fazer mais. Se há arquivos além do `SKILL.md`, liste-os ao dono.
- Importar não prova que a skill serve ao projeto; a prova é um agente ou demanda real usando-a.

## Quando passa a valer

Na hora, na mesma sessão: o Claude Code observa `.claude/agents/`, `.claude/skills/` e o `.claude/settings.json` e recarrega sozinho (doc oficial: sub-agents, skills e settings). Se uma skill nova não aparecer, `/reload-skills`; se o lançamento do agente novo não o encontrar, abra uma sessão nova antes da demanda.
