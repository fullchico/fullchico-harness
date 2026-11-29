#!/usr/bin/env python3
"""O ciclo da memória, amarrado por gatilho: conferir antes de planejar, atualizar ao entregar.

Não é portão (não certifica nem barra entrega): são dois avisos que chegam sozinhos, na hora certa, a quem
conduz a conversa com o dono. Antes era só um parágrafo no fim de uma skill; num fluxo em que quem entrega é o
orquestrador e a sessão do maestro dura dias, esse parágrafo se perdia e a memória parava de ser atualizada.

- antes: quando o `/tr:process-plan` é chamado (digitado pelo dono ou carregado pela sessão), lembra de rodar
  `memory check` e, havendo algo envelhecido, `/tr:memory-map`, antes da entrevista;
- depois: o relato de entrega deixa uma pendência no estado do repositório; quem a recebe (`orchestrate --wait`,
  ou a próxima parada de uma sessão do maestro) é mandado rodar `/tr:memory-dream`."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ledger  # noqa: E402
import registry  # noqa: E402

CHECK = ("Memory, before the interview: run `memory check` now. If any unit, note, glossary term or ADR is aged or "
         "has no summary, run /tr:memory-map (and /tr:memory-dream for aged notes) first, so the interview starts "
         "on a current map. This is the opening of every demand, not an optional step.")
DREAM = ("Memory, after the delivery: the demand `{demand}` was delivered. Run /tr:memory-dream now, on your own "
         "(do not ask the owner): it turns what this demand's sessions taught into notes while it is fresh. Report "
         "the new notes together with the delivery result. It is not a gate and does not block the delivery.")


def has_memory(root):
    """O projeto usa o plugin de memória? (habilitado no settings do projeto, no Claude ou vendorizado no Codex)."""
    try:
        with open(os.path.join(root, ".claude", "settings.json"), encoding="utf-8") as stream:
            enabled = json.load(stream).get("enabledPlugins") or {}
        if any(name.split("@")[0] == "memory" and on for name, on in enabled.items()):
            return True
    except (OSError, ValueError, AttributeError):
        pass
    return os.path.isdir(os.path.join(root, ".codex", "harness", "memory"))


def _due(root):
    """O recado desta entrega mora com a demanda dela: duas demandas em paralelo não apagam o recado uma da outra,
    e cada um chega à sessão que cuida daquela demanda."""
    import tasks
    try:
        return tasks.coordination(root, "dream-due.json")
    except Exception:
        return None


def mark_due(root, demand):
    """A entrega fechou: fica devendo o `memory-dream`. Uma vez por estado entregue: conferir de novo a mesma
    entrega (`gate delivery` depois do relato) não gera outro recado."""
    path = _due(root)
    if not path or not has_memory(root):
        return
    state, seen = ledger.head(root) or "", path + ".last"
    try:
        with open(seen, encoding="utf-8") as stream:
            if state and stream.read().strip() == state:
                return
    except OSError:
        pass
    try:
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as stream:
            json.dump({"demand": demand or "", "reminded": False}, stream)
        with open(seen, "w", encoding="utf-8") as stream:
            stream.write(state)
    except OSError:
        pass


def take_due(root):
    """O aviso do `memory-dream` desta demanda, se ainda não foi dado. O aviso é dado uma vez (é gatilho, não
    trava); a pendência só some quando a memória é de fato atualizada (`dream end`), e até lá fica visível."""
    path = _due(root)
    try:
        with open(path, encoding="utf-8") as stream:
            data = json.load(stream)
        if data.get("reminded"):
            return None
        data["reminded"] = True
        with open(path, "w", encoding="utf-8") as stream:
            json.dump(data, stream)
    except (OSError, ValueError, TypeError):
        return None
    return DREAM.format(demand=data.get("demand") or "this one")


def pending(root):
    """As demandas deste repositório com a memória por atualizar (a entrega saiu e o `memory-dream` não rodou)."""
    import glob
    base = ledger.state_dir(root)
    found = []
    for path in sorted(glob.glob(os.path.join(base or "-", "demands", "*", "dream-due.json"))):
        try:
            with open(path, encoding="utf-8") as stream:
                found.append(json.load(stream).get("demand") or os.path.basename(os.path.dirname(path)))
        except (OSError, ValueError):
            continue
    return found


LOCK_FOR = 1800  # segundos que uma atualização em curso segura a vez; além disso, a sessão dela morreu


def dream(root, action):
    """`tr-harness dream begin|end`: a memória é do repositório inteiro, então só uma sessão a atualiza por vez.
    `begin` pega a vez (ou diz que outra sessão já está nisso, e essa cobre as duas demandas); `end` solta a vez e
    quita a pendência de todas as demandas, porque um `memory-dream` processa todas as sessões ainda não lidas."""
    import glob
    import time
    base = ledger.state_dir(root)
    if not base:
        return 0
    lock = os.path.join(base, "dream.lock")
    if action == "begin":
        try:
            if time.time() - os.path.getmtime(lock) < LOCK_FOR:
                print("outra sessão está atualizando a memória deste repositório agora: não rode em paralelo. Ela "
                      "processa as sessões das duas demandas; siga com a entrega e confira as notas depois.")
                return 1
        except OSError:
            pass
        os.makedirs(base, exist_ok=True)
        with open(lock, "w", encoding="utf-8") as stream:
            stream.write(str(os.getpid()))
        print("vez da memória: é com esta sessão. Ao terminar, rode `tr-harness dream end`.")
        return 0
    if action == "end":
        for path in glob.glob(os.path.join(base, "demands", "*", "dream-due.json")):
            try:
                os.remove(path)
            except OSError:
                pass
        try:
            os.remove(lock)
        except OSError:
            pass
        print("memória atualizada: nenhuma entrega fica devendo.")
        return 0
    print("uso: tr-harness dream begin | end", file=sys.stderr)
    return 2


def main():
    try:
        payload = json.load(sys.stdin)
    except ValueError:
        return 0
    root = registry.toplevel(payload.get("cwd") or os.environ.get("CLAUDE_PROJECT_DIR") or os.getcwd())
    event = payload.get("hook_event_name")
    asked = (payload.get("prompt") or "") if event == "UserPromptSubmit" else \
        str((payload.get("tool_input") or {}).get("skill") or "")
    first = asked.split()[0] if asked.split() else ""
    if first.lstrip("/").endswith("process-plan") and has_memory(root):
        print(json.dumps({"hookSpecificOutput": {"hookEventName": event, "additionalContext": CHECK}}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    if sys.argv[1:2] == ["dream"]:
        sys.exit(dream(registry.toplevel(os.getcwd()), (sys.argv[2:3] or [""])[0]))
    try:
        sys.exit(main())
    except Exception:
        sys.exit(0)  # o aviso da memória nunca derruba a sessão
