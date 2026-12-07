---
name: caffeine
description: Mantém o Mac acordado por um período (ex.: 3h) para o dono operar por controle remoto, ou desliga/mostra a cafeína. Use quando o dono pedir para manter o computador acordado, ligar a cafeína, "não deixar dormir", desligar a cafeína ou saber se ela está ligada.
---

# Cafeína

Rode a CLI com o período que o dono pediu e mostre a saída dela:

- ligar por um período: `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" awake <período>` — `3h`, `90m`, `2h30m` (de 1 s a 24 h); um período novo substitui o anterior;
- desligar: `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" awake off` — desliga a manual e a automática (a automática volta sozinha se o Claude voltar a trabalhar);
- ver o estado: `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" awake status`.

Sem período no pedido, pergunte qual (ofereça 1h, 3h e 8h; 3h recomendado). Diga ao dono o limite: impede o sono por inatividade e na tomada, mas a tampa fechada ainda faz o Mac dormir; fora do Mac não existe.

Enquanto o Claude trabalha, a cafeína automática já mantém o Mac acordado (15 min renovados pelos ganchos; parou, expira). Num projeto, ela deixa de renovar com `env.FULLCHICO_AWAKE=off` em `.claude/settings.json`. A cafeína é da máquina, não do projeto: o período ligado num projeto vale para todos, e outro projeto trabalhando também mantém o Mac acordado.
