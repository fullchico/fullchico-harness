# FullChico Harness

Um template pessoal de harness para o Claude Code. Ele amarra o ciclo de trabalho do Matt Pocock com **hooks e guards
nativos**: o Matt entrevista e conduz a demanda, os hooks conferem **por arquivos** que cada etapa aconteceu, os guards
barram os atalhos, e a memória do projeto fica atualizada para o Claude não se perder. O que o motor confere e o que
fica só como orientação das skills está dito em [O que é imposto e o que é orientação](#o-que-é-imposto-e-o-que-é-orientação).

O harness vive neste repositório: você clona, compila e liga em cada projeto.

---

## As ferramentas

| Peça | Papel | Versão travada |
|---|---|---|
| `fullchico` (este repositório) | as amarrações: hooks que conferem as etapas por arquivos e guards que barram atalhos | — |
| [Matt Pocock skills](https://github.com/anthropics/claude-plugins-official) | entrevista, spec, tickets, implementação, review, retro | 1.3.1 |
| [ponytail](https://github.com/DietrichGebert/ponytail) | menor mudança completa, auditoria | 5.3.3 |
| [headroom](https://github.com/headroomlabs-ai/headroom) | compressão de contexto (plugin + programa) | 0.45.0 |
| rtk | comandos do terminal com menos tokens | 1.3.0 |
| graphify | grafo do código para pesquisar relações e impacto | 0.9.124 |

As versões aprovadas ficam em [`plugins/fullchico/core-versions.json`](plugins/fullchico/core-versions.json). O `doctor` fica vermelho
quando a versão instalada difere da travada. **Atualizar as ferramentas = mudar a versão ali, testar e seguir.**

Matt, ponytail e headroom ficam instalados **na máquina** (escopo `user`); rtk, graphify e headroom no `PATH`. O `fullchico` é
ligado **por projeto**.

## Instalar do zero, passo a passo

### Passo 1: pré-requisitos (uma vez por máquina)

| Programa | Para quê | Como conferir |
|---|---|---|
| [Claude Code](https://docs.claude.com/en/docs/claude-code) | onde o harness roda | `claude --version` |
| git | clonar e versionar | `git --version` |
| [Rust](https://rustup.rs) | compilar o motor | `cargo --version` |
| [Homebrew](https://brew.sh) | instalar o rtk | `brew --version` |
| [uv](https://docs.astral.sh/uv/) | instalar graphify e headroom | `uv --version` |

Sem Rust: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh` e abra um terminal novo.
Sem uv: `curl -LsSf https://astral.sh/uv/install.sh | sh`.

### Passo 2: o harness e as ferramentas (uma vez por máquina)

```bash
git clone https://github.com/fullchico/fullchico-harness.git ~/fullchico-harness
~/fullchico-harness/tools/install
```

O `tools/install` confere os pré-requisitos e para dizendo o que falta. Depois instala os plugins do Claude Code (Matt,
ponytail, headroom) no escopo da máquina e os programas nas versões travadas: rtk pelo brew, graphify e headroom pela
uv. Por fim, compila o motor e põe o `fullchico` em `~/.local/bin`. Pode rodar de novo: o que já está instalado fica.

<details>
<summary>O que o script roda, para fazer à mão</summary>

```bash
claude plugin marketplace add DietrichGebert/ponytail
claude plugin marketplace add headroomlabs-ai/headroom
claude plugin install mattpocock-skills@claude-plugins-official --scope user
claude plugin install ponytail@ponytail --scope user
claude plugin install headroom@headroom-marketplace --scope user
brew install rtk
uv tool install graphifyy==<versão>   # versões em plugins/fullchico/core-versions.json; o graphify só sai pelo PyPI (uv, pipx ou pip); não há fórmula no brew
uv tool install headroom-ai==<versão>
cd ~/fullchico-harness && tools/build-fullchico
mkdir -p ~/.local/bin && ln -sf "$PWD/plugins/fullchico/bin/fullchico" ~/.local/bin/fullchico
```
</details>

### Passo 3: ligar num projeto (em cada projeto, novo ou existente)

```bash
fullchico setup ~/www/meu-projeto      # projeto novo: a pasta é criada
# ou, num projeto que já existe:
cd ~/www/projeto-existente && fullchico setup .
```

O setup termina com `0 obrigatório(s) vermelho(s)` quando está tudo certo. Ele também desliga a telemetria do headroom no projeto (`HEADROOM_BEACON=off`).

### Passo 4: usar

```bash
cd ~/www/meu-projeto && claude
```

Na primeira abertura, o Claude Code pergunta se você confia na pasta e se libera o MCP `graphify` do projeto: confirme os dois.
Depois é só fazer o pedido em linguagem natural ("quero uma API para cadastrar gatos"): a entrevista começa sozinha.

### Atualizar

```bash
cd ~/fullchico-harness && git pull && tools/install
```

Todo projeto ligado lê este clone, então todos pegam a versão nova. Atualize entre demandas, nunca com uma aberta.

### Detalhes do setup

O `fullchico setup` é um assistente (`tools/setup <pasta>` faz o mesmo e recompila antes). A pasta pode ainda não existir (projeto do
zero): o setup cria a pasta e o repositório git, com um commit inicial vazio na `main`. Recusa, sem tocar em nada: a pasta pessoal (ali a configuração é a global do
Claude Code), pasta dentro de outro repositório e pasta com arquivos sem git (rode `git init` se ela é mesmo o projeto). Depois ele confere as ferramentas nas versões travadas,
liga o `fullchico` vivo no projeto (dev-sync), grava as regras do harness (install), liga as ferramentas no projeto, prepara o projeto novo e mostra o doctor, com um passo por vez na
tela. Ele pergunta antes de mexer no projeto; rodado sem terminal interativo (pelo Claude, num script), segue em texto
simples e não pergunta nada. Ferramenta fora da versão travada só avisa (com a correção) e segue; erro no dev-sync ou
no install para o assistente. O doctor no fim decide a saída (1 se algum obrigatório ficar vermelho).

O dev-sync registra um marketplace local `fullchico-local` que aponta para `plugins/fullchico` deste repositório: toda mudança aqui
vale no projeto na próxima sessão, sem publicar nada. Só precisa de Rust (`cargo`). Os passos também rodam soltos:
`tools/build-fullchico`, `tools/dev-sync <projeto>` e, no projeto, `fullchico install`.

## Usar num projeto

**Projeto novo (pasta vazia):** `fullchico setup .` já faz o setup do Matt (tracker em `docs/specs/`) e te pergunta
`CLAUDE.md` ou `AGENTS.md`. Abra o Claude Code e o **primeiro passo é o pedido** ("quero construir um sistema de clínica
para gatos"): a entrevista do Matt entende a ideia, modela o domínio e decide a stack, que vira o primeiro ticket.
`/fullchico:scan` e `/fullchico:registry` são sugeridos depois da 1ª entrega, sem travar.

**Projeto existente (já tem código):** depois do `fullchico setup .`, faça a **preparação do projeto**, uma vez, na
ordem. Antes dela o Claude não pergunta nada de produto nem escreve código (o guard barra).

| # | Preparação | Como | O que sai |
|---|---|---|---|
| 1 | Análise | `fullchico analyze` | relatório do projeto e processos concorrentes |
| 2 | Fluxo | `/fullchico:flow` | contrato do Matt em `docs/agents/` (tracker em `docs/specs/`) |
| 3 | Scan | `/fullchico:scan` | melhorias do projeto (CLAUDE.md, permissões, domínio) |
| 4 | Registro modular | `/fullchico:registry` | skills, agentes, gates, ganchos, guardrails e MCP do projeto em `.claude/fullchico-map.json` (aceite pelo seu prompt de permissão) |

Cada preparação termina num commit `chore(fullchico): preparação …` feito pelo motor. A memória é automática: a retro de
cada demanda atualiza a memória nativa do Claude.

Depois, peça a demanda em linguagem normal. O motor decide a etapa **só por arquivos** e o gancho `Stop` lista, de
uma vez, tudo o que falta:

| Etapa | Skill do Matt | Passou quando |
|---|---|---|
| `interview` | `grill-with-docs` (o único momento em que você responde) | existe `docs/specs/NNN-slug/spec.md` (o motor não confere que foi a `to-spec` que a escreveu) |
| `tickets` | `to-tickets` | um `issues/NN-slug.md` por ticket, cada um com `Status:`, depois da spec |
| `delivery` | `implement-spec` (implementadores em worktree, com `tdd`) + `code-review` em dois subagentes revisores, um por eixo | tickets com `Status:` de fechamento (`resolved`, `done`, `closed`, `wontfix`); branch local com `NNN-slug` no nome, com código e cada ticket citado num commit; `review-standards.md` (`## Standards`) e `review-spec.md` (`## Spec`, `TESTS: pass…`), cada um com `VERDICT: ok` e `Commit: <sha>` |
| `closing` | passos do loop (ex.: `ponytail-audit` → `audit.md`), `retro`, memória, `fullchico:dreams` | `<passo>.md` com `Commit:` (de agente, só o escrito pelo agente do passo); `retro.md` com as 5 seções; nota na memória (ou `fullchico memory none`); dreams a cada 5 demandas ou índice acima de 70% |
| `end` | — | nada falta; o `Stop` libera |

Os nomes das skills do Matt na coluna do meio são o método que o ciclo manda seguir; o motor confere o resultado nos arquivos, não o método.

Sem PR: o PR é só o caminho para o GitHub, não a prova da entrega. A evidência (`review-standards.md`, `review-spec.md`, `audit.md`…) é commitada
na branch de integração; commit só de `docs/` não a invalida, mas código novo depois dela invalida.

### Hooks e guards

| Peça | Quando | O que faz |
|---|---|---|
| `SessionStart` / `UserPromptSubmit` | início e cada pedido | injeta a etapa atual e o próximo passo |
| `SubagentStart` / `SubagentStop` | cada subagente | sabe quais subagentes estão rodando (o `Stop` não trava a espera por eles) |
| `PostToolUse` | depois de cada escrita | confere o que o terminal gravou e registra o uso do grafo |
| `Stop` | fim de cada resposta | bloqueia enquanto faltar algo da etapa, listando tudo de uma vez; 3 `Stop` seguidos com o mesmo conjunto de faltas marcam a demanda como **fracasso** |
| guard de código | `Write`/`Edit` e terminal | nada de código antes da spec; a sessão principal não escreve código (só subagente) |
| guard de evidência | `Write`/`Edit` e terminal | `review-standards.md`, `review-spec.md` e `<passo>.md` só por subagente; escrita pelo terminal da sessão principal é desfeita; o `<passo>.md` de um gate de agente só vale se escrito pelo próprio agente do passo (`agent_type`) e, com `block`, só fecha com `VERDICT: ok` |
| guard de exposição | escrita em `docs/` | barra caminho absoluto de máquina, e-mail ou chave |
| guard de fracasso | demanda em fracasso | barra código e `gh pr create/merge` até você rodar `fullchico cancel <demanda>` |
| guard do registro | `fullchico registry --save`, `apply`, `loop add\|remove` | toda materialização e todo gate passam pelo prompt do dono; a chave `loop` do mapa não se escreve à mão; a escrita fora do prompt no aceite e no `loop` é detectada e desfeita; nenhum arquivo local é à prova de um agente com terminal, a garantia é o seu prompt de permissão |
| guards fechados | todos os guards | sem o plugin do Matt instalado, os guards de código e de exposição barram e mandam rodar o `doctor`, em vez de ficar em silêncio |

Demanda em fracasso: `fullchico cancel <demanda>` solta as sessões dela (a pasta fica como histórico); recomece numa
demanda nova.

## Registro modular

O registro é o que torna o harness configurável sem deixar de ser modular por contrato. Um **núcleo** e seis submódulos:

- **núcleo:** o mapa `.claude/fullchico-map.json` (o que o dono decidiu, com ids `<submódulo>.<nome>`), o **aceite** (`fullchico registry --save`, só pelo seu prompt de permissão), o **aplicar** (`fullchico apply`: tudo o que tem aceite vigente vira artefato nativo, com commit) e a **conferência** (`fullchico doctor`: instalado, válido, ativo).
- **submódulos**, cada um com a sua skill de entrada: `/fullchico:skills` (buscar, importar e criar skills), `/fullchico:agents` (`.claude/agents/`, Sonnet por padrão, Opus é recusado), `/fullchico:gates` (passo obrigatório do loop: agente ou skill, em `spec`, `delivery` ou `closing`, `block` ou `suggest`), `/fullchico:hooks` (ganchos em `.claude/settings.json`), `/fullchico:guardrails` (regras `deny`/`ask`/`allow`) e `/fullchico:mcp` (`.mcp.json`, segredo só como `${VAR}`).
- **`/fullchico:registry`** é a entrevista geral: lê o projeto, pergunta o que ele precisa garantir a cada demanda e encaminha para as skills de submódulo, na ordem das dependências (gate depende de agente, que depende de skill).

O radar (`fullchico radar`) é fonte interna da busca de skills, junto com o skills.sh; não é uma entrada do dono.

**Só entre demandas:** com uma demanda aberta (com spec, já tocada pelo ciclo, não fechada nem cancelada; pasta antiga de projeto existente não conta), `registry --save`, `apply` e `loop add/remove` recusam e saem 1. O registro muda o processo, e no meio de uma demanda ele a mudaria e commitaria na branch dela.

**Etapas de gate:** `spec` (gate de início: julga a spec, depois dela e antes dos tickets), `delivery` (na entrega, depois dos dois revisores) e `closing` (no fechamento, junto com a retro e a memória).

**Garantia:** toda materialização e todo gate passam pelo prompt do dono. `registry --save`, `apply`, `loop add` e `loop remove` pedem o prompt; a chave `loop` do mapa não se escreve à mão; a escrita fora do prompt no aceite e no `loop` é detectada no gancho seguinte e desfeita. **Nenhum arquivo local é à prova de um agente com terminal**: o harness não impede a escrita, desfaz e avisa; a garantia real é o seu prompt de permissão. O gate de agente só aceita a evidência escrita pelo próprio agente do passo (`agent_type`) e, com `block`, só fecha com `VERDICT: ok`; esse `ok` é a opinião do agente, não prova de que ele viu tudo.

## O que é imposto e o que é orientação

**Imposto pelo motor** (hook ou guard confere por arquivo, Git ou payload do gancho):

- nenhum código antes da `spec.md`; a sessão principal não escreve código nem evidência (só subagente);
- exposição em `docs/`: caminho absoluto de máquina, e-mail ou chave são barrados;
- a ordem spec → tickets → entrega, decidida só por arquivos;
- entrega provada por arquivos: tickets com `Status:` de fechamento, branch `NNN-slug` com código citando cada ticket, e os dois revisores (`review-standards.md` e `review-spec.md`) com `VERDICT: ok` e `Commit:` atual;
- os gates do loop: `<id>.md` do agente certo, com `Commit:` atual e, em `block`, `VERDICT: ok`;
- o aceite e o `loop` só pelo prompt do dono;
- o gate de início (`spec`): ticket novo negado (pelas ferramentas de escrita) antes da evidência dele, e a evidência cai quando a `spec.md` muda;
- o registro só entre demandas: com demanda aberta, `registry --save`, `apply` e `loop add/remove` recusam;
- fracasso no 3º `Stop` seguido com o mesmo conjunto de faltas;
- guards fechados quando o plugin do Matt não está instalado.

**Orientação das skills, que o motor não confere:**

- que a spec foi escrita pela `to-spec` (o motor vê o arquivo, não quem o escreveu);
- que o `SKILL.md` do Matt foi lido e seguido à risca;
- que a entrevista usou o `grilling` e a `AskUserQuestion`;
- o conteúdo da retro além das cinco seções, e que a memória gravada seja boa (o motor vê que existe uma nota ou o `memory none`);
- que o revisor de fato rodou a suíte ou leu o código inteiro; o motor lê `TESTS: pass` e `VERDICT: ok` no arquivo;
- que a skill ou o agente de um gate seja bom para o projeto.

## Limites conhecidos

- O hook do rtk nunca foi provado reescrevendo um comando de verdade.
- As skills são prosa e não têm teste de conteúdo: o motor é testado, o texto que o Claude lê não.
- MCP novo no `.mcp.json` pode exigir sessão nova; a doc oficial não diz se vale na sessão aberta.
- `agent_type` foi observado em sessão real (clínica de gatos, demanda 002: a evidência dos agentes de gate foi aceita e não foi desfeita), mas sem registro neste repositório.
- O gate de início (`spec`) guarda a impressão da `spec.md` vista com cada versão da evidência: na primeira leitura depois da escrita. Uma mudança da spec entre a escrita da evidência e essa leitura não é vista, e qualquer mudança de bytes (até de fim de linha) derruba a evidência. Ticket criado pelo terminal (`cat > issues/x.md`) não passa pela trava: o terminal só é conferido para código. Mudar o `Status:` de um ticket que já existe segue livre.
- O `apply` não commita o script de um gancho, de propósito: script é código e não entra por fora da regra. A skill `hooks` manda um subagente escrever e commitar o script; o `apply` avisa e o `doctor` aponta o que ficou fora do Git.
- Gancho do projeto foi provado disparando nos implementadores de uma demanda real, numa sessão aberta depois do registro: o erro de tipo e o teste vermelho voltaram para o implementador. Se ele dispara na mesma sessão em que foi registrado não foi testado; na dúvida, abra uma sessão nova.
- Pedido em linguagem natural foi provado chamando a skill certa numa sessão nova (guardrail, agente e gate, gate de início). Antes de chamar `guardrails`, o Claude tentou `hooks`: a escolha do submódulo é do modelo, não do motor.
- As ferramentas de agente são validadas pela lista da doc de hoje; ferramenta nova da doc pode ser recusada até a lista mudar.
- O tokenizador do guard do registro não entende `sudo -u x fullchico ...` nem um script por arquivo que chame o `fullchico`: esses casos não passam pelo prompt do dono.
- Um agente com terminal pode escrever em qualquer arquivo local; só o prompt de permissão é garantia.
- Todo agente gerado pelo registro recebe a instrução de onde escrever a evidência de um passo, mesmo o que não é de gate; o guard só aceita a do agente certo.
- O aviso de `loop add` para agente sem `Write` só olha o mapa: não vê agente escrito à mão em `.claude/agents/` nem `disallowedTools`.
- Só o revisor de Spec precisa de `TESTS: pass`. Os gates de fechamento carimbam o commit sem rodar a suíte: num projeto novo, `audit` e `review` rodaram em paralelo, cada um com sua evidência, e confiaram no resultado do revisor de Spec.
- A telemetria do headroom (envio de contadores de uso, sem conteúdo) vem ligada. O `install` grava `HEADROOM_BEACON=off` nas settings do projeto, e isso vale para o proxy que uma sessão do projeto sobe. O proxy é um só na máquina (porta 8787): se um projeto sem o harness o subir primeiro, o envio segue ligado até ele reiniciar. Desligar não muda a compressão.
- O sandbox do Claude Code, que fecha o Bash para os arquivos protegidos, vem desligado e ligá-lo é decisão sua.

## Onde fica cada coisa no projeto

```
GLOSSARY.md              termos do domínio
docs/adr/NNNN-*.md       decisões que valem além da demanda
docs/agents/*.md         contrato que as skills do Matt leem
docs/specs/NNN-slug/     uma demanda: spec.md, issues/, retro.md
.claude/                 configuração nativa do Claude Code (montada pelo fullchico): fullchico-map.json, agents/, skills/, settings.json
.mcp.json                servidores MCP do projeto
```

Nada em `docs/` pode ter caminho absoluto de máquina, e-mail ou chave: o guard barra a escrita.

## Comandos

### No Claude Code (skills do `fullchico`)

Mapa de skills. **Só o dono** = `disable-model-invocation: true`, roda só quando você digita o comando. **Pedido** = o Claude chama a partir de um pedido em linguagem natural ("quero um agente que revise X e que seja portão no fim").

| Comando | Grupo | Quem dispara | Para quê |
|---|---|---|---|
| `/fullchico:help` | ajuda | pedido | explica a instalação, o projeto novo e o existente, o ciclo, o registro modular, a cafeína e os comandos |
| `/fullchico:flow` | preparação | só o dono | instala o fluxo do Matt no projeto existente |
| `/fullchico:scan` | preparação | só o dono | melhorias do projeto |
| `/fullchico:registry` | registro (entrada geral) | só o dono | entrevista geral do registro modular (encaminha para os submódulos abaixo) |
| `/fullchico:skills` | registro (submódulo) | pedido | buscar, importar e criar skills do projeto |
| `/fullchico:agents` | registro (submódulo) | pedido | agentes do projeto (`.claude/agents/`): o agente fica disponível, não obrigatório |
| `/fullchico:gates` | registro (submódulo) | pedido | liga um agente ou skill a uma etapa (`spec`, `delivery` ou `closing`, `block` ou `suggest`): o gate é o que torna o agente obrigatório |
| `/fullchico:hooks` | registro (submódulo) | pedido | ganchos personalizados do projeto |
| `/fullchico:guardrails` | registro (submódulo) | pedido | regras de permissão `deny`/`ask`/`allow` |
| `/fullchico:mcp` | registro (submódulo) | pedido | servidores MCP do projeto |
| `/fullchico:radar` | interna | só o dono | fonte da busca de skills (usada pelo `skills` e pelo `scan`); não é entrada |
| `/fullchico:cycle` | ciclo | pedido / gancho `Stop` | conduz o ciclo de uma demanda (normalmente o hook chama sozinho) |
| `/fullchico:dreams` | memória | pedido / fechamento | consolida a memória do projeto |
| `/fullchico:caffeine` | máquina | pedido | mantém o Mac acordado por um período |

Os submódulos fazem a entrevista pela `grilling` do Matt antes de gravar. Isso é orientação da skill, o motor não confere. Seja pelo pedido ou pelo comando, quem grava é sempre `registry --save`, `apply` e `loop add`, e cada um passa pelo seu prompt.

### No terminal (`plugins/fullchico/bin/fullchico`)

| Comando | Para quê |
|---|---|
| `fullchico help` | lista os subcomandos |
| `fullchico setup <projeto>` | assistente de instalação: ferramentas, dev-sync, install, projeto novo e doctor num passo só (usa o binário já compilado; `tools/setup` recompila antes) |
| `fullchico dev-sync <projeto>` | liga o `fullchico` vivo deste repositório num projeto |
| `fullchico doctor [--json]` | saúde do harness, da máquina e do projeto (versões travadas incluídas); sai 1 se algum obrigatório falhar |
| `fullchico status [--session <id>]` | demanda e etapa da sessão, com o próximo passo |
| `fullchico next` | só o texto do próximo passo |
| `fullchico install` | instala as regras do harness no projeto (modelos, permissões, MCP do grafo) |
| `fullchico install --fresh [--yes]` | projeto com uma instalação anterior do harness: mostra o plano de limpeza; com `--yes`, executa (pede o seu prompt) |
| `fullchico analyze` | analisa o projeto (stack, scripts, processo concorrente, grafo) |
| `fullchico plugin [list]` | estado de cada ferramenta: instalado · ligado · ativo |
| `fullchico plugin on\|off <item\|all>` | liga ou desliga uma ferramenta só neste projeto |
| `fullchico flow --json\|--save` | pauta e gravação do fluxo (usado pelo `/fullchico:flow`) |
| `fullchico scan --json\|--save` | pauta e gravação do scan (usado pelo `/fullchico:scan`) |
| `fullchico radar [--json]` | inventário de skills e ferramentas (fonte interna da busca de skills) |
| `fullchico skills context [--json]` | contexto do projeto (stack, sinais, glossário, ADRs, módulos, skills instaladas) para buscar skills |
| `fullchico skills list` | skills do mapa do projeto |
| `fullchico awake <3h\|90m>\|off\|status` | mantém o Mac acordado por um período, desliga ou mostra o estado |
| `fullchico loop [add ...\|remove <id>]` | lista, registra ou remove passos do loop |
| `fullchico registry --save` | grava o aceite do registro (só pelo seu prompt de permissão); `fullchico apply` e `fullchico loop add\|remove` também pedem o seu "sim"; `apply` sai 1 se há item declarado sem aceite |
| `fullchico apply` | materializa o mapa aceito (agentes, skills, ganchos, guardrails, MCP) nos arquivos nativos de `.claude/` e `.mcp.json` |
| `fullchico memory none "<motivo>"\|backup\|dream-done` | passos de memória do fechamento |
| `fullchico cancel <demanda>` | cancela uma demanda em fracasso (a pasta fica como histórico) |
| `fullchico private-check <pasta> <termos>` | confere uma pasta que vai a público (usado pelo `export-public`) |
| `fullchico hook <evento>` | o gancho que o Claude Code chama (JSON no stdin) |

### Manutenção deste repositório

| Comando | Para quê |
|---|---|
| `tools/setup <projeto>` | compila e abre o assistente de instalação |
| `tools/build-fullchico` | compila o motor em `plugins/fullchico/bin/fullchico` |
| `tools/dev-sync <projeto>` | compila e liga o `fullchico` vivo deste repositório num projeto |
| `cd motor/fullchico && cargo test` | a suíte do motor (feliz, médio e pior caso) |
| `tools/export-public <pasta> "<mensagem>"` | monta a versão pública numa pasta à parte, sem `docs/` e `internal/`, conferindo caminho pessoal, e-mail e termos privados |

## Quando algo der errado num projeto

Volte a este repositório, abra uma sessão aqui e aponte o projeto. Os logs das sessões ficam em
`~/.claude/projects/<projeto>/`; a análise deles mostra onde o processo falhou. Ajustes do harness são feitos aqui;
personalização por projeto só a partir do que os logs mostrarem.

## Licença

MIT
