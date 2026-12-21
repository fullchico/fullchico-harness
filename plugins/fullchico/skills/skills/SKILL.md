---
name: skills
description: Busca, instala e cria skills do projeto a partir de um pedido em linguagem natural, pelo skills.sh (npx skills) — vale para Claude Code e Codex. Só o dono invoca (/fullchico:skills ou /fullchico <pedido>).
argument-hint: "[a skill que você procura]"
disable-model-invocation: true
allowed-tools: Bash(*/bin/fullchico* add *), Bash(*/bin/fullchico* remove *)
---

# Skills do projeto

Pedido do dono: `$ARGUMENTS`

Três saídas: **instalar** uma skill do skills.sh, **criar** uma local, ou concluir que nada falta. Skill de terceiros é instrução que o Claude vai obedecer: o dono lê o `SKILL.md` dela antes do "sim".

## 1. Entender o projeto
Rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" skills context --json` (se `stack` vier vazio, rode antes `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" analyze`) e veja `.agents/skills/` e `skills-lock.json`. Diga em uma frase o que o projeto é e o que já está instalado.

## 2. Buscar
Monte de 2 a 4 consultas pelo que o projeto **é** (ex.: "agenda veterinária Fastify SQLite", não só "Fastify") e rode `DISABLE_TELEMETRY=1 npx -y skills@latest find <consulta>`. Se a skill `find-skills` estiver instalada, use-a. Descarte o que já está instalado.

## 3. Mostrar cada candidata (obrigatório)
Para cada candidata (no máximo 3), **leia o `SKILL.md` inteiro** (abra o repositório pelo link do `find`) e apresente: nome e fonte (`dono/repo@skill`), o que ela manda o Claude fazer, em passos, e o que ela toca (comandos, arquivos, rede). Sinalize o que sair do que o dono pediu e liste arquivos além do `SKILL.md`. Prefira fontes oficiais e com muitos installs; cite as auditorias do skills.sh quando houver. Nenhuma candidata chega ao "sim" sem esse resumo.

## 4. Instalar ou criar
- **Instalar** (só depois do "sim" àquela skill): `DISABLE_TELEMETRY=1 npx -y skills@latest add <dono/repo> --skill <nome> -a claude-code -a codex -y`. Sem `-g` instala no projeto: grava em `.agents/skills/` (Codex), liga em `.claude/skills/` (Claude) e atualiza o `skills-lock.json`. Confira que `.claude/skills/<nome>/SKILL.md` existe.
- **Criar** (nada serviu e o dono quer): entrevista curta (qual regra, quando dispara, o que é "feito"), com nomes do glossário e caminhos reais do projeto. **Quem escreve:** se a skill `skill-creator` estiver disponível (ferramenta Skill; apareça na lista de skills da sessão), **chame-a** com o resultado da entrevista e deixe-a preparar o rascunho, testar e afinar a `description`; diga ao dono que a usou. Se **não estiver**, **peça ao dono para instalar**: `DISABLE_TELEMETRY=1 npx -y skills@latest add anthropics/skills --skill skill-creator -a claude-code -a codex -y` (fonte conferida no skills.sh; leia o `SKILL.md` dela antes, como em qualquer skill de terceiros) e só então chame-a. Se o dono recusar, ou no Codex sem ela, escreva você mesmo; se a skill do Matt `writing-for-agents` estiver instalada, use-a. Mostre o rascunho ao dono. Registre a skill pelo maker com o corpo em `instructions`. O motor gera os dois formatos e configura a invocação explícita em cada cliente.

## 5. Registrar
```bash
echo '{"source":"skills.sh:<dono/repo@skill>","description":"<uma linha>"}' | "${CLAUDE_PLUGIN_ROOT}/bin/fullchico" add skill <nome>
```
Para uma skill nova, passe `{"source":"local","description":"<uma linha>","instructions":"<corpo Markdown>"}` ao mesmo comando. Confira os dois `SKILL.md` gerados. Rode como comando simples.

## Limites
- `npx` precisa de Node 22.20 ou mais novo e de rede; sem eles, diga e siga só com a criação.
- Ler o `SKILL.md` mostra o que a skill declara; scripts que ela traz podem fazer mais.
- Plugin e `npx` juntos duplicam skills: use um só por agente.
- Instalar não prova que a skill serve ao projeto; a prova é usá-la.
