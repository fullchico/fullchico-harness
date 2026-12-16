---
name: f
description: Ajusta o próprio plugin quando uma skill estiver ruim — acha a skill responsável, propõe a menor mudança e edita o texto no repositório do plugin, com a sua permissão na sessão. Só o dono invoca (/fullchico:f <o que está ruim>).
argument-hint: "[o que a skill fez de errado]"
disable-model-invocation: true
---

# Ajustar uma skill do plugin

O que o dono viu de ruim: `$ARGUMENTS`

Não existe modo dev. A skill é texto versionado no repositório do plugin: editá-la é editar o repositório, com commit. As pastas das skills têm regra `ask`: **cada edição pede a permissão do dono na sessão**; é a trava que impede outra sessão de mexer nelas. Nunca contorne essa trava (nada de `sed -i`, `echo >>` ou `cp` pelo terminal nesses caminhos): se a edição for negada, pare e diga.

## 1. Achar a fonte
O plugin instalado aponta para o repositório: `readlink -f "${CLAUDE_PLUGIN_ROOT}"` e `git -C "<esse caminho>" rev-parse --show-toplevel`. Se o caminho cai no cache de um marketplace (não é um repositório git editável), diga ao dono: a edição tem de ser feita no repositório do plugin, e pare.

## 2. Achar a skill culpada
Pelo que o dono descreveu e pelo mapa em `skills/fullchico/SKILL.md`. Leia o `SKILL.md` dela inteiro. Se o problema pode estar em mais de uma, diga qual você acha e por quê.

## 3. Entender o erro (`grilling`, só o que falta)
Qual foi o pedido, o que a skill fez, o que o dono esperava. Se o erro é de **comando** (a skill manda rodar algo que falha), rode o comando à mão e mostre a saída antes de propor.

## 4. Propor a menor mudança
Mostre ao dono o trecho atual e o novo, lado a lado, e **por que** ele corrige o que foi visto. Prefira trocar uma frase a reescrever uma seção. Não acrescente regra que o caso não pede. Se a regra vale para outras skills, diga quais.

## 5. Editar e provar
Só depois do "sim": edite com a ferramenta de edição (o prompt de permissão é a trava). Prove numa sessão nova ou numa pasta de teste com o mesmo pedido que falhou; se a mudança toca o motor Rust, rode `cargo test` em `motor/fullchico`. Mostre o antes e o depois.

## 6. Commitar
`git -C <repositório> add` só dos arquivos mudados e `commit` com uma linha que diz o que a skill passa a fazer. **Não faça push** sem o dono pedir. O novo texto vale na próxima sessão (a skill recarrega sozinha, mas a conversa aberta pode ter a antiga).
