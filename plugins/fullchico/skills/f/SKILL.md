---
name: f
description: Ajusta o próprio plugin quando uma skill estiver ruim (acha a skill, propõe a menor mudança e edita o texto no repositório, com a sua permissão) e sobe o que as skills têm na máquina para o repositório público (/fullchico:f push <branch>, ou push main para mesclar direto). Só o dono invoca.
argument-hint: "[o que a skill fez de errado] | push <branch> | push main"
disable-model-invocation: true
---

# Ajustar e subir as skills do plugin

Pedido do dono: `$ARGUMENTS`

- Começa com `push`: faça **Subir** (no fim deste arquivo).
- Senão: o que o dono viu de ruim; faça **Ajustar** (a partir daqui).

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
`git -C <repositório> add` só dos arquivos mudados e `commit` com uma linha que diz o que a skill passa a fazer. **Não faça push** por conta própria: subir é o `/fullchico:f push`, abaixo. O novo texto vale na próxima sessão (a skill recarrega sozinha, mas a conversa aberta pode ter a antiga).

## Subir: `/fullchico:f push <branch>` ou `push main`
Sobe o que as skills têm **nesta máquina** para o repositório público, pela exportação limpa (sem notas internas, com a conferência de termos privados).
- `push <branch>`: exporta, dá push na branch e **abre o PR se ainda não houver um aberto com esse nome**; se já houver, a branch só é atualizada. O argumento é o nome da branch.
- `push main`: o mesmo, numa branch temporária, e **mescla direto na main** (merge commit).
- Sem nome: pergunte ao dono qual branch, ou se é `main`.

**Antes:** `git -C <repositório> status`; se há mudança sem commit nas skills, faça o commit do passo 6 primeiro (o exportador só leva o que está commitado). Mostre ao dono o que vai subir (`git log origin/main..HEAD` do repositório de trabalho, quando houver) e rode primeiro com `--dry-run`:
`bash "<repositório>/tools/f-push" <branch|main> --dry-run`
**Depois, com o "sim" do dono:** `bash "<repositório>/tools/f-push" <branch|main>`. O Claude Code pede a **autorização do dono** nesse comando (regra `ask`): é a trava que impede outra sessão de subir skill sozinha. Nunca contorne: não rode `git push`, `gh pr` nem `export-public` à mão, e não edite o `tools/f-push`. Se a autorização for negada, pare e diga.
Mostre o resultado: a URL do PR, ou "mesclado na main". Não suba versão nem crie tag: isso é decisão à parte do dono.
