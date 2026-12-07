---
name: radar
description: Fonte interna da busca de skills — lacunas por etapa e candidatos do catálogo dos marketplaces instalados. Não é a entrada do dono: quem busca skills para o projeto é `/fullchico:skills`, que usa o comando `fullchico radar --json` como uma das fontes (a outra é o skills.sh). Usada também pelo scan.
disable-model-invocation: true
---

# Radar

1. Rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" radar --json` na raiz do projeto. Ele traz as skills ativas no projeto (`project`: do projeto e dos plugins ligados, com `scope` e `path`), o catálogo dos marketplaces já instalados (`catalog`: plugin, descrição, `installed`, `out_of_belt`), os sinais do projeto (`signals`: stack e sinais como tela, api, banco), o que o scan aceitou (`scan`, se existir) e um `warning` quando a análise (`fullchico analyze`) falta ou está velha. Ele **não** lista skills que existem só na máquina sem estar ligadas; isso você não afirma.
2. Para cada etapa do ciclo — entrevista, spec, tickets, execução, revisão, entrega, fechamento — pergunte: algum sinal do projeto pede uma capacidade que nenhuma skill **ativa no projeto** cobre? Só isso é lacuna. Exemplo: o projeto tem tela e nenhuma skill ativa trata de interface na entrevista ou na revisão. Não invente lacuna para preencher lista; sem lacuna, diga que não há.
3. Para cada lacuna, escolha no máximo 2 candidatos, no **catálogo** (`installed: false`). Leia a descrição; se o plugin já estiver instalado, leia o `SKILL.md` pelo `path` antes de recomendar. Descarte:
   - o que já está ativo no projeto;
   - o que está marcado `out_of_belt`;
   - o que conflita com o ciclo do Matt (outro processo de planejar, executar ou revisar o mesmo trabalho).
4. Apresente ao dono uma lista curta, a recomendação primeiro. Cada item: lacuna e etapa que ela atinge; skill e plugin; a descrição em uma linha; onde analisar (`<plugin>@<marketplace>`); por que fortalece aquela etapa.
5. A concordância do dono é o aceite. Registre só a lista aceita na resposta; **não instale** — a instalação é o passo de aplicar a curadoria da análise.
