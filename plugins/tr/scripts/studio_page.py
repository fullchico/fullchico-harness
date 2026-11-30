"""A página do estúdio: um HTML só, sem servidor e sem rede, feito do retrato das viagens (`watch_cli.snapshot`).
Só mostra. Ela se recarrega sozinha; quem a mantém atual é quem a regrava (a faixa do Claude Code, ou `tr studio`)."""
import html
import time

STAGES = (("boarding", "boarding"), ("departure", "departure"), ("path", "path"), ("arrival", "arrival"))
GATE = {"ok": ("certified", "ok"), "owner": ("your decision", "warn"), "reviewing": ("in review", "info"),
        "rejected": ("rejected", "bad"), "pending": ("pending", "mute")}
AGENT = {"working": ("working", "ok"), "owner": ("waiting for you", "warn"), "ended": ("ended", "mute")}
ROLE = {"orchestrator": "orchestrator", "executor": "executor", "reviewer": "reviewer"}

CSS = """
:root{color-scheme:dark;--bg:#060606;--panel:#0c0c0c;--card:#0f0f0f;--line:#1f1f1e;--text:#f3f2ee;--muted:#8d8b84;--faint:#5e5c55;
--ok:#5fd38d;--bad:#ff7b72;--warn:#f2b84b;--info:#8aa4ff;--gate:#b392f0;--redo:#f0883e}
html[data-theme=light]{color-scheme:light;--bg:#f5f5f3;--panel:#fff;--card:#fff;--line:#e4e2dc;--text:#1d1c1a;
--muted:#77756f;--faint:#a9a7a0;--ok:#1f9d55;--bad:#d1242f;--warn:#b7791f;--info:#3b5bdb;--gate:#7c4ddb;--redo:#c2570c}
.theme{border:1px solid var(--line);background:transparent;color:var(--muted);border-radius:9px;padding:5px 10px;font:inherit;font-size:12px;cursor:pointer;margin-top:10px}
.theme:hover{color:var(--text)}
.bar{height:6px;border-radius:999px;background:var(--line);overflow:hidden;margin-top:8px}.bar i{display:block;height:100%;background:var(--c);border-radius:999px}
.overall{display:flex;align-items:center;gap:12px}.overall .bar{flex:1;margin:0;height:8px}.overall b{min-width:44px;text-align:right}
*{box-sizing:border-box}html,body{margin:0}
body{background:var(--bg);color:var(--text);font:14px/1.5 Inter,-apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,sans-serif;
-webkit-font-smoothing:antialiased;display:grid;grid-template-columns:250px 1fr;min-height:100vh}
.mono{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-variant-numeric:tabular-nums}
aside{background:var(--panel);border-right:1px solid var(--line);padding:22px 14px;display:flex;flex-direction:column;gap:6px;position:sticky;top:0;height:100vh}
.brand{font-weight:700;font-size:15px;padding:0 8px 2px}.sub{color:var(--faint);font-size:12px;padding:0 8px 14px}
.label{color:var(--faint);font-size:11px;letter-spacing:.12em;padding:8px}
a.nav{display:flex;align-items:center;gap:10px;color:var(--muted);text-decoration:none;padding:8px 10px;border-radius:10px}
a.nav:hover{background:var(--card);color:var(--text)}
.dot{width:8px;height:8px;border-radius:50%;flex:none;background:var(--c);box-shadow:0 0 10px var(--c)}
.foot{margin-top:auto;color:var(--faint);font-size:12px;padding:12px 8px 0;border-top:1px solid var(--line)}
main{padding:32px;display:flex;flex-direction:column;gap:24px;max-width:1180px}
.card{background:var(--card);border:1px solid var(--line);border-radius:18px;padding:28px 30px}
h2{margin:0;font-size:18px}.meta{color:var(--muted);font-size:12.5px;margin-top:2px}
.track{list-style:none;display:flex;gap:0;margin:0;padding:0}
.track li{flex:1;display:flex;gap:10px;align-items:flex-start;position:relative;color:var(--faint);cursor:default}
.track li:not(:last-child):after{content:"";position:absolute;left:36px;right:8px;top:13px;height:2px;background:var(--line)}
.track li.done:not(:last-child):after{background:var(--ok)}
.track .num{width:26px;height:26px;border-radius:50%;border:2px solid var(--line);display:grid;place-items:center;font-size:12px;flex:none;background:var(--card);z-index:1}
.track li>span:last-child{background:var(--card);padding-right:10px;z-index:1}
.track b{color:var(--muted);font-weight:600}.track .what{font-size:12.5px}
.track li.done .num{border-color:var(--ok);color:var(--ok)}.track li.done b{color:var(--text)}
.track li.now .num{border-color:var(--info);background:var(--info);color:#0b0b0b}.track li.now b{color:var(--text)}
.tag{margin-left:8px;font-size:11px;color:var(--info);border:1px solid var(--info);border-radius:999px;padding:0 7px}
.stats{display:grid;grid-template-columns:repeat(5,1fr);gap:10px;margin-top:24px}
.block{margin-top:26px;padding-top:24px;border-top:1px solid var(--line)}
.stat{border-left:1px solid var(--line);padding-left:14px}.stat:first-child{border-left:0;padding-left:0}
.stat>span{color:var(--muted);font-size:12.5px}.stat b{display:block;font-size:22px;margin:2px 0 4px}.stat small{color:var(--muted);display:block;margin-top:8px}
table{width:100%;border-collapse:collapse}th{color:var(--faint);font-weight:500;font-size:12px;text-align:left;padding:6px 8px;border-bottom:1px solid var(--line)}
td{padding:12px 8px;border-bottom:1px solid var(--line);vertical-align:top}tr:last-child td{border-bottom:0}
.pill{display:inline-flex;align-items:center;gap:6px;border:1px solid var(--line);border-radius:999px;padding:2px 10px;font-size:12.5px;color:var(--c)}
.pill:before{content:"";width:6px;height:6px;border-radius:50%;background:var(--c)}
.gate{--c:var(--gate)}.redo{--c:var(--redo)}.ic{color:var(--c);margin-right:6px}
.ok{--c:var(--ok)}.bad{--c:var(--bad)}.warn{--c:var(--warn)}.info{--c:var(--info)}.mute{--c:var(--faint)}
h3{margin:30px 0 12px;padding-top:26px;border-top:1px solid var(--line);font-size:12px;color:var(--faint);letter-spacing:.12em;font-weight:500}
.card>h3:first-child{margin-top:0;padding-top:0;border-top:0}
.agent{border:1px solid var(--line);border-radius:12px;padding:10px 12px;margin-bottom:8px}
.agent .head{display:flex;gap:10px;align-items:center;justify-content:space-between}
pre{margin:8px 0 0;color:var(--muted);font-size:12px;white-space:pre-wrap;overflow-wrap:anywhere}
.note{color:var(--muted);font-size:12.5px}.empty{color:var(--muted)}
@media (max-width:820px){body{grid-template-columns:1fr}aside{position:static;height:auto}.stats{grid-template-columns:1fr 1fr}.track{flex-direction:column;gap:12px}.track li:after{display:none}}
"""


