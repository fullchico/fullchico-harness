---
name: dreams
description: Consolida a memória do projeto (auto memory do Claude) - junta duplicados, troca o desatualizado, confere contra o código e enxuga o MEMORY.md. Use quando o fechamento do ciclo pedir o passo dreams (5 demandas fechadas ou índice acima de 70% do limite) ou quando o dono pedir para consolidar a memória.
---

# Dreams

Consolidação da memória do projeto. Não pergunta ao dono: aplica e deixa o resumo junto da retro. Quem **propõe** é um subagente; quem **grava** é a sessão principal.

1. **Cópia de segurança.** Rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" memory backup`. Ele imprime o caminho da cópia (ficam as 3 últimas). Sem cópia, não siga.
2. **Subagente que propõe.** Dispare um subagente (ferramenta Agent) que **só lê e propõe, não grava nada**. Dê a ele: o diretório da memória (o gancho do fechamento o cita; `fullchico memory backup` também), as retros das últimas demandas (`docs/specs/*/`) e o código do projeto. Ele deve conferir contra o código toda nota que afirme algo verificável (arquivo, função, comando, valor).
3. **A proposta** volta com quatro partes:
   - notas a **juntar** (quais, e o texto da nota resultante);
   - notas a **atualizar** (com o valor novo, conferido no código);
   - notas a **apagar** (desatualizadas, ou já ditas no `CLAUDE.md`, no glossário ou nos ADR);
   - o **`MEMORY.md` novo**: uma linha por nota, abaixo de 70% do limite (menos de 140 linhas e de 17.920 bytes; o limite carregado é 200 linhas ou 25 KB).
4. **Aplique** a proposta na sessão principal, nota por nota. Confira cada afirmação duvidosa antes de gravar; a proposta é sugestão, não ordem. Se algo der errado, a cópia do passo 1 restaura.
5. Rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" memory dream-done`: zera o contador de demandas fechadas e cumpre o passo `dreams` do fechamento.
6. Deixe o **resumo do que mudou** (juntadas, atualizadas, apagadas, tamanho novo do índice) junto da retro, na resposta final da demanda.
