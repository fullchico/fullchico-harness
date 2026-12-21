---
name: fullchico-codex
disable-model-invocation: true
description: Configura o FullChico no Codex. Use para criar ou importar guardrails, hooks, agentes, MCP, skills e handoffs para Codex e Claude Code.
---

Leia o projeto com `fullchico analyze` e `fullchico codex`. Para pedidos de criação, use o maker Rust a partir da raiz do repositório. O pedido explícito de criação autoriza gravar a peça pedida. Resolva com o usuário apenas decisões que alterem o escopo ou as permissões solicitadas.

- `fullchico add guardrail <deny|ask|allow> <regra>` recebe a regra como um argumento.
- `fullchico add hook <nome>` recebe JSON com `event`, `command` e, quando necessário, `matcher`. Use `codex.command` ou `codex.matcher` quando o handler precisar de adaptação. Verifique a compatibilidade do evento e do contrato do handler.
- `fullchico add agent <nome>` recebe JSON com `description`, `instructions` e campos opcionais do Claude (`model`, `tools`, `skills`) e do Codex (`codex.model`).
- `fullchico add mcp <nome>` recebe JSON com `command`, `args` e `env` ou `type: "http"`, `url` e `headers`. Use referências de ambiente para credenciais.
- `fullchico add skill <nome>` recebe JSON com `source: "local"`, `description` e `instructions`.
- `fullchico add handoff <nome>` recebe JSON com `agent` (já declarado e aceito), `description` e `instructions` opcionais para o fluxo.
- `fullchico codex --apply` porta os equivalentes do Claude existentes e aplica o mapa aceito. Revise a saída para identificar conflitos ou adaptações pendentes.

Passe as definições JSON pelo stdin. Confira os arquivos gerados e a saída do motor. Em projetos confiáveis, confira MCP com `codex mcp list`, regras com `codex execpolicy check` e revise os hooks em `/hooks`.
