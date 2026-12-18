---
name: init
description: Inicia o projeto — instala o mínimo do acervo no projeto, analisa, acerta o setup e confere a saúde do harness, para projeto novo ou existente. Só o dono invoca (/fullchico:init).
argument-hint: "[o que você quer garantir neste projeto]"
disable-model-invocation: true
allowed-tools: Bash(DISABLE_TELEMETRY=1 npx -y skills@latest add mattpocock/skills *), Bash(DISABLE_TELEMETRY=1 npx -y skills@latest add https://github.com/vercel-labs/skills *), Bash(DISABLE_TELEMETRY=1 npx -y skills@latest add https://github.com/dietrichgebert/ponytail *), Bash(*/bin/fullchico* add *), Bash(*/bin/fullchico* remove *)
---

# Iniciar o projeto

O que o dono quer garantir (opcional): `$ARGUMENTS`

Iniciar é o mesmo caminho do `doctor`, para projeto **novo** (não há nada instalado: ele monta) ou **existente** (ele analisa o que há). Leia `${CLAUDE_PLUGIN_ROOT}/skills/doctor/SKILL.md` e siga-o **inteiro**, passo a passo, com o que o dono escreveu acima no lugar do "que você sentiu": mínimo do acervo **no projeto**, análise, saúde das peças, acervo contra as fontes, recomendações em duas etapas, correção com o "sim" do dono e o fechamento com a tabela de passos e a prova de cada um.

Para conferir a saúde do harness depois, ou quando o projeto sair dos trilhos, use `/fullchico:doctor`.
