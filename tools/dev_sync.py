#!/usr/bin/env python3
"""Liga um projeto ao `fc` desta pasta, sem publicar: `tools/dev-sync <projeto>`.

Para marketplace local, o Claude Code lê o plugin direto da pasta de origem (provado em 2026-12-03: a cópia em
cache é ignorada). Então o dev-sync mantém um marketplace local fixo, `fc-dev` em `~/.claude/fc-dev`, cujo `fc` é um
link para `plugins/fc` deste repositório: toda sessão nova lê o plugin vivo daqui. O dev-sync compila o motor
para `plugins/fc/bin/`, garante o marketplace e instala `fc@fc-dev` no projeto (escopo de projeto; as dependências
vêm pelo caminho nativo), trocando outra instalação de `fc` que o projeto tenha.
"""
import json
import os
import pathlib
import shutil
import subprocess
import sys

SOURCE = pathlib.Path(__file__).resolve().parent.parent
PLUGIN = "fc"
MARKET = "fc-dev"
HOME_DIR = pathlib.Path.home() / ".claude" / MARKET
V5 = ("tr@fullchico", "memory@fullchico")
DEPENDENCY_MARKETS = ["claude-plugins-official", "ponytail", "headroom-marketplace"]


def claude(args, cwd=None):
    run = subprocess.run(["claude", *args], cwd=cwd, capture_output=True, text=True)
    return run.returncode, (run.stdout + run.stderr).strip()


def build():
    """Compila o motor e põe o binário em `plugins/fc/bin/`."""
    motor = SOURCE / "motor/mattloop"
    run = subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=motor, capture_output=True, text=True)
    if run.returncode:
        print(run.stdout + run.stderr, file=sys.stderr)
        return False
    target = SOURCE / "plugins" / PLUGIN / "bin"
    target.mkdir(exist_ok=True)
    shutil.copy2(motor / "target/release/mattloop", target / "mattloop")
    return True


def ensure_market():
    """`~/.claude/fc-dev` com o link para o plugin daqui, registrado no Claude."""
    (HOME_DIR / ".claude-plugin").mkdir(parents=True, exist_ok=True)
    link = HOME_DIR / PLUGIN
    if link.is_symlink() or link.exists():
        link.unlink()
    link.symlink_to(SOURCE / "plugins" / PLUGIN)
    manifest = {
        "name": MARKET,
        "owner": {"name": "FullChico"},
        "description": "FullChico Harness (fc) em desenvolvimento: lê direto do repositório local.",
        "plugins": [{"name": PLUGIN, "source": f"./{PLUGIN}", "description": "FullChico Harness (fc) — desenvolvimento local."}],
        "allowCrossMarketplaceDependenciesOn": DEPENDENCY_MARKETS,
    }
    (HOME_DIR / ".claude-plugin/marketplace.json").write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n")
    code, out = claude(["plugin", "marketplace", "update", MARKET])
    if code:
        code, out = claude(["plugin", "marketplace", "add", str(HOME_DIR)])
    if code:
        print(f"dev-sync: não registrei o marketplace {MARKET}: {out}", file=sys.stderr)
    return code == 0


def project_plugins(project):
    """As chaves `enabledPlugins` ligadas nas settings do projeto."""
    on = []
    for name in ("settings.json", "settings.local.json"):
        try:
            enabled = json.loads((project / ".claude" / name).read_text()).get("enabledPlugins", {})
        except (OSError, ValueError):
            continue
        on += [k for k, v in enabled.items() if v and k not in on]
    return on


def main(argv):
    if len(argv) != 1:
        print("uso: tools/dev-sync <pasta do projeto>", file=sys.stderr)
        return 2
    project = pathlib.Path(argv[0]).expanduser().resolve()
    if not (project / ".git").exists():
        print(f"dev-sync: {project} não é um repositório git.", file=sys.stderr)
        return 2
    if not build() or not ensure_market():
        return 1
    wanted = f"{PLUGIN}@{MARKET}"
    for key in project_plugins(project):
        if key.split("@")[0] == PLUGIN and key != wanted:
            code, out = claude(["plugin", "uninstall", key, "--scope", "project"], cwd=project)
            print(f"trocado: {key} saiu do projeto" if code == 0 else f"aviso: não tirei {key}: {out}")
    if wanted not in project_plugins(project):
        code, out = claude(["plugin", "install", wanted, "--scope", "project"], cwd=project)
        if code:
            print(f"dev-sync: não instalei {wanted}: {out}", file=sys.stderr)
            return 1
        print(f"instalado: {wanted} (escopo de projeto)")
    for key in project_plugins(project):
        if key in V5:
            print(f"aviso: {key} ainda está ligado neste projeto; os ganchos da v5 rodam junto com o {PLUGIN}.",
                  file=sys.stderr)
    commit = subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=SOURCE, capture_output=True,
                            text=True).stdout.strip()
    print(f"dev-sync: {project} lê o {PLUGIN} vivo de {SOURCE / 'plugins' / PLUGIN} (commit {commit}); "
          f"abra uma sessão nova lá.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
