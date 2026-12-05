# FullChico Harness

Um template pessoal de harness para o Claude Code. Ele amarra o ciclo de trabalho do Matt Pocock com **hooks e guards
nativos**: o Matt entrevista e conduz a demanda, os hooks obrigam os passos do processo, os guards impedem os atalhos, e a
memória do projeto fica atualizada para o Claude não se perder.

Sem npm. O harness vive neste repositório: você clona, compila e aponta para um projeto.

---

## O que é o núcleo

| Peça | Papel | Versão travada |
|---|---|---|
| `fc` (este repositório) | as amarrações: hooks que obrigam o processo e guards que barram atalhos | — |
| [Matt Pocock skills](https://github.com/anthropics/claude-plugins-official) | entrevista, spec, tickets, implementação, review, retro | 1.3.1 |
| [ponytail](https://github.com/DietrichGebert/ponytail) | menor mudança completa, auditoria | 5.3.3 |
| [headroom](https://github.com/headroomlabs-ai/headroom) | compressão de contexto (plugin + programa) | 0.45.0 |
| rtk | comandos do terminal com menos tokens | 1.3.0 |
| graphify | grafo do código para pesquisar relações e impacto | 0.9.124 |

As versões aprovadas ficam em [`plugins/fc/core-versions.json`](plugins/fc/core-versions.json). O `doctor` fica vermelho
quando a versão instalada difere da travada. **Atualizar o núcleo = mudar a versão ali, testar e seguir.**

Matt, ponytail e headroom ficam instalados **na máquina** (escopo `user`); rtk, graphify e headroom no `PATH`. O `fc` é
ligado **por projeto**.

## Instalar o núcleo (uma vez por máquina)

```bash
# plugins (escopo da máquina)
claude plugin marketplace add DietrichGebert/ponytail
claude plugin marketplace add headroomlabs-ai/headroom
claude plugin install mattpocock-skills@claude-plugins-official --scope user
claude plugin install ponytail@ponytail --scope user
claude plugin install headroom@headroom-marketplace --scope user

# programas
brew install rtk
uv tool install graphifyy
uv tool install headroom-ai
```

## Instalar o harness

```bash
git clone https://github.com/fullchico/fullchico-harness.git
cd fullchico-harness
tools/build-mattloop                 # compila o motor (Rust) em plugins/fc/bin/
tools/dev-sync <pasta-do-projeto>    # liga o fc no projeto, lendo este repositório ao vivo
```

O `dev-sync` registra um marketplace local `fc-dev` que aponta para `plugins/fc` deste repositório: toda mudança aqui
vale no projeto na próxima sessão, sem publicar nada. Precisa de Rust (`cargo`) e Python 3.

## Usar num projeto

Abra o Claude Code na pasta do projeto, numa sessão nova, e siga as camadas **na ordem**. Antes delas, nenhuma demanda
escreve código (o guard barra).

| # | Camada | Como | O que sai |
|---|---|---|---|
| 1 | Instalação | `mattloop install` | regras do harness em `.claude/settings.json` (modelos, permissões, ganchos) |
| 2 | Análise | `mattloop analyze` | relatório do projeto e processos concorrentes |
| 3 | Fluxo | `/fc:flow` | contrato do Matt em `docs/agents/` (tracker em `docs/specs/`) |
| 4 | Scan | `/fc:scan` | melhorias do projeto (CLAUDE.md, permissões, domínio) |
| 5 | Fábrica | `/fc:registry` | passos e agentes do projeto em `.claude/fc.json` (aceite pelo seu prompt de permissão) |
| 6 | Memória | automática | memória nativa do Claude, atualizada a cada demanda |

Depois, peça a demanda em linguagem normal. O ciclo é:

1. **Entrevista** (`grill-with-docs`): o único momento em que você responde.
2. **Spec** (`to-spec`) → `docs/specs/NNN-slug/spec.md`.
3. **Tickets** (`to-tickets`) → `docs/specs/NNN-slug/issues/NN-slug.md`, cada um com `Status:`.
4. **Execução** (`implement-spec`): implementadores em worktree; a sessão principal não escreve código.
5. **Entrega**: tickets fechados + branch `NNN-slug` com código, cada commit citando o ticket. O PR é o caminho para o
   GitHub, não a prova.
6. **Fechamento**: auditoria → `retro.md` → memória → dreams (consolidação da memória).

## Onde fica cada coisa no projeto

```
GLOSSARY.md              termos do domínio
docs/adr/NNNN-*.md       decisões que valem além da demanda
docs/agents/*.md         contrato que as skills do Matt leem
docs/specs/NNN-slug/     uma demanda: spec.md, issues/, retro.md
.claude/                 configuração nativa do Claude Code (montada pelo fc)
```

Nada em `docs/` pode ter caminho absoluto de máquina, e-mail ou chave: o guard barra a escrita.

## Comandos

### No Claude Code (skills do `fc`)

| Comando | Para quê |
|---|---|
| `/fc:help` | explica as camadas, o ciclo e os comandos |
| `/fc:flow` | camada 3: instala o fluxo do Matt no projeto |
| `/fc:scan` | camada 4: melhorias do projeto |
| `/fc:registry` | camada 5: a fábrica de passos e agentes |
| `/fc:radar` | inventário de skills e ferramentas já existentes |
| `/fc:dreams` | consolida a memória do projeto |
| `/fc:cycle` | conduz o ciclo de uma demanda (normalmente o hook chama sozinho) |

### No terminal (`plugins/fc/bin/mattloop`)

| Comando | Para quê |
|---|---|
| `mattloop help` | lista os subcomandos |
| `mattloop doctor` | saúde do harness, da máquina e do projeto (versões travadas incluídas) |
| `mattloop status` | demanda e etapa da sessão, com o próximo passo |
| `mattloop install` | instala as regras do harness no projeto |
| `mattloop install --fresh` | recomeça o projeto do zero (remove restos de versões antigas) |
| `mattloop analyze` | analisa o projeto |
| `mattloop plugin on\|off\|list <item>` | liga ou desliga uma ferramenta do núcleo no projeto |
| `mattloop memory none\|backup\|dream-done` | passos de memória do fechamento |

## Quando algo der errado num projeto

Volte a este repositório, abra uma sessão aqui e aponte o projeto. Os logs das sessões ficam em
`~/.claude/projects/<projeto>/`; a análise deles mostra onde o processo falhou. Ajustes do núcleo são feitos aqui;
personalização por projeto só a partir do que os logs mostrarem.

## Versões anteriores

A v5 está na branch [`legacy`](https://github.com/fullchico/fullchico-harness/tree/legacy), só como backup. Não há porte
nem suporte.

## Licença

MIT
