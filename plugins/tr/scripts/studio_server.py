#!/usr/bin/env python3
"""O estúdio servido nesta máquina: a página viva das viagens e, a um clique, o terminal de um agente.

Só escuta em 127.0.0.1 e atrás de um segredo no caminho (outra página aberta no navegador não o conhece). A única
ação que aceita é abrir uma janela de terminal num agente DESTE repositório, pelo nome que o próprio tmux lista:
nunca roda um comando que veio do pedido. Sai sozinho depois de meia hora sem ninguém olhando."""
import json
import os
import secrets
import subprocess
import sys
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, HTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import studio_page  # noqa: E402
import watch_cli  # noqa: E402

IDLE = 1800  # segundos sem pedido até o servidor sair


def state_file(root):
    return os.path.join(root, ".harness-run", "studio.json")


def open_window(name):
    """Abre uma janela de terminal dentro do terminal do agente. Devolve se conseguiu."""
    command = f"tmux attach -t {name}"  # `name` já foi conferido contra a lista do tmux: só letras, dígitos, - e _
    if sys.platform == "darwin":
        run = subprocess.run(["osascript", "-e", f'tell application "Terminal" to do script "{command}"',
                              "-e", 'tell application "Terminal" to activate'], capture_output=True)
        return run.returncode == 0
    for emulator in ("x-terminal-emulator", "gnome-terminal", "konsole", "xterm"):
        if subprocess.run(["sh", "-c", f"command -v {emulator}"], capture_output=True).returncode == 0:
            subprocess.Popen([emulator, "-e", command], start_new_session=True)
            return True
    return False


def handler(root, token, touch):
    class Studio(BaseHTTPRequestHandler):
        def log_message(self, *args):  # sem ruído no terminal de quem abriu
            pass

        def _send(self, code, body="", kind="text/html; charset=utf-8", headers=()):
            data = body.encode("utf-8")
            self.send_response(code)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(data)))
            self.send_header("Cache-Control", "no-store")
            for key, value in headers:
                self.send_header(key, value)
            self.end_headers()
            self.wfile.write(data)

        def do_GET(self):
            touch()
            path = self.path.rstrip("/")
            if path.startswith(f"/{token}/history/"):
                import tasks
                past = tasks.delivery(root, urllib.parse.unquote(path[len(f"/{token}/history/"):]))
                if not past:
                    return self._send(303, headers=[("Location", f"/{token}")])
                return self._send(200, studio_page.page(watch_cli.snapshot(root), base=f"/{token}", past=past))
            if path != f"/{token}" and not path.startswith(f"/{token}/trip/"):
                return self._send(404, "not found", "text/plain")
            data = watch_cli.snapshot(root)
            only = urllib.parse.unquote(path[len(f"/{token}/trip/"):]) if path != f"/{token}" else None
            if only and only not in [t["demand"] for t in data["trips"]]:
                return self._send(303, headers=[("Location", f"/{token}")])  # a viagem acabou ou nunca existiu: volta à visão geral
            self._send(200, studio_page.page(data, base=f"/{token}", only=only))

        def do_POST(self):
            touch()
            if self.path not in (f"/{token}/open", f"/{token}/forget"):
                return self._send(404, "not found", "text/plain")
            size = min(int(self.headers.get("Content-Length") or 0), 2048)
            form = urllib.parse.parse_qs(self.rfile.read(size).decode("utf-8", "replace"))
            if self.path == f"/{token}/forget":  # o dono apaga uma entrega do histórico (a página confirma antes)
                import tasks
                tasks.forget_delivery(root, (form.get("trip") or [""])[0])
                return self._send(303, headers=[("Location", f"/{token}")])
            name, back = (form.get("agent") or [""])[0], (form.get("back") or [""])[0]
            if name in watch_cli.sessions(root):  # só um agente deste repositório, pelo nome que o tmux dá
                open_window(name)
            # volta para a página de onde veio, se ela é desta casa; senão, para a visão geral
            home = f"/{token}"
            self._send(303, headers=[("Location", back if back.startswith(home + "/trip/") and "\n" not in back and "\r" not in back else home)])
    return Studio


def serve(root):
    token, last = secrets.token_urlsafe(18), [time.time()]
    server = HTTPServer(("127.0.0.1", 0), handler(root, token, lambda: last.__setitem__(0, time.time())))
    server.timeout = 30
    os.makedirs(os.path.dirname(state_file(root)), exist_ok=True)
    with open(state_file(root), "w", encoding="utf-8") as stream:
        json.dump({"port": server.server_address[1], "token": token, "pid": os.getpid()}, stream)
    while time.time() - last[0] < IDLE:
        server.handle_request()
    try:
        os.remove(state_file(root))
    except OSError:
        pass
    return 0


def url(root):
    """O endereço do estúdio se o servidor está de pé, ou None."""
    import urllib.request
    try:
        with open(state_file(root), encoding="utf-8") as stream:
            data = json.load(stream)
        address = f"http://127.0.0.1:{data['port']}/{data['token']}"
        with urllib.request.urlopen(address, timeout=3) as answer:
            return address if answer.status == 200 else None
    except Exception:
        return None


def start(root, show=True):
    """Garante o servidor de pé e devolve o endereço; com `show`, abre no navegador."""
    address = url(root)
    if not address:
        subprocess.Popen([sys.executable, "-I", os.path.abspath(__file__), "--serve", root], start_new_session=True,
                         stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(40):
            time.sleep(0.25)
            address = url(root)
            if address:
                break
    if address and show:
        subprocess.run(["open" if sys.platform == "darwin" else "xdg-open", address], capture_output=True)
    return address


if __name__ == "__main__":
    if sys.argv[1:2] == ["--serve"]:
        sys.exit(serve(sys.argv[2]))
    found = start(os.path.realpath("."), show="--no-open" not in sys.argv)
    print(found or "o estúdio não subiu")
    sys.exit(0 if found else 1)
