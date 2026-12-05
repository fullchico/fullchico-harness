---
name: cycle
description: Conduz o ciclo do Matt Pocock do pedido à entrega provada pela spec. Use quando o dono trouxer uma demanda nova ou perguntar em que etapa o ciclo está.
---

# Ciclo

Siga a ordem do autor, uma etapa por vez: `grill-with-docs` → `to-spec` → `to-tickets` → `implement-spec` → `pr` → `retro`. As etapas do motor são `interview` → `tickets` → `execution` → `delivery` → `closing` → `done`.

- A entrevista (`grill-with-docs`) inclui os pontos de teste e a divisão em tickets. É a única etapa em que o dono é consultado.
- Depois que o dono confirmar a entrevista, nada mais pede o dono: siga até o `retro`.
- Uma skill do Matt conta como seguida quando o `SKILL.md` dela foi lido (Read ou `cat`) ou ela foi chamada pela ferramenta Skill, e o artefato dela existe no lugar e no formato: `to-spec` → `docs/specs/NNN-slug/spec.md`; `to-tickets` → `issues/NN-slug.md` com a linha `Status:`; `retro` → `retro.md`. Ler sem o artefato não avança. `grill-with-docs`, `to-spec`, `to-tickets`, `implement-spec` e `retro` não podem ser chamadas pelo modelo (só pelo dono, por comando): leia o `SKILL.md` e siga. O gancho barra a escrita de `spec.md` e dos tickets enquanto o texto de `to-spec` / `to-tickets` não tiver sido lido ou a skill chamada nesta sessão.
- A entrega é provada pela spec, sem `gh` nem rede (como o `implement-spec` do Matt: a spec inteira numa branch de integração, cada ticket fechado do jeito do tracker). Vale quando todos os tickets têm `Status:` de fechamento, existe a branch local de integração com `NNN-slug` no nome (`worktree-agent-*` não conta), ela tem commits próprios (à frente da base `origin/HEAD`/`main`/`master`, ou já fundida nela) que mudam código (não só `docs/`, `.claude/`, `CLAUDE.md`, `GLOSSARY.md`), e cada ticket fechado é citado por algum commit dela (o nome do arquivo sem `.md` na mensagem, ou o commit altera o arquivo do ticket). Se faltar algo, o gancho barra listando exatamente o que falta. Abrir PR é o caminho para o GitHub, não a prova; chamar a skill `pr` não basta. Demanda em fracasso e exposição em `docs/` (e-mail, caminho de máquina, segredo) também recusam a entrega.
- A sessão principal nunca escreve código, em nenhuma etapa: quem escreve são os implementadores do `implement-spec`, cada um no seu worktree, e quem junta é o merger (subagentes).
- Modelo dos subagentes: Sonnet (o padrão nativo do projeto). Não dispare subagente em Opus nem em outro modelo sem o dono pedir.
- O fechamento segue a ordem audit → retro → memória → dreams. Primeiro `ponytail:ponytail-audit` pela ferramenta Skill, se estiver instalada, e apresente os achados sem aplicar nenhum (o dono escolhe o que vira demanda). Depois rode a skill `retro` do Matt e grave o resultado do time em `docs/specs/NNN-slug/retro.md`, com o título `# Retro: NNN-slug` e as seções `## Resumo`, `## O que deu errado e por quê`, `## Mudanças propostas`, `## Decisões`, `## O que funcionou` (o motor confere); só caminhos relativos, sem dado pessoal nem de máquina (o guardrail barra); o que é pessoal vai para a memória local. Depois a memória do projeto e, se o gatilho bater, os dreams.
- A etapa atual e o próximo passo vêm do gancho (`Ciclo Matt`); em dúvida, rode `"${CLAUDE_PLUGIN_ROOT}/bin/mattloop" status`.
