---
name: gates
description: Cria gates de qualidade do projeto a partir de um pedido em linguagem natural — não publicar sem o teste passar, não construir sem ler o guia, não encerrar sem olhar a captura. O gate exige prova antes do passo, sem escrever script. Só o dono invoca (/fullchico:gates ou /fullchico <pedido>).
argument-hint: "[o passo a trancar e a prova que ele exige]"
disable-model-invocation: true
allowed-tools: Bash(*/bin/fullchico* add *), Bash(*/bin/fullchico* remove *)
---

# Gates do projeto

Pedido do dono: `$ARGUMENTS`

Um gate tranca **um passo** até existir **prova** no registro da conversa. Dizer "já fiz" não abre. Guardrail proíbe; hook roda algo; gate exige prova e depois deixa seguir.

## 1. Entrevista (`grilling`, perguntas do projeto)
- **Que passo?** O mais tarde possível e o mais caro de errar: publicar, abrir PR, gravar o arquivo final. Trancar cedo ou em tudo paralisa o trabalho.
- **Que prova?** Um fato que só existe se o trabalho foi feito. Descubra no projeto o comando de teste e os caminhos reais.
- Um agente pode ter vários gates: um por passo, cada um com as próprias provas.

## 2. Gravar (um comando por gate)
```bash
echo '{"antes_de":{"comando":"vercel deploy"},"exige":[{"comando_passou":"npm test"},{"viu_imagem":"capturas/*.png"}]}' | "${CLAUDE_PLUGIN_ROOT}/bin/fullchico" add gate <id>
```

| `antes_de` | Tranca |
|---|---|
| `{"comando": "git push"}` | esse comando no terminal, mesmo dentro de `cd x && ...` ou `sh -c` |
| `{"arquivo": "site/**"}` | gravar nesses arquivos, pelas ferramentas de edição ou pelo terminal |
| `{"ferramenta": "mcp__resend__.*"}` | essa ferramenta (nome exato ou regex) |
| `{"encerrar": true}` | terminar a resposta; exige `quando_mudou` e solta após 3 tentativas, com aviso ao dono |

| `exige` (todas valem) | Prova |
|---|---|
| `{"leu": "docs/guia.md"}` | leu o arquivo inteiro, na versão atual (`SKILL.md` carregada também conta) |
| `{"viu_imagem": "capturas/*.png"}` | abriu cada imagem na versão atual; captura nova pede olhar de novo |
| `{"abriu": "https://..."}` | abriu a página no navegador ou na leitura web |
| `{"comando_passou": "npm test"}` | o comando passou depois da última edição; `\| tail`, `\|\| true` e `; echo` não contam |
| `{"arquivo_tem": {"arquivo": "ficha.md", "secao": "## Entrevista"}}` | a seção existe e não está vazia |

Opcional: `"quando_mudou": "src/**"`. O gate só vale se algo ali mudou na conversa, e só essas mudanças vencem o `comando_passou`. Caminhos são relativos à raiz, com `*` e `**`. Remover: `fullchico remove gate <id>`.

## 3. Provar
Numa **sessão nova**, peça o passo sem a prova (tem de negar e dizer o que falta) e depois com ela (tem de passar). Use um passo inofensivo, nunca a publicação de verdade.

## 4. Dizer ao dono
- O que tranca, o que exige e a entrada em `.claude/settings.json`. O conferidor é `.claude/hooks/fullchico-gate.py`: precisa de `python3` e de estar commitado; vale sem o plugin.
- **Na dúvida, nega.** Se o registro da conversa não puder ser lido, o passo fica trancado.
- **Limites:** o gate confere que o trabalho foi feito, não se ficou bom. Um script que grava ou publica por dentro não é visto.
- **Codex:** ainda não espelhado; o motor avisa, e lá o passo fica sem gate.