# O tema é de quem olha: começa pelo do sistema e fica guardado no navegador, para sobreviver às recargas.
THEME = ("var k='tr-studio-theme',t=localStorage.getItem(k)||(matchMedia('(prefers-color-scheme: light)').matches?'light':'dark');"
         "document.documentElement.dataset.theme=t;"
         "function flip(){t=t==='light'?'dark':'light';localStorage.setItem(k,t);document.documentElement.dataset.theme=t}")


def _e(value):
    return html.escape(str(value), quote=True)


def _bar(done, total, tone="ok"):
    share = 0 if not total else round(100 * done / total)
    return f'<div class="bar {tone}"><i style="width:{share}%"></i></div>'


def progress(trip):
    """Quanto da viagem já passou, de 0 a 100: o caminho (tickets e ajustes) vale metade e a chegada (portões) a outra."""
    work = trip["tickets"]["total"] + trip["adjustments"]["total"]
    done = trip["tickets"]["done"] + trip["adjustments"]["done"]
    gates = len(trip["gates"])
    passed = sum(g["state"] == "ok" for g in trip["gates"]) if trip["stage"] == "arrival" else 0
    if not trip["departed"]:
        return 0
    return round(50 * (done / work if work else 1) + 50 * (passed / gates if gates else (1 if trip["stage"] == "arrival" else 0)))


