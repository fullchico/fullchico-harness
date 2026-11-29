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
--ok:#5fd38d;--bad:#ff7b72;--warn:#f2b84b;--info:#8aa4ff}
html[data-theme=light]{color-scheme:light;--bg:#f5f5f3;--panel:#fff;--card:#fff;--line:#e4e2dc;--text:#1d1c1a;
--muted:#77756f;--faint:#a9a7a0;--ok:#1f9d55;--bad:#d1242f;--warn:#b7791f;--info:#3b5bdb}
.theme{border:1px solid var(--line);background:transparent;color:var(--muted);border-radius:9px;padding:5px 10px;font:inherit;font-size:12px;cursor:pointer;margin-top:10px}
.theme:hover{color:var(--text)}
.bar{height:6px;border-radius:999px;background:var(--line);overflow:hidden;margin-top:8px}.bar i{display:block;height:100%;background:var(--c);border-radius:999px}
.overall{display:flex;align-items:center;gap:12px;margin-top:14px}.overall .bar{flex:1;margin:0;height:8px}.overall b{min-width:44px;text-align:right}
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
main{padding:28px;display:flex;flex-direction:column;gap:20px;max-width:1180px}
.card{background:var(--card);border:1px solid var(--line);border-radius:18px;padding:22px}
h2{margin:0;font-size:18px}.meta{color:var(--muted);font-size:12.5px;margin-top:2px}
.steps{display:grid;grid-template-columns:repeat(4,1fr);gap:10px;margin:18px 0}
.step{border:1px solid var(--line);border-radius:12px;padding:10px 12px;color:var(--faint)}
.step b{display:block;color:var(--muted);font-weight:600}.step.done b{color:var(--text)}
.step.now{border-color:var(--info);box-shadow:inset 0 0 0 1px var(--info)}.step.now b{color:var(--info)}
.stats{display:grid;grid-template-columns:repeat(4,1fr);gap:10px;margin-bottom:16px}
.stat{border-left:1px solid var(--line);padding-left:14px}.stat:first-child{border-left:0;padding-left:0}
.stat span{color:var(--muted);font-size:12.5px}.stat b{display:block;font-size:22px}.stat small{color:var(--muted)}
table{width:100%;border-collapse:collapse}th{color:var(--faint);font-weight:500;font-size:12px;text-align:left;padding:6px 8px;border-bottom:1px solid var(--line)}
td{padding:9px 8px;border-bottom:1px solid var(--line);vertical-align:top}tr:last-child td{border-bottom:0}
.pill{display:inline-flex;align-items:center;gap:6px;border:1px solid var(--line);border-radius:999px;padding:2px 10px;font-size:12.5px;color:var(--c)}
.pill:before{content:"";width:6px;height:6px;border-radius:50%;background:var(--c)}
.ok{--c:var(--ok)}.bad{--c:var(--bad)}.warn{--c:var(--warn)}.info{--c:var(--info)}.mute{--c:var(--faint)}
h3{margin:18px 0 8px;font-size:12px;color:var(--faint);letter-spacing:.12em;font-weight:500}
.agent{border:1px solid var(--line);border-radius:12px;padding:10px 12px;margin-bottom:8px}
.agent .head{display:flex;gap:10px;align-items:center;justify-content:space-between}
pre{margin:8px 0 0;color:var(--muted);font-size:12px;white-space:pre-wrap;overflow-wrap:anywhere}
.note{color:var(--muted);font-size:12.5px}.empty{color:var(--muted)}
@media (max-width:820px){body{grid-template-columns:1fr}aside{position:static;height:auto}.steps,.stats{grid-template-columns:1fr 1fr}}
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


def _since(trip, now):
    if not trip.get("departedAt"):
        return ""
    minutes = max(0, int((now - trip["departedAt"]) / 60000))
    return f"left {minutes} min ago" if minutes < 90 else f"left {minutes // 60} h {minutes % 60} min ago"


def _tone(trip):
    if any(a["state"] == "owner" for a in trip["agents"]) or any(g["state"] == "owner" for g in trip["gates"]):
        return "warn"
    return "bad" if any(g["state"] == "rejected" for g in trip["gates"]) else "ok"


def _steps(trip):
    now = {"station": "boarding" if not trip["accepted"] else "departure", "path": "path", "arrival": "arrival"}[trip["stage"]]
    order = [key for key, _ in STAGES]
    text = {"boarding": "accepted" if trip["accepted"] else ("not accepted yet" if trip["planned"] else "no plan yet"),
            "departure": (trip["models"]["orchestrator"] or "left") if trip["departed"] else "not left yet",
            "path": f"tickets {trip['tickets']['done']}/{trip['tickets']['total']}",
            "arrival": f"{sum(g['state'] == 'ok' for g in trip['gates'])}/{len(trip['gates'])} gates" if trip["stage"] == "arrival" else "when the path closes"}
    out = []
    for key, label in STAGES:
        kind = "now" if key == now else ("done" if order.index(key) < order.index(now) else "")
        out.append(f'<div class="step {kind}"><b>{label}</b>{_e(text[key])}</div>')
    return '<div class="steps">' + "".join(out) + "</div>"


def _trip(trip, now=0, base=None):
    gates_ok = sum(g["state"] == "ok" for g in trip["gates"])
    rejected = [g["name"] for g in trip["gates"] if g["state"] in ("rejected", "owner")]
    waiting = [a["name"] for a in trip["agents"] if a["state"] == "owner"]
    adjust = trip["adjustments"]
    arrived = trip["stage"] == "arrival"
    stats = [("tickets", f"{trip['tickets']['done']}/{trip['tickets']['total']}", "", _bar(trip["tickets"]["done"], trip["tickets"]["total"])),
             ("adjustments", f"{adjust['done']}/{adjust['total']}", ", ".join(adjust["open"]), _bar(adjust["done"], adjust["total"], "info")),
             ("gates", f"{gates_ok}/{len(trip['gates'])}" if arrived else "—",
              "rejected: " + ", ".join(rejected) if rejected else "",
              _bar(gates_ok if arrived else 0, len(trip["gates"]), "bad" if rejected else "ok")),
             ("agents", str(len(trip["agents"])), "waiting for you: " + ", ".join(waiting) if waiting else "", "")]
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
        + _steps(trip)
        + f'<div class="overall"><span class="note">progress</span><div class="bar {_tone(trip)}"><i style="width:{share}%"></i></div>'
          f'<b class="mono">{share}%</b><span class="note">{_e(_since(trip, now))}</span></div>'
        + '<div class="stats" style="margin-top:16px">' + "".join(
            f'<div class="stat"><span>{label}</span><b class="mono">{_e(value)}</b>{bar}<small>{_e(sub)}</small></div>'
            for label, value, sub, bar in stats) + "</div>"
        + ('<h3>PATH</h3><table><tr><th>item</th><th>type</th><th>state</th><th>executor</th><th>terminal</th></tr>' + work + "</table>" if work else "")
        + ('<h3>END GATES</h3><table><tr><th>gate</th><th>state</th><th>rejections</th><th>signed by</th><th>terminal</th><th>last reason</th></tr>'
           + rows + "</table>" if trip["gates"] else "")
        + ("<h3>OPEN AGENTS</h3>" + agents if agents else '<h3>OPEN AGENTS</h3><div class="empty">no terminal open on this trip</div>')
        + "</section>")


