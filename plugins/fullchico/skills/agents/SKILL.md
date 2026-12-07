---
name: agents
description: Agentes do projeto do FullChico (.claude/agents). Use quando o dono pedir um agente ("crie um agente que revise X", "um agente de qualidade/segurança/design"), ou quando um gate do loop precisar de um agente que ainda não existe.
---

# Agentes do projeto

Um agente é um subagente nativo em `.claude/agents/<nome>.md`, definido no mapa e materializado pelo `apply`. Sonnet é o padrão; **Opus é recusado** pelo motor.

**Entrevista:** cada rodada vai pela `AskUserQuestion` (até 4 perguntas, 2 a 4 opções, a recomendada primeiro com "(Recomendado)"); aberta em texto; sem a ferramenta, texto. Conduza pela `mattpocock-skills:grilling` e pergunte só o que falta.

## 1. Ler o que existe
`"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" skills list` e o `agents` do `.claude/fullchico-map.json`. Critério de pronto: você sabe se o agente pedido já existe e quais skills do projeto ele pode ler.

## 2. Entrevista curta
- **Missão:** o que ele confere ou produz, em uma frase, e o que é "achado" para ele.
- **Skill do projeto:** ele precisa ler alguma? (ex.: a skill de padrão de código criada por `/fullchico:skills`). Se faltar, chame `/fullchico:skills` primeiro.
- **Ferramentas:** o mínimo, com os nomes da doc oficial do Claude Code (`Read`, `Grep`, `Glob`, `Bash`, `Write`, `WebFetch`...). Revisor que só lê não leva `Edit`. Agente de gate precisa de `Read` e `Write` em `tools`: ele lê o código e escreve a própria evidência (sem `Write` o passo nunca fecha).
- **Modelo:** sonnet é o padrão (sem `model` no mapa o motor gera `model: sonnet`), a menos que o dono peça outro; pedir Opus: recuse e explique.
- **É de gate?** Se vai ser ligado a um passo do loop, as `instructions` precisam do contrato abaixo.

## 3. Contrato do agente de gate
As `instructions` mandam o agente: (1) aplicar a skill do projeto, se houver: ponha o nome dela no campo `skills` do agente (o Claude Code injeta o conteúdo inteiro na partida do subagente; use o nome da pasta em `.claude/skills/`, texto ou lista); (2) revisar o código da branch de integração; (3) escrever `docs/specs/<demanda>/<id-do-passo>.md` com o relatório, uma linha `Commit: <sha da ponta da branch>` e uma linha exatamente `VERDICT: ok` ou `VERDICT: findings`. O motor já acrescenta ao texto gerado a pasta, o `Commit:` e o `VERDICT`. Só o próprio agente do passo pode escrever esse arquivo; a sessão principal não.

## 4. Gravar
Mostre o JSON ao dono e, no "sim", grave (o motor pede o prompt dele):
```bash
cat <<'EOF' | "${CLAUDE_PLUGIN_ROOT}/bin/fullchico" registry --save
{"decisions":[{"id":"agents.<nome>","answer":"yes","content":{"description":"<quando usar>","model":"sonnet","tools":["Read","Grep","Glob","Write"],"skills":["<skill-do-projeto>"],"instructions":"<texto>"}}]}
EOF
```
Escreva o mesmo objeto em `agents.<nome>` no `.claude/fullchico-map.json` (preserve o resto; nunca a chave `loop`) e rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" apply`. O motor recusa ferramenta inexistente e `model: opus`: corrija e regrave.

## 5. Mostrar ao dono
O caminho `.claude/agents/<nome>.md`, o texto final, as ferramentas e o resultado do `apply`. Para ligá-lo a uma etapa: `/fullchico:gates`.

## Limites
- O `apply` cria o arquivo; que o agente revise bem só se prova rodando-o numa demanda real.
- `tools` limita o que ele chama, não o que um `Bash` dele executa.

## Quando passa a valer

Na hora, na mesma sessão: o Claude Code observa `.claude/agents/`, `.claude/skills/` e o `.claude/settings.json` e recarrega sozinho (doc oficial: sub-agents, skills e settings). Se uma skill nova não aparecer, `/reload-skills`; se o lançamento do agente novo não o encontrar, abra uma sessão nova antes da demanda.

## Skill injetada no agente

O campo `skills` pré-carrega a skill no contexto do agente na partida, mas só se ela existir em `.claude/skills/<nome>/` e não tiver `disable-model-invocation: true` (as skills do Matt e as de preparação do fullchico têm). Senão o Claude Code a pula em silêncio; o `apply` avisa quando isso acontece. Nesse caso, mande o agente ler o `SKILL.md` pelo caminho nas `instructions`.