def _details(trip):
    """O commit da entrega e os detalhes que o maestro anotou. Um valor que é endereço vira link com o nome."""
    rows = [("commit", f'<span class="mono">{_e(trip["commit"][:12])}</span>')] if trip.get("commit") else []
    for detail in trip.get("details") or []:
        name, value = _e(detail.get("name", "")), detail.get("value", "")
        if value.startswith(("https://", "http://")):
            rows.append((f'<a href="{_e(value)}" target="_blank" rel="noopener noreferrer" style="color:var(--info)">{name} ↗</a>',
                         f'<span class="note mono">{_e(value)}</span>'))
        else:
            rows.append((name, _e(value)))
    if not rows:
        return ""
    return ('<h3>DETAILS</h3><table>' + "".join(f'<tr><td class="note" style="width:180px">{name}</td><td>{shown}</td></tr>'
                                                  for name, shown in rows) + "</table>")


def _forget(trip_id, base):
    """Apagar uma entrega do histórico: só no estúdio servido, e o navegador confirma antes de enviar."""
    if not base:
        return ""
    ask = f"Delete {trip_id} from the history? This cannot be undone."
    return (f'<form method="post" action="{base}/forget" style="margin:0;display:inline" onsubmit="return confirm(\'{_e(ask)}\')">'
            f'<input type="hidden" name="trip" value="{_e(trip_id)}"><button class="theme" style="margin:0">Delete</button></form>')


def _since(trip, now):
    if not trip.get("departedAt"):
        return ""
    if trip.get("deliveredAt"):  # retrato guardado: quanto a viagem levou, e não há quanto tempo partiu
        minutes = max(0, int((trip["deliveredAt"] - trip["departedAt"]) / 60000))
        return f"took {minutes} min" if minutes < 90 else f"took {minutes // 60} h {minutes % 60} min"
    minutes = max(0, int((now - trip["departedAt"]) / 60000))
    return f"left {minutes} min ago" if minutes < 90 else f"left {minutes // 60} h {minutes % 60} min ago"


def _tone(trip):
    if any(a["state"] == "owner" for a in trip["agents"]) or any(g["state"] == "owner" for g in trip["gates"]):
        return "warn"
    return "bad" if any(g["state"] == "rejected" for g in trip["gates"]) else "ok"


def _delivered(trip, base=None):
    """Entregue e ainda com terminal aberto: o trabalho acabou, o que sobra é só desmontar."""
    if not trip.get("delivered"):
        return ""
    if trip.get("deliveredAt"):
        note = "record kept on this machine · delivered at " + time.strftime("%Y-%m-%d %H:%M", time.localtime(trip["deliveredAt"] / 1000))
        return (f'<div style="margin-top:10px;display:flex;gap:10px;align-items:center;flex-wrap:wrap"><span class="pill ok">✓ delivered</span> '
                f'<span class="note">{note}</span>{_forget(trip["trip"], base)}</div>')
    else:
        note = "the work is done; the terminals still open can be closed"
    return f'<div style="margin-top:10px"><span class="pill ok">✓ delivered</span> <span class="note">{note}</span></div>'


STEP_HELP = {"boarding": "the plan and the owner's acceptance", "departure": "the three models chosen, the train leaves",
             "path": "the executors build the tickets", "arrival": "the end gates check the delivery"}


def _steps(trip):
    """As quatro etapas da viagem como uma linha do tempo: feito, agora, por vir. É só leitura (nada aqui clica)."""
    now = {"station": "boarding" if not trip["accepted"] else "departure", "path": "path", "arrival": "arrival"}[trip["stage"]]
    order = [key for key, _ in STAGES]
    text = {"boarding": "accepted" if trip["accepted"] else ("not accepted yet" if trip["planned"] else "no plan yet"),
            "departure": (trip["models"]["orchestrator"] or "left") if trip["departed"] else "not left yet",
            "path": f"tickets {trip['tickets']['done']}/{trip['tickets']['total']}",
            "arrival": f"{sum(g['state'] == 'ok' for g in trip['gates'])}/{len(trip['gates'])} gates" if trip["stage"] == "arrival" else "when the path closes"}
    out = []
    for number, (key, label) in enumerate(STAGES, 1):
        kind = "done" if trip.get("delivered") or order.index(key) < order.index(now) else ("now" if key == now else "todo")
        mark = "✓" if kind == "done" else str(number)
        tag = '<span class="tag">now</span>' if kind == "now" else ""
        out.append(f'<li class="{kind}" title="{_e(STEP_HELP[key])}"><span class="num">{mark}</span>'
                   f'<span><b>{label}</b>{tag}<br><span class="what">{_e(text[key])}</span></span></li>')
    return '<ol class="track">' + "".join(out) + "</ol>"


