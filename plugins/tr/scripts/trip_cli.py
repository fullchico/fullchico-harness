#!/usr/bin/env python3
"""`tr-harness trip`: os detalhes de uma viagem entregue, no retrato local dela (o histórico do estúdio).

Um detalhe é um nome e um valor. Se o valor é um endereço (http ou https), o estúdio o mostra como link com esse
nome: o PR, o ticket, o deploy. Qualquer outro valor aparece como texto. É documento de consulta, nesta máquina:
não entra no Git nem no certificado, e nenhum portão decide com base nele.

  tr-harness trip list
  tr-harness trip show [--trip <assinatura>]
  tr-harness trip detail "<nome>" "<valor ou link>" [--trip <assinatura>]   (grava ou troca)
  tr-harness trip detail "<nome>" [--trip <assinatura>]                      (sem valor: remove)

Sem `--trip`, é a última viagem da demanda desta pasta."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import registry  # noqa: E402
import tasks  # noqa: E402


def main(argv):
    root = registry.toplevel(os.getcwd())
    wanted = None
    if "--trip" in argv:
        at = argv.index("--trip")
        wanted, argv = (argv[at + 1:at + 2] or [""])[0], argv[:at] + argv[at + 2:]
    action, rest = (argv[:1] or ["list"])[0], argv[1:]
    if action == "list":
        found = tasks.delivered_trips(root, forgotten=False)
        for item in found:
            print(f"{item['trip']}  {item['demand']}" + ("" if item.get("record") else "  (sem retrato: entregue antes de ele existir)"))
        if not found:
            print("nenhuma viagem entregue no histórico deste repositório.")
        return 0
    trip = wanted or tasks.last_trip(root)
    record = tasks.delivery(root, trip)
    if not record:
        print(f"não há retrato da viagem `{trip or '?'}` no histórico: só uma viagem entregue tem detalhes "
              "(`tr-harness trip list` mostra as que existem).", file=sys.stderr)
        return 1
    if action == "show":
        print(f"{record['trip']}  commit {record.get('commit') or '—'}")
        for detail in record.get("details") or []:
            print(f"  {detail['name']}: {detail['value']}")
        return 0
    if action == "detail" and rest and rest[0].strip():
        try:
            record = tasks.set_detail(root, trip, rest[0], " ".join(rest[1:]))
        except ValueError as exc:
            print(str(exc), file=sys.stderr)
            return 1
        print(f"viagem {trip}: {len(record['details'])} detalhe(s) no retrato; o estúdio já mostra.")
        return 0
    print(__doc__.split("\n\n", 2)[2].split("\n\nSem")[0], file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