def page(snapshot, base=None):
    trips = snapshot.get("trips") or []
    nav = "".join(f'<a class="nav" href="#{_e(t["demand"])}"><span class="dot {_tone(t)}"></span>{_e(t["demand"])}</a>' for t in trips)
    fired = "".join(f"<div class='note mono'>{_e(line)}</div>" for line in snapshot.get("fired") or [])
    moment = snapshot.get("at") or int(time.time() * 1000)
    body = "".join(_trip(t, moment, base) for t in trips) or '<section class="card empty">No trip in this project right now. A demand starts with /tr:process-plan.</section>'
    stamp = time.strftime("%H:%M:%S", time.localtime((snapshot.get("at") or 0) / 1000 or time.time()))
    delivered = "".join(
        f'<tr><td class="mono">{_e(d["demand"])}</td><td class="mono note">{_e(d["trip"])}</td>'
        f'<td class="note">{time.strftime("%Y-%m-%d %H:%M", time.localtime(d["at"] / 1000))}</td>'
        '<td><span class="pill ok">delivered</span></td></tr>' for d in snapshot.get("delivered") or [])
    return ("<!doctype html><html lang='en'><head><meta charset='utf-8'><meta http-equiv='refresh' content='5'>"
            f"<meta name='viewport' content='width=device-width,initial-scale=1'><title>FullChico Harness · studio · {_e(snapshot.get('project', ''))}</title>"
            f"<style>{CSS}</style><script>{THEME}</script></head><body><aside><div class='brand'>FullChico Harness</div><div class='sub'>studio · {_e(snapshot.get('project', ''))}</div>"
            f"<div class='label'>TRIPS</div>{nav or '<div class=\"sub\">none</div>'}"
            f"<div class='foot'>Each agent is a terminal: open it to watch or to step in.<br>updated at {stamp}<br>"
            "<button class='theme' onclick='flip()'>light / dark</button></div></aside>"
            f"<main>{body}"
            + (f"<section class='card'><h3 style='margin-top:0'>DELIVERED</h3><table><tr><th>demand</th><th>trip</th><th>delivered at</th><th></th></tr>"
               f"{delivered}</table></section>" if delivered else "")
            + (f"<section class='card'><h3 style='margin-top:0'>RAILS THAT BLOCKED SOMETHING</h3>{fired}</section>" if fired else "")
            + "</main></body></html>")