def _summary(trip, now, base):
    """O cartão de uma viagem na visão geral: o bastante para saber como ela vai; o resto fica na página dela."""
    link = f"{base}/trip/{_e(trip['demand'])}"
    gates_ok = sum(g["state"] == "ok" for g in trip["gates"])
    rejected = [g["name"] for g in trip["gates"] if g["state"] in ("rejected", "owner")]
    waiting = [a["name"] for a in trip["agents"] if a["state"] == "owner"]
    share = progress(trip)
    notes = ([f'<span class="pill bad">✗ rejected: {_e(", ".join(rejected))}</span>'] if rejected else []) + \
            ([f'<span class="pill warn">⚠ waiting for you: {_e(", ".join(waiting))}</span>'] if waiting else [])
    return (
        f'<section class="card"><div style="display:flex;justify-content:space-between;align-items:flex-start;gap:16px">'
        f'<div><h2><span class="dot {_tone(trip)}" style="display:inline-block;margin-right:10px"></span>'
        f'<a href="{link}" style="color:inherit;text-decoration:none">{_e(trip["demand"])}</a></h2>'
        f'<div class="meta mono">{_e(trip["trip"] or "no signature yet")} · branch {_e(trip["branch"])}</div></div>'
        f'<a class="theme" style="margin:0;text-decoration:none" href="{link}">Open details →</a></div>'
        + _delivered(trip, base)
        + '<div class="meta" style="margin-top:16px;font-size:13.5px;display:flex;gap:22px;flex-wrap:wrap">' + "".join(
            f'<span title="{label}">{_icon(mark, tone)}<b class="mono">{value}</b></span>' for mark, tone, label, value in (
                ("☑", "info", "tickets", f'{trip["tickets"]["done"]}/{trip["tickets"]["total"]}'),
                ("✚", "info", "adjustments", f'{trip["adjustments"]["done"]}/{trip["adjustments"]["total"]}'),
                ("◆", "gate", "gates", f'{gates_ok if trip["stage"] == "arrival" else 0}/{len(trip["gates"])}'),
                ("↻", "redo", "rework: times a gate rejected", f'{sum(g["rejections"] for g in trip["gates"])}'),
                ("▸", "ok", "open agents", f'{len(trip["agents"])}'))) + "</div>"
        + '<div class="block">' + _steps(trip) + "</div>"
        + f'<div class="block"><div class="overall"><span class="note">progress</span><div class="bar {_tone(trip)}"><i style="width:{share}%"></i></div>'
          f'<b class="mono">{share}%</b><span class="note">{_e(_since(trip, now))}</span></div></div>'
        + (f'<div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:12px">{"".join(notes)}</div>' if notes else "")
        + "</section>")


def _icon(mark, tone):
    return f'<i class="ic {tone}" style="font-style:normal">{mark}</i>'


