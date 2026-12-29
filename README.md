# FullChico

Harness para Claude Code e Codex que **monta o harness do projeto por linguagem natural**: hooks, guardrails, gates, agentes, MCP e skills, gravados no formato nativo de cada cliente. Depois de gravados, valem sem o plugin.

## Como funciona

1. `/fullchico:init` **inicia o projeto** (novo ou existente): instala o mínimo do acervo no projeto, analisa o projeto, confere a saúde do harness e entrevista você com o `grilling` do Matt, com perguntas montadas a partir do que achou.
2. `/fullchico <pedido>` escolhe a skill certa pelo mapa e grava a peça:

| Pedido | Skill | Grava em |
|---|---|---|
| "lembre a entrevista a cada pedido", "rode o teste ao editar", "não termine sem rodar os testes" | `/fullchico:hooks` | `.claude/settings.json` |
| "proteja o .env", "pergunte antes do push" | `/fullchico:guardrails` | `.claude/settings.json` |
| "não publique sem o teste passar", "não encerre sem olhar a captura" | `/fullchico:gates` | `.claude/settings.json` e `.claude/hooks/fullchico-gate.py` |
| "um agente que revise o código" | `/fullchico:agents` | `.claude/agents/` |
| "conecte o Context7 / Playwright / GitHub" | `/fullchico:mcp` | `.mcp.json` |
| "ache uma skill para X" | `/fullchico:skills` | `.agents/skills/` e `.claude/skills/` |
| porte para o Codex | `/fullchico:codex` | `.codex/` e `AGENTS.md` |
| "o que falta no projeto?" | `/fullchico:analyze` | nada (relatório) |
| "o projeto saiu dos trilhos", conferir a saúde | `/fullchico:doctor` | tudo acima, com o seu sim |
| "essa skill está ruim" | `/fullchico:f` | o texto da skill, neste repositório |

Todas as skills são **só do dono**: o Claude não as carrega sozinho, e o contexto fica limpo.

## Acervo e pré-requisitos

O acervo são as fontes completas do skills.sh. O `/fullchico` instala só o **mínimo**, **dentro do projeto** (`npx skills`: `.agents/skills/` para o Codex, links em `.claude/skills/` para o Claude Code, e o `skills-lock.json` versionado com o projeto), e compara o instalado com a fonte para achar skill removida, obsoleta ou desatualizada.

| Fonte | Papel | Vem no init |
|---|---|---|
| `mattpocock/skills` | processo: `grilling` (entrevista), `domain-modeling` (glossário e ADRs), `grill-with-docs` (as duas juntas) | sim, forçado |
| `vercel-labs/skills` | `find-skills`, para achar outras skills conforme o projeto evolui | sim, forçado |
| `DietrichGebert/ponytail` | economia de tokens | sim, forçado |

- **rtk** é da máquina (economia de tokens no terminal); o plugin só reescreve comandos por ele.
- Node 22.20 ou mais novo, para o `npx skills`.
- O doctor recomenda mais skills do Matt que servem ao projeto. Tudo é instalado para Claude Code e Codex de uma vez (`.agents/skills/` e links em `.claude/skills/`).

## Instalar

```bash
git clone https://github.com/fullchico/fullchico-harness && cd fullchico-harness
tools/install                      # compila o motor e instala o rtk
claude plugin marketplace add "$PWD"
claude plugin install fullchico@fullchico --scope user
```

O binário `fullchico` não vai no git: o `tools/install` o compila em `plugins/fullchico/bin/`, e o marketplace aponta para essa pasta. Abra uma sessão nova num projeto e rode `/fullchico:init`. Hooks, regras e agentes valem numa sessão nova.

**Não há modo dev.** A skill é texto versionado neste repositório. Se uma skill estiver ruim, rode `/fullchico:f <o que errou>`: ele acha a skill, propõe a menor mudança e edita o texto aqui, com commit. Para subir o que as skills têm na máquina para o repositório público: `/fullchico:f push <branch>` (exporta limpo, dá push e abre o PR se ainda não houver um aberto com esse nome) e `/fullchico:f push main` (o mesmo, mesclando direto na main). Cada subida pede a autorização do dono pelo prompt de permissão.

**Autoproteção.** O plugin leva um gancho (`hooks/hooks.json`, evento `PreToolUse`) que **pergunta ao dono** sempre que uma ferramenta de edição, ou um comando de terminal que escreve ou apaga, mexe em arquivo do próprio plugin (`plugins/`, `motor/`, `tools/` e este `README`). Vale em toda sessão em que o plugin está ligado, em qualquer pasta, e vem junto com a instalação do plugin, sem escrever no `settings.json` do usuário. No terminal é heurística: um script que abre o arquivo por dentro não é visto. As pastas das skills têm regra de permissão `ask` no nível do usuário, então cada edição pede a permissão do dono na sessão e outra sessão não consegue alterá-las sozinha.

## Instalar no Codex

