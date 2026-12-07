---
name: cycle
description: Conduz o ciclo do Matt Pocock do pedido à entrega provada por arquivos. Use quando o dono trouxer uma demanda nova, quando o gancho Stop apontar "siga /fullchico:cycle" ou quando perguntarem em que etapa o ciclo está.
---

# Ciclo

**Regra da entrevista (vale para toda rodada desta skill):** cada rodada de perguntas vai pela ferramenta `AskUserQuestion` — não escreva as perguntas em texto. Até 4 perguntas por chamada, 2 a 4 opções cada, a recomendada em primeiro com "(Recomendado)" no rótulo. Só pergunta aberta (sem opções possíveis) fica em texto. O `grilling` decide o que perguntar; a `AskUserQuestion` é como perguntar. Sem a ferramenta (sessão `-p`), texto.

O motor decide a etapa **só por arquivos** (`docs/specs/NNN-slug/` e o Git) e o gancho `Stop` lista, de uma vez, tudo o que falta na etapa. Esta skill ensina como produzir cada coisa. A sessão principal só orquestra: **código e evidência vêm de subagentes** (Sonnet, o padrão do projeto; nunca Opus nem outro modelo sem o dono pedir), cada implementador no seu worktree.

Etapas, na ordem: `interview` → `tickets` → `delivery` → `closing` → `end`. A etapa é a primeira com faltas.

## Como usar as skills do Matt (regra única)
| Skills | Como |
|---|---|
| `grill-with-docs`, `to-spec`, `to-tickets`, `implement-spec`, `retro`, `setup-matt-pocock-skills` | só o humano pode chamá-las (`disable-model-invocation`): **leia o `SKILL.md` delas** (no plugin `mattpocock-skills`) e siga à risca |
| `grilling`, `tdd`, `pr`, `domain-modeling` | **chame pela ferramenta Skill** (`mattpocock-skills:<nome>`) |
| `code-review` | cada um dos dois revisores **lê o `SKILL.md`** e roda só o seu eixo (veja delivery): chamado pela ferramenta Skill dentro de um subagente, ele tentaria abrir dois sub-revisores, o que um subagente não pode |

Nunca reescreva o método de uma skill do Matt com palavras suas: use a skill (chamando ou lendo o `SKILL.md`, como a tabela manda). O `TESTS: pass`, o `VERDICT:` e o `Commit:` dos arquivos de evidência são regras do harness por cima do método, não parte dele.

## interview
Única etapa em que o dono é consultado: `grill-with-docs` do Matt, incluindo os pontos de teste e a divisão em tickets. Com o "ok" do dono, escreva `docs/specs/NNN-slug/spec.md` pela skill `to-spec`. Depois disso nada mais pede o dono. Código antes da spec é barrado.

## tickets
Antes dos tickets rodam os passos do loop com etapa `spec` (gate de início, regras em "Passos do loop"): eles julgam a spec, não código, e a etapa não sai de `tickets` enquanto falta a evidência deles. O motor nega ticket novo escrito antes dela (escreva os tickets pela ferramenta Write, nunca pelo terminal), e se a `spec.md` mudar depois do `ok` a evidência cai: rode o passo de novo. Com `block` e `VERDICT: findings`, a spec volta para ajuste pela `to-spec` e o passo refaz; se o achado pede uma decisão do dono, pergunte (é a continuação da entrevista).

Pela skill `to-tickets`: um arquivo `docs/specs/NNN-slug/issues/NN-slug.md` por ticket, cada um com a linha `Status:` (ex.: `Status: ready-for-agent`). A spec vem antes dos tickets.

No projeto novo, o primeiro ticket (a fundação) também leva: o executor de testes ignora `.claude/` (os worktrees dos implementadores ficam em `.claude/worktrees/` e as cópias dos testes seriam rodadas junto) e, se houver servidor, um teste de fumaça que o sobe de verdade numa porta temporária dentro da própria suíte (no modo auto o subagente pode não ter permissão para `npm start` + `curl` soltos).