def _trip(trip, now=0, base=None):
    gates_ok = sum(g["state"] == "ok" for g in trip["gates"])
    rejected = [g["name"] for g in trip["gates"] if g["state"] in ("rejected", "owner")]
    waiting = [a["name"] for a in trip["agents"] if a["state"] == "owner"]
    adjust = trip["adjustments"]
    arrived = trip["stage"] == "arrival"
    rework = sum(g["rejections"] for g in trip["gates"])
    stats = [(_icon("☑", "info") + "tickets", f"{trip['tickets']['done']}/{trip['tickets']['total']}", "", _bar(trip["tickets"]["done"], trip["tickets"]["total"], "info")),
             (_icon("✚", "info") + "adjustments", f"{adjust['done']}/{adjust['total']}", ", ".join(adjust["open"]), _bar(adjust["done"], adjust["total"], "info")),
             (_icon("◆", "gate") + "gates", f"{gates_ok}/{len(trip['gates'])}" if arrived else "—",
              "✗ rejected: " + ", ".join(rejected) if rejected else "",
              _bar(gates_ok if arrived else 0, len(trip["gates"]), "bad" if rejected else "gate")),
             (_icon("↻", "redo") + "rework", f"{rework}×", "times a gate rejected and the work was redone" if rework else "nothing rejected", ""),
             (_icon("▸", "ok") + "agents", str(len(trip["agents"])), "⚠ waiting for you: " + ", ".join(waiting) if waiting else "", "")]
    WORK = {"done": ("done", "ok"), "running": ("running", "info"), "open": ("queued", "mute")}
    work = "".join(
        f'<tr><td class="mono">{_e(w["name"])}</td><td class="note">{"ticket" if w["kind"] == "ticket" else "adjustment"}</td>'
        f'<td><span class="pill {WORK[w["state"]][1]}">{WORK[w["state"]][0]}</span></td>'
        f'<td class="mono note">{_e(w.get("by") or "—")}</td><td class="mono note">{_e(w.get("terminal") or "—")}</td></tr>'
        for w in trip.get("work") or [])
    share = progress(trip)
    rows = "".join(
        f'<tr><td class="mono">{_e(g["name"])}</td><td><span class="pill {GATE[g["state"]][1]}">{GATE[g["state"]][0]}</span></td>'
        f'<td class="mono">{g["rejections"]}/{g["limit"]}</td><td class="mono note">{_e(g["by"])}</td>'
        f'<td class="mono note">{_e(g.get("terminal") or "—")}</td><td class="note">{_e(g["note"])}</td></tr>'
        for g in trip["gates"])
    def door(name):
        # servido pelo estúdio, o botão abre o terminal do agente; como arquivo solto, só dá para mostrar o comando
        if base:
            return (f'<form method="post" action="{base}/open" style="margin:0"><input type="hidden" name="agent" value="{_e(name)}">'
                    f'<input type="hidden" name="back" value="{base}/trip/{_e(trip["demand"])}">'
                    '<button class="theme" style="margin:0">Open terminal</button></form>')
        return f'<span class="note mono">tmux attach -t {_e(name)}</span>'
    agents = "".join(
        f'<div class="agent"><div class="head"><span><span class="note">{ROLE.get(a["role"], "")}</span> '
        f'<b class="mono">{_e(a["name"])}</b> <span class="note mono">{_e(a.get("model", ""))}</span></span>'
        f'<span style="display:flex;gap:10px;align-items:center">{door(a["name"]) if a["state"] != "ended" else ""}'
        f'<span class="pill {AGENT[a["state"]][1]}">{AGENT[a["state"]][0]}</span></span></div>'
        f'<pre class="mono">{_e(chr(10).join(a["tail"]))}</pre></div>' for a in trip["agents"])
    models = trip["models"]
    departed = (f'orchestrator {_e(models["orchestrator"])} · executors {_e(models["executors"] or "by ticket complexity")} · '
                f'reviewers {_e(models["reviewers"] or "the registry default")}') if trip["departed"] else "the train has not left yet"
    return (
        f'<section class="card" id="{_e(trip["demand"])}"><h2><span class="dot {_tone(trip)}" style="display:inline-block;margin-right:10px"></span>'
        f'{_e(trip["demand"])}</h2><div class="meta mono">{_e(trip["trip"] or "no signature yet")} · branch {_e(trip["branch"])}'
        f'{" · this folder" if trip["here"] else " · folder " + _e(trip["folder"])}</div><div class="meta">{departed}</div>'
        + _delivered(trip, base)
        + '<div class="stats">' + "".join(
            f'<div class="stat"><span>{label}</span><b class="mono">{_e(value)}</b>{bar}<small>{_e(sub)}</small></div>'
            for label, value, sub, bar in stats) + "</div>"
        + '<div class="block">' + _steps(trip) + "</div>"
        + f'<div class="block"><div class="overall"><span class="note">progress</span><div class="bar {_tone(trip)}"><i style="width:{share}%"></i></div>'
          f'<b class="mono">{share}%</b><span class="note">{_e(_since(trip, now))}</span></div></div>'
        + _details(trip)
        + ('<h3>PATH</h3><table><tr><th>item</th><th>type</th><th>state</th><th>executor</th><th>terminal</th></tr>' + work + "</table>" if work else "")
        + ('<h3>END GATES</h3><table><tr><th>gate</th><th>state</th><th>rejections</th><th>signed by</th><th>terminal</th><th>last reason</th></tr>'
           + rows + "</table>" if trip["gates"] else "")
        + ("<h3>OPEN AGENTS</h3>" + agents if agents else '<h3>OPEN AGENTS</h3><div class="empty">no terminal open on this trip</div>')
        + "</section>")