Com Git, Cargo e Codex CLI no PATH, rode `tools/install --codex`. O instalador coloca o motor em `~/.local/bin` e a skill em `~/.agents/skills/fullchico-codex`. Inclua `~/.local/bin` no PATH se necessário. Abra uma sessão nova do Codex no projeto e invoque `$fullchico-codex`. Para validar a instalação em um local isolado, passe um diretório como segundo argumento.

### Um contrato para os dois clientes

O maker Rust usa o mapa existente em `.claude/fullchico-map.json` como fonte das peças e registra o aceite no Git local. Mesmo em projetos que usam só o Codex, é ali que as definições ficam. Os arquivos gerados podem ser versionados e carregados sem o motor. Rode os exemplos em um repositório Git.

| Peça | Claude Code | Codex |
|---|---|---|
| Agente | `.claude/agents/*.md` | `.codex/agents/*.toml` |
| MCP | `.mcp.json` | `.codex/config.toml` |
| Skill local criada pelo maker | `.claude/skills/` | `.agents/skills/` |
| Handoff | Skill invocável que encaminha ao agente | Skill invocável que delega ao subagente |
| Hook | `.claude/settings.json` | `.codex/hooks.json` quando compatível |
| Gate | `.claude/settings.json`, com o conferidor em `.claude/hooks/` | ainda não espelhado (a prova é lida do registro de conversa do Claude Code) |
| Guardrail | `.claude/settings.json` | `.codex/rules/fullchico.rules` ou perfil de permissões em `.codex/config.toml` quando compatível |

```bash
fullchico add agent revisor <<'JSON'
{"description":"Revisa mudanças","instructions":"Revise o diff e informe regressões, com os arquivos afetados."}
JSON
fullchico add handoff revisar <<'JSON'
{"agent":"revisor","description":"Encaminha a revisão do diff ao revisor"}
JSON
fullchico add skill validar <<'JSON'
{"source":"local","description":"Valida as mudanças do projeto","instructions":"Rode a suíte do projeto e relate as falhas."}
JSON
fullchico add mcp openai-docs <<'JSON'
{"type":"http","url":"https://developers.openai.com/mcp"}
JSON
fullchico add guardrail ask 'Bash(git push *)'
```

Em um projeto existente, use `fullchico codex` para inventariar e `fullchico codex --apply` para portar. O importador preserva destinos já configurados e aponta os imports de instruções, recursos de skills e configurações do Claude que exigem revisão. Para um hook ou guardrail manual do Claude virar parte do maker, declare-o no mapa usando `fullchico add`. Para adaptar hooks, use `codex.command` e `codex.matcher`. O campo `codex.model` permite escolher o modelo do subagente no Codex. A lista de ferramentas e o modelo definidos para Claude permanecem específicos daquele cliente. Credenciais MCP são referenciadas por variável de ambiente.

O Codex precisa confiar no projeto para carregar `.codex/`. Revise os hooks em `/hooks` e confira os MCPs na sessão do projeto. Regras de comando do Codex trabalham por prefixo e têm escopo diferente das permissões de ferramentas do Claude.

## Comandos do motor (`fullchico`)

| Comando | O que faz |
|---|---|
| `add hook\|gate\|agent\|mcp\|skill\|handoff <nome>` (JSON no stdin), `add guardrail <deny\|ask\|allow> <regra>` | grava uma peça: mapa, aceite e arquivos nativos num comando; recusa o inválido sem gravar nada |
| `apply` | materializa o mapa `.claude/fullchico-map.json` |
| `registry --save` | grava decisões no aceite (o `add` já faz isso) |
| `codex [--apply]` | inventaria os arquivos do Claude. Com `--apply`, materializa o mapa aceito e importa agentes, MCP, skills locais e instruções compatíveis |
| `analyze` | stack, sinais e scripts do projeto |
| `skills context\|list` | contexto do projeto e skills do mapa |
| `doctor` | confere ponytail, skills do Matt, rtk, hooks e agentes |
| `private-check <pasta>` | confere uma pasta que vai a público |
| `hook rtk` | gancho que reescreve comandos pelo rtk |

O `add` recusa: hook cujo programa não existe, agente com `model: opus`, MCP com segredo literal (só `${VAR}`), regra de permissão inválida.

## Limites conhecidos

- Hook que instrui é lembrete: o Claude pode ignorá-lo (medido: a entrevista a cada pedido subiu de 2 para 9 em 10). Para forçar, use hook que bloqueia (`Stop` com saída por `stop_hook_active`, ou `PreToolUse`).
- Gate confere que o trabalho foi feito, não se ficou bom; um script que grava ou publica por dentro não é visto. Precisa de `python3`.
- Regra `deny` de `Read` não fecha o Bash (`grep -r`, scripts); só o sandbox nativo fecha, e ligá-lo é do dono.
- `npx skills add` baixa código de terceiros; a skill `fullchico` só pré-aprova os dois repositórios do init, e o Claude Code pode pedir a sua permissão.
- Plugin e `npx skills` juntos duplicam skills: use um só por agente.

## Licença

MIT.