## delivery (execução e entrega juntas)
Pelo `implement-spec` do Matt: implementadores em worktree (TDD), um merger junta tudo numa branch local de integração com `NNN-slug` no nome (`worktree-agent-*` não conta). O que o motor confere:
- cada ticket com `Status:` de fechamento (`resolved`, `done`, `closed` ou `wontfix`);
- a branch de integração tem commits próprios com código (não só `docs/`, `.claude/`, `CLAUDE.md`, `GLOSSARY.md`) e cada ticket é citado por algum commit dela (o nome do arquivo sem `.md` na mensagem);
- **Dois revisores, um por eixo do `code-review` do Matt**, lançados juntos em dois subagentes (um subagente não abre outro, então o método do Matt roda assim: cada revisor lê o `code-review/SKILL.md` dele, faz os passos 1 a 3 — ponto fixo, spec, fontes de padrão e a baseline de smells — e executa **só o brief do seu eixo** do passo 4):
  - `docs/specs/NNN-slug/review-standards.md`: o relatório sob `## Standards`, uma linha exatamente `VERDICT: ok` (ou `VERDICT: findings`) e `Commit: <sha>` da ponta da branch de integração;
  - `docs/specs/NNN-slug/review-spec.md`: o relatório sob `## Spec`, `VERDICT: ok|findings`, uma linha começando com `TESTS: pass` (este revisor roda a suíte de verdade e confere que cada critério da spec tem teste; falhas que já existiam na partida, diga quais) e `Commit: <sha>`.
  Com `findings` em qualquer um, o achado volta para implementador e merger, e os dois revisores refazem. O passo 5 do Matt é seu: mostre os dois relatórios ao dono lado a lado, sem misturar nem reordenar, e feche com a linha-resumo dele (total de achados e o pior de cada eixo). Código novo depois da revisão torna os dois arquivos antigos: refaça. A evidência é versionada: **commite `review-standards.md`, `review-spec.md`, os `<passo>.md` e o `retro.md` na branch de integração** — commit que só mexe em `docs/` não invalida o `Commit:`.

Passos do loop com etapa `delivery` também rodam aqui, depois da revisão (regras em "Passos do loop").

Nada de PR: abrir PR é o caminho para o GitHub, não a prova da entrega.

## closing
Na ordem: passos do loop, retro, memória, dreams.
- Passos do loop: rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" loop` (lista cada passo, a etapa, quem roda e o efeito). Para cada passo do `closing` (ver "Passos do loop" abaixo), um subagente roda o passo e escreve `docs/specs/NNN-slug/<id>.md` com o resultado e a linha `Commit: <sha>` da ponta da branch.
- `retro.md` pela skill `retro` do Matt: título `# Retro: NNN-slug` e as seções `## Resumo`, `## O que deu errado e por quê`, `## Mudanças propostas`, `## Decisões`, `## O que funcionou`. Só caminhos relativos, sem dado pessoal nem de máquina (o guardrail barra); o que é pessoal vai para a memória local.
- Memória do projeto: grave na memória nativa o que a demanda ensinou e não está no código (uma nota por fato, frontmatter `name`/`description`/`type`, uma linha no `MEMORY.md`), ou rode `fullchico memory none "<motivo>"`.
- Dreams, quando o gatilho bater (5 demandas fechadas ou índice acima de 70%): skill `fullchico:dreams`; o fim é `fullchico memory dream-done`. A ordem do fechamento é audit → retro → memória → dreams.
- Projeto novo (scan e registry adiados pelo setup): ao apresentar a retro, sugira ao dono rodar `/fullchico:scan` e `/fullchico:registry`, agora que há stack. Não trava; ele decide quando.

## Passos do loop (spec, delivery e closing)
Para cada passo do loop na etapa (`fullchico loop` lista id, etapa, `run` e efeito): se `run` é agente, lance-o pelo nome com a ferramenta Agent (`subagent_type` = o `run.agent` do passo), passando a demanda (`NNN-slug`), o id do passo e a ponta da branch de integração (na etapa `spec`, ainda sem branch: o commit atual); ele escreve `docs/specs/NNN-slug/<id>.md` (o motor só aceita a evidência do agente do passo). Passo de skill roda por um subagente que chama a skill.
- Com `block`: `VERDICT: findings` → os achados voltam para implementador(es) e merger. Código novo invalida a evidência de TODOS os passos e dos dois revisores: refaça-os todos sobre a nova ponta. Só fecha com `VERDICT: ok`.
- Com `suggest`: apresente os achados ao dono sem aplicar nenhum; ele escolhe o que vira demanda. O "sem aplicar" vale só para `suggest`.

## end
Nada falta; o `Stop` libera.

## Regras que o motor faz valer
- `review-standards.md`, `review-spec.md` e os `<id>.md` dos passos só são escritos por subagente: Write, Edit ou MultiEdit da sessão principal nesses arquivos é negado, e o terminal da sessão principal que os cria ou muda é desfeito pelo gancho.
- Três `Stop` seguidos com o mesmo conjunto de faltas marcam a demanda como fracasso: rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" cancel <demanda>` (a pasta fica como histórico) e recomece limpo numa demanda nova. Se o conjunto mudou, o contador zera.
- Uma demanda só de documentação não passa pela entrega (ela exige código).
- Em dúvida sobre a etapa, rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" status`.