def page(snapshot, base=None, only=None, past=None):
    """Servida (`base`), a página é a visão geral, com uma página própria por viagem (`only`). Como arquivo solto,
    sem servidor, tudo vai numa página só."""
    trips = snapshot.get("trips") or []
    nav = "".join(f'<a class="nav" href="{(base + "/trip/" + _e(t["demand"])) if base else "#" + _e(t["demand"])}">'
                  f'<span class="dot {_tone(t)}"></span><span>{_e(t["demand"])}<br><span class="note mono" style="font-size:11.5px">'
                  f'{"this folder" if t["here"] else _e(t["folder"])}</span></span></a>' for t in trips)
    if base:
        nav = f'<a class="nav" href="{base}">Overview</a>' + nav
    fired = "".join(f"<div class='note mono'>{_e(line)}</div>" for line in snapshot.get("fired") or [])
    moment = snapshot.get("at") or int(time.time() * 1000)
    chosen = [t for t in trips if t["demand"] == only]
    if base and past:
        body = _trip(past, moment, base)
    elif base and only and chosen:
        body = _trip(chosen[0], moment, base)
    elif base:
        body = "".join(_summary(t, moment, base) for t in trips)
    else:
        body = "".join(_trip(t, moment, base) for t in trips)
    body = body or '<section class="card empty">No trip in this project right now. A demand starts with /tr:process-plan.</section>'
    stamp = time.strftime("%H:%M:%S", time.localtime((snapshot.get("at") or 0) / 1000 or time.time()))
    owing = snapshot.get("memoryPending") or []
    memory = ('<section class="card"><h3>MEMORY PENDING</h3><div class="note">Delivered and not yet turned into '
              'notes: ' + ", ".join(f'<b class="mono">{_e(d)}</b>' for d in owing) + '. The maestro of that demand runs '
              '<span class="mono">/tr:memory-dream</span>.</div></section>') if owing else ""
    delivered = "".join(
        '<tr><td class="mono">' + (f'<a href="{base}/history/{_e(d["trip"])}" style="color:inherit">{_e(d["demand"])}</a>'
                                   if base and d.get("record") else _e(d["demand"]))
        + f'</td><td class="mono note">{_e(d["trip"])}</td>'
        f'<td class="note">{time.strftime("%Y-%m-%d %H:%M", time.localtime(d["at"] / 1000))}</td>'
        '<td><span class="pill ok">delivered</span></td><td style="text-align:right">' + _forget(d["trip"], base) + '</td></tr>'
        for d in (snapshot.get("delivered") or [])[:50])
    return ("<!doctype html><html lang='en'><head><meta charset='utf-8'><meta http-equiv='refresh' content='5'>"
            f"<meta name='viewport' content='width=device-width,initial-scale=1'><title>FullChico Harness · studio · {_e(snapshot.get('project', ''))}</title>"
            f"<style>{CSS}</style><script>{THEME}</script></head><body><aside><div class='brand'>🚆 FullChico Harness</div><div class='sub'>studio · {_e(snapshot.get('project', ''))}</div>"
            f"<div class='label'>TRIPS</div>{nav or '<div class=\"sub\">none</div>'}"
            + (f"<div class='label' style='margin-top:10px'>{_icon('✓', 'ok')}<b class='mono' style='color:var(--ok)'>{len(snapshot.get('delivered') or [])}</b> DELIVERED</div>" if snapshot.get("delivered") else "") +
            f"<div class='foot'>Each agent is a terminal: open it to watch or to step in.<br>updated at {stamp}<br>"
            "<button class='theme' onclick='flip()'>light / dark</button></div></aside>"
            f"<main>{'' if only or past else memory}{body}"
            + (f"<section class='card'><h3>DELIVERED</h3><table><tr><th>demand</th><th>trip</th><th>delivered at</th><th></th><th></th></tr>"
               f"{delivered}</table></section>" if delivered and not (only or past) else "")
            + (f"<section class='card'><h3>RAILS THAT BLOCKED SOMETHING</h3>{fired}</section>" if fired and not (only or past) else "")
            + "</main></body></html>")
