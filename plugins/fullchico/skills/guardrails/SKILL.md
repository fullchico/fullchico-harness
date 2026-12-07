---
name: guardrails
description: Guardrails do projeto do FullChico (regras de permissão deny/ask/allow em .claude/settings.json). Use quando o dono pedir para barrar, perguntar ou liberar algo ("proteja o .env", "nunca rodar rm -rf", "pergunte antes de dar push"), ou quando um segredo precisar de proteção.
---

# Guardrails do projeto

Um guardrail é uma regra de permissão do Claude Code na sintaxe oficial: `deny`, `ask` ou `allow`. O harness grava `guardrails` no mapa e o `apply` as escreve em `.claude/settings.json`.

**Entrevista:** cada rodada vai pela `AskUserQuestion` (até 4 perguntas, 2 a 4 opções, a recomendada primeiro com "(Recomendado)"); aberta em texto; sem a ferramenta, texto. Conduza pela `mattpocock-skills:grilling` e pergunte só o que falta.

## 1. Entrevista curta
- **O que proteger:** arquivo (segredos: `.env`, chaves), comando (`Bash(rm -rf*)`), ferramenta, domínio de rede.
- **Qual lista:** `deny` (nunca), `ask` (pergunta ao dono), `allow` (libera sem perguntar). Recomende `deny` para segredo e `ask` para ação irreversível.
- **Regra exata:** sintaxe oficial (ex.: `Read(./.env)`, `Read(./secrets/**)`, `Bash(git push*)`). Em dúvida, code.claude.com/docs/en/permissions.

## 2. Gravar
Cada regra é uma decisão, id `guardrails.<lista>:<regra>`, e o conteúdo é a string da regra. No "sim" do dono (o motor pede o prompt):
```bash
echo '{"decisions":[{"id":"guardrails.deny:Read(./.env)","answer":"yes","content":"Read(./.env)"}]}' | "${CLAUDE_PLUGIN_ROOT}/bin/fullchico" registry --save
```
Escreva no mapa `"guardrails":{"deny":["Read(./.env)"],"ask":[],"allow":[]}` (preserve o resto; nunca a chave `loop`) e rode `"${CLAUDE_PLUGIN_ROOT}/bin/fullchico" apply`.

## 3. Diga ao dono, sempre que a regra for de segredo ou arquivo
**O limite do Bash:** as regras `Read`/`Edit` em `deny` valem para as ferramentas de arquivo e, no Bash, só para comandos que o Claude Code reconhece (`cat`, `head`, `tail`, `sed`, redirecionamentos). Um `grep -r` na pasta, ou um script Python/Node que abre o arquivo, ainda o lê. O que fecha o Bash é o **sandbox nativo** (code.claude.com/docs/en/sandboxing): vem desligado, é do sistema operacional, cobre o Bash e seus processos, e as regras `Read`/`Edit` em deny são mescladas nele. Ligá-lo (`/sandbox` ou `"sandbox":{"enabled":true}`) é **decisão e ação do dono**: o `apply` não grava a chave `sandbox`, e você não a escreve.

## 4. Mostrar ao dono
As regras por lista, como ficaram em `.claude/settings.json`, o resultado do `apply` e o limite acima.

## Limites
- Regra vale numa **sessão nova**.
- `allow` amplo reduz a proteção; confirme cada uma.
- Guardrail é prevenção do Claude Code, não cofre: segredo que já foi lido ou commitado precisa ser trocado.
