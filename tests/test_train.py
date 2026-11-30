"""O trem: auditoria só na chegada; o trem de ajuste revalida só o que reprovou."""
import json
import os
import pathlib
import sys
import unittest
import unittest.mock

from tests.helpers import ROOT, accept, commit_all, make_repo
sys.path.insert(0, str(ROOT / "plugins/tr/scripts"))
import certs  # noqa: E402
import registry  # noqa: E402
import tasks  # noqa: E402

GATES = {"quality": {"stage": "end", "signs": "command", "command": "true"},
         "bugs": {"stage": "end", "signs": "agent", "agent": "tr:bug-hunter"}}


def subprocess_run(command, cwd):
    import subprocess
    return subprocess.run(command, cwd=cwd, capture_output=True, text=True)


class Base(unittest.TestCase):
    def setUp(self):
        self.repo = make_repo()
        self.root = str(self.repo)
        (self.repo / ".claude").mkdir()
        (self.repo / ".claude/harness.json").write_text(json.dumps({"gates": GATES}))
        (self.repo / ".claude/current-demand").write_text("pedido\n")
        spec = self.repo / "docs/specs/pedido"
        (spec / "issues").mkdir(parents=True)
        (spec / "spec.md").write_text("# Pedido\n\nCritério: somar.\n")
        self.ticket = spec / "issues/01-soma.md"
        self.ticket.write_text("# 01\n\nStatus: open\nBlocked by: none\nStart: none\nGates: none\nFiles: src/**\n")
        (self.repo / "src").mkdir()
        (self.repo / "src/soma.py").write_text("def soma(a, b): return a + b\n")
        commit_all(self.repo, "feat: soma")
        accept(self.repo)

    def certify(self, name, verdict="APPROVED"):
        gate = GATES[name]
        certs.certify(self.root, name, registry.stamp_key(self.root, gate), verdict, registry.responsible(gate), name)

    def ok(self, name):
        return registry.satisfied(self.root, name, registry.load(self.root))

    def adjust(self, status, files="src/**"):
        folder = self.repo / "docs/specs/pedido/progress"
        folder.mkdir(exist_ok=True)
        (folder / "adjust-01-bugs.md").write_text(
            f"# Ajuste 01: o bugs reprovou\n\nStatus: {status}\nGates: bugs\nFiles: {files}\n")
        commit_all(self.repo, f"chore: ajuste {status}")



class TrainTest(Base):
    def test_the_audit_waits_for_the_train_and_the_adjustment_round_reruns_only_what_failed(self):
        self.assertEqual(tasks.open_work(self.root), ["docs/specs/pedido/issues/01-soma.md"], "o trem não chegou")
        self.ticket.write_text(self.ticket.read_text().replace("Status: open", "Status: done"))
        commit_all(self.repo, "chore: chegou")
        self.assertEqual(tasks.open_work(self.root), [])
        self.certify("quality")
        self.certify("bugs")
        self.certify("bugs", "REJECTED")  # a chegada reprovou o bugs
        self.assertFalse(self.ok("bugs"))
        self.adjust("open")
        self.assertTrue(certs.accepted(self.root), "o ajuste é andamento: o aceite do dono continua")
        self.assertEqual(tasks.open_work(self.root), ["docs/specs/pedido/progress/adjust-01-bugs.md"])
        (self.repo / "src/soma.py").write_text("def soma(a, b):\n    return int(a) + int(b)\n")
        self.adjust("done")
        self.assertFalse(self.ok("quality"), "o código mudou: o quality roda de novo")
        self.assertFalse(self.ok("bugs"), "quem reprovou revalida")

    def test_the_frontier_advances_on_integrated_tickets_without_end_certificates(self):
        """Na viagem não roda portão de fim: o ticket integrado já libera quem depende dele."""
        second = self.repo / "docs/specs/pedido/issues/02-subtrai.md"
        second.write_text("# 02\n\nStatus: open\nBlocked by: 01\nStart: none\nGates: none\nFiles: lib/**\n")
        commit_all(self.repo, "docs: ticket 02")
        accept(self.repo)
        reg = registry.load(self.root)
        self.assertEqual(tasks.audit(self.root, reg)[1], ["docs/specs/pedido/issues/01-soma.md"])
        self.ticket.write_text(self.ticket.read_text().replace("Status: open", "Status: done"))
        commit_all(self.repo, "chore: 01 integrado")
        problems, ready = tasks.audit(self.root, reg)
        self.assertEqual(ready, ["docs/specs/pedido/issues/02-subtrai.md"], "sem certificado de fim, o 02 já pode sair")
        self.assertTrue(any("falta carimbo `quality`" in p for p in problems), "a entrega continua exigindo")

    def test_the_arrival_balance_says_what_arrived_and_what_failed(self):
        import balance_cli
        self.ticket.write_text(self.ticket.read_text().replace("Status: open", "Status: done"))
        commit_all(self.repo, "chore: chegou")
        self.certify("quality")
        self.certify("bugs", "REJECTED")
        text = balance_cli.balance(self.root)
        self.assertIn("ticket `01-soma.md`: done", text)
        self.assertIn("`quality`: certificado", text)
        self.assertIn("`bugs`: reprovado: bugs (reprovações: 1/3)", text)

    def test_an_approval_rides_the_adjustment_round_only_inside_what_it_declared(self):
        self.ticket.write_text(self.ticket.read_text().replace("Status: open", "Status: done"))
        commit_all(self.repo, "chore: chegou")
        self.certify("bugs")
        self.adjust("open")
        (self.repo / "src/soma.py").write_text("def soma(a, b):\n    return a + b  # ajuste\n")
        self.adjust("done")
        self.assertTrue(self.ok("bugs"), "a aprovação segue: o ajuste ficou nos arquivos que declarou")
        (self.repo / "outro.py").write_text("x = 1\n")
        commit_all(self.repo, "feat: fora do declarado")
        self.assertFalse(self.ok("bugs"), "mudou fora do declarado: a aprovação cai")

    def test_squashing_the_history_erases_the_signatures(self):
        import subprocess
        from tests.helpers import git
        self.ticket.write_text(self.ticket.read_text().replace("Status: open", "Status: done"))
        base = commit_all(self.repo, "chore: chegou")
        self.certify("bugs")
        self.adjust("done")
        self.assertTrue(self.ok("bugs"))
        import os
        out = subprocess.run([sys.executable, str(ROOT / "plugins/tr/scripts/guard.py")], capture_output=True, text=True,
                             input=json.dumps({"hook_event_name": "PreToolUse", "tool_name": "Bash", "cwd": self.root,
                                               "tool_input": {"command": f"git reset --soft {base} && git commit -m x"}}),
                             env=dict(os.environ, CLAUDE_PROJECT_DIR=self.root)).stdout
        self.assertIn("assinatura protegida", out, "o guard barra reescrever por cima do certificado")
        git(self.repo, "reset", "--soft", base)   # e mesmo que alguém reescreva por fora do agente...
        git(self.repo, "commit", "-q", "-m", "feat: tudo junto")
        self.assertFalse(self.ok("bugs"), "...a linha sem o commit do responsável não vale, nem de carona")

    def test_an_approval_does_not_ride_a_changed_criterion(self):
        self.ticket.write_text(self.ticket.read_text().replace("Status: open", "Status: done"))
        commit_all(self.repo, "chore: chegou")
        self.certify("bugs")
        self.adjust("done")
        spec = self.repo / "docs/specs/pedido/spec.md"
        spec.write_text(spec.read_text().replace("somar", "somar e subtrair"))
        commit_all(self.repo, "docs: critério novo")
        self.assertFalse(self.ok("bugs"))


class MaestroTest(Base):
    def run_cli(self, *args, path=None):
        import os
        import subprocess
        env = dict(os.environ, PATH=path or os.environ["PATH"])
        return subprocess.run([str(ROOT / "plugins/tr/bin/tr-harness"), "orchestrate", *args], cwd=self.root,
                              capture_output=True, text=True, env=env)

    def test_the_train_does_not_leave_without_the_three_models_of_the_wave(self):
        from tests.helpers import _tmpdir, fake_claude
        fake = fake_claude(_tmpdir())
        path = f"{fake}:{os.environ['PATH']}"
        out = self.run_cli("--agent", "claude", "--model", "sonnet", path=path)
        self.assertEqual(out.returncode, 2)
        self.assertIn("AskUserQuestion", out.stderr, "sem os três modelos, o comando manda perguntar ao dono")
        self.assertFalse((fake / "tmux-calls").exists(), "nenhum terminal foi aberto")
        ok = self.run_cli("--model", "sonnet", "--executors", "auto", "--reviewers", "claude:sonnet", path=path)
        self.assertEqual(ok.returncode, 0, ok.stderr)

    def test_an_executor_on_another_cli_opens_in_its_own_terminal(self):
        import subprocess
        from tests.helpers import _tmpdir, fake_claude
        fake = fake_claude(_tmpdir())
        reg = json.loads((self.repo / ".claude/harness.json").read_text())
        reg["models"] = {"execution": {"cli": "codex", "model": "terra"}}
        (self.repo / ".claude/harness.json").write_text(json.dumps(reg))
        env = dict(os.environ, PATH=f"{fake}:{os.environ['PATH']}")
        cli = [str(ROOT / "plugins/tr/bin/tr-harness"), "models"]
        out = subprocess.run([*cli, "run", "execution", "--ticket", "docs/specs/pedido/issues/01-soma.md",
                              "--prompt", "siga a spec", "--detach"], cwd=self.root, capture_output=True, text=True, env=env)
        self.assertEqual(out.returncode, 0, out.stderr)
        run = json.loads(out.stdout)
        call = (fake / "tmux-calls").read_text()
        self.assertIn("new-session -d -s " + run["terminal"], call)
        self.assertIn("FULLCHICO_ROLE=execution", call, "o hook reconhece o executor pelo ambiente do terminal")
        self.assertIn("codex --model", call)
        # o terminal fechou sem relato: é bloqueio, não motivo para trocar de executor
        gone = subprocess.run([*cli, "wait", run["id"]], cwd=self.root, capture_output=True, text=True, env=env)
        self.assertEqual(gone.returncode, 1)
        self.assertIn("não troque de executor", gone.stderr)
        # com o relato gravado, a espera volta com ele
        report = next((self.repo / ".git/harness-runs" / run["id"]).glob("dispatch.json"))
        (self.repo / json.loads(report.read_text())["report"]).write_text("DONE\nfeito\n")
        # um executor Codex cujos hooks do tr não rodaram trabalhou sem trilho: o relato não conta
        blind = subprocess.run([*cli, "wait", run["id"]], cwd=self.root, capture_output=True, text=True, env=env)
        self.assertNotEqual(blind.returncode, 0)
        self.assertIn("hooks do tr não rodaram", blind.stdout + blind.stderr)
        (report.parent / "hooks-alive").touch()  # o hook do tr deixa este sinal a cada chamada de ferramenta
        (self.repo / json.loads(report.read_text())["report"]).write_text("DONE\nfeito\n")
        done = subprocess.run([*cli, "wait", run["id"]], cwd=self.root, capture_output=True, text=True, env=env)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("feito", done.stdout)

    def test_two_trains_keep_their_own_coordination_state(self):
        """Dois worktrees do mesmo repositório, uma demanda em cada: vagas, quadro, orquestrador e aprovações à parte."""
        import subprocess
        import registry
        import tasks
        other = str(self.repo.parent / "outra")
        subprocess.run(["git", "worktree", "add", "-q", "-b", "outra", other], cwd=self.root, check=True)
        (self.repo.parent / "outra/.claude/current-demand").write_text("outra\n")
        self.assertNotEqual(tasks.coordination(self.root, "orchestrator.json"), tasks.coordination(other, "orchestrator.json"))
        self.assertTrue(tasks.coordination(self.root, "x").startswith(os.path.dirname(os.path.dirname(tasks.coordination(other, "x")))),
                        "o repositório é o mesmo; só a pasta da demanda muda")
        tasks.start_executor(self.root, "docs/specs/pedido/issues/01-soma.md")
        tasks._save_in_flight(other, {})  # o outro trem grava o quadro dele
        self.assertIn("docs/specs/pedido/issues/01-soma.md", tasks._in_flight(self.root), "um trem não apaga a vaga do outro")
        registry.grant_owner(self.root, "gates --accept")
        self.assertTrue(registry.owner_pending(self.root, "gates --accept"))
        self.assertFalse(registry.owner_pending(other, "gates --accept"), "a aprovação vale na demanda em que foi dada")

    def test_demand_open_creates_a_child_worktree_and_the_parent_watches_it(self):
        import subprocess
        subprocess.run(["git", "checkout", "-q", "-b", "time/pedido"], cwd=self.root, check=True)
        cli = [str(ROOT / "plugins/tr/bin/tr-harness")]
        self.assertEqual(subprocess.run([*cli, "demand", "open", "Nome Ruim"], cwd=self.root, capture_output=True).returncode, 2)
        out = subprocess.run([*cli, "demand", "open", "fatia-2"], cwd=self.root, capture_output=True, text=True)
        self.assertEqual(out.returncode, 0, out.stderr)
        child = self.repo.parent / "fatia-2"
        self.assertEqual((child / ".claude/current-demand").read_text().strip(), "fatia-2", "a filha nasce com o ponteiro dela")
        from tests.helpers import git
        self.assertEqual(git(child, "branch", "--show-current"), "time/fatia-2", "nasce da branch do pai, com o prefixo dele")
        self.assertIn("EnterWorktree", out.stdout)
        self.assertEqual(subprocess.run([*cli, "demand", "path", "fatia-2"], cwd=self.root, capture_output=True,
                                        text=True).stdout.strip(), os.path.realpath(child))
        status = subprocess.run([*cli, "--demand", "fatia-2", "status"], cwd=self.root, capture_output=True, text=True)
        self.assertEqual(status.returncode, 0, status.stderr)
        refused = subprocess.run([*cli, "--demand", "fatia-2", "gates", "--accept"], cwd=self.root, capture_output=True, text=True)
        self.assertEqual(refused.returncode, 2, "o que escreve roda de dentro da pasta da demanda")
        self.assertIn("fatia-2", subprocess.run([*cli, "demand", "list"], cwd=self.root, capture_output=True, text=True).stdout)

    def test_the_maestro_dispatching_the_orchestrator_subagent_is_not_an_executor(self):
        self.hook = lambda script, payload: RescueTest.hook(self, script, payload)
        job = {"subagent_type": "tr:orchestrator", "prompt": "Conduza docs/specs/pedido/issues/01-soma.md",
               "run_in_background": True}
        out = self.hook("guard.py", {"hook_event_name": "PreToolUse", "tool_name": "Agent", "tool_input": job}).stdout
        self.assertNotIn("worktree", out, "o orquestrador coordena na pasta da demanda, não num worktree de executor")

    def test_the_maestro_hands_the_accepted_demand_to_an_orchestrator_in_its_own_terminal(self):
        from tests.helpers import _tmpdir, fake_claude
        import tasks
        fake = fake_claude(_tmpdir())
        path = f"{fake}:{os.environ['PATH']}"
        out = self.run_cli("--agent", "codex", "--model", "sol", "--executors", "claude:haiku", "--reviewers",
                           "claude:sonnet", path=path)
        self.assertEqual(out.returncode, 0, out.stderr)
        call = (fake / "tmux-calls").read_text()
        self.assertIn("new-session -d -s orq-pedido-sol", call, "o nome diz papel, demanda e modelo")
        self.assertIn("TR_ROLE=orchestrator", call)
        self.assertRegex(call, r"codex --model \S*sol ", "o apelido vira o id mais novo que esta máquina conhece")
        self.assertIn("embarque - `quality`", out.stdout, "cada verificador de comando roda uma vez antes da partida")
        self.assertEqual(tasks.run_model(self.root, "executors"), ("claude", "haiku"), "a escolha é da demanda")
        self.assertEqual(registry.ticket_model(self.root, "docs/specs/pedido/issues/01-soma.md"), "haiku")
        self.assertNotIn("models", json.loads((self.repo / ".claude/harness.json").read_text()), "o registro não muda")
        brief = open(tasks.coordination(self.root, "orchestrator-brief.md")).read()
        self.assertIn("report done", brief)
        self.assertIn("docs/specs/pedido/issues/01-soma.md", brief)
        from tests.helpers import git
        self.assertEqual(git(self.repo, "status", "--porcelain"), "", "a partida não suja a árvore")
        # a espera do maestro: sem relato e com o terminal fechado, avisa; com o relato, devolve o que voltou
        self.assertEqual(self.run_cli("--wait", "--seconds", "1", path=path).returncode, 1)
        rep = subprocess_run([str(ROOT / "plugins/tr/bin/tr-harness"), "report", "blocked", "falta o banco"], self.root)
        self.assertEqual(rep.returncode, 0, rep.stderr)
        got = self.run_cli("--wait", "--seconds", "1", path=path)
        self.assertEqual(got.returncode, 0, got.stderr)
        self.assertIn("BLOCKED", got.stdout)
        self.assertIn("falta o banco", got.stdout)
        self.assertIn("gate delivery (computed now)", got.stdout, "o relato não é só a palavra de quem conduz")

    def test_boarding_warns_about_tickets_of_one_wave_sharing_a_file(self):
        import orchestrate_cli
        issues = self.repo / "docs/specs/pedido/issues"
        (issues / "02-a.md").write_text("# 02\n\nStatus: open\nBlocked by: 01\nFiles: src/a.py, src/app.py\n")
        (issues / "03-b.md").write_text("# 03\n\nStatus: open\nBlocked by: 01\nFiles: src/b.py, src/app.py\n")
        (issues / "04-c.md").write_text("# 04\n\nStatus: open\nBlocked by: 03\nFiles: src/c.py, src/app.py\n")
        lines = orchestrate_cli.shared_files(self.root)
        self.assertEqual(len(lines), 2, lines)  # 02 com 03, e 02 com 04; o 04 espera o 03
        self.assertIn("src/app.py", lines[0])

    def test_several_executor_models_take_turns(self):
        import tasks
        tasks.run_choice(self.root, {"executors": "claude:haiku, codex:terra"})
        self.assertEqual([tasks.next_executor(self.root) for _ in range(3)],
                         [("claude", "haiku"), ("codex", "terra"), ("claude", "haiku")])
        tasks.run_choice(self.root, {"executors": "claude:sonnet"})
        self.assertEqual(tasks.next_executor(self.root), ("claude", "sonnet"))

    def test_integration_keeps_the_seat_when_the_merge_does_not_enter(self):
        """Caso real: um merge pela metade de outra partida fez os merges falharem, e as branches foram apagadas."""
        import models_cli
        from tests.helpers import git
        seat = self.repo / ".claude/worktrees/tr-seat-1"
        git(self.repo, "worktree", "add", "-q", "-b", "tr-exec-aaaa1111", str(seat))
        (seat / "novo.md").write_text("trabalho do executor, sem commit\n")
        folder = os.path.join(models_cli._state_dir(self.root), "20260101T000000Z-aaaa1111")
        os.makedirs(folder)
        with open(os.path.join(folder, "dispatch.json"), "w") as stream:
            json.dump({"worktree": str(seat), "branch": "tr-exec-aaaa1111", "session": "x"}, stream)
        git_dir = git(self.repo, "rev-parse", "--absolute-git-dir")
        open(os.path.join(git_dir, "MERGE_HEAD"), "w").write(git(self.repo, "rev-parse", "HEAD") + "\n")
        self.assertEqual(models_cli.integrate(self.root, ["20260101T000000Z-aaaa1111"]), 1)
        self.assertTrue(seat.is_dir(), "com um merge pela metade, nada é desmontado")
        self.assertEqual(self.run_cli("--model", "sonnet", "--executors", "auto", "--reviewers", "claude:sonnet").returncode, 1,
                         "e o trem não parte")
        os.remove(os.path.join(git_dir, "MERGE_HEAD"))
        self.assertEqual(models_cli.integrate(self.root, ["20260101T000000Z-aaaa1111"]), 0)
        self.assertTrue((self.repo / "novo.md").is_file(), "o trabalho sem commit do executor entrou")
        self.assertFalse(seat.exists())
        self.assertNotIn("tr-exec-aaaa1111", git(self.repo, "branch"))

    def test_a_boxed_executor_asks_and_the_orchestrator_grants_or_refuses(self):
        """O peixe fica na caixa: o que ela nega, ele pede a quem o coordena, e o dono não é interrompido."""
        from unittest import mock
        import models_cli
        import terminal
        seat = self.repo / ".claude/worktrees/tr-seat-9"
        (seat / ".harness-run").mkdir(parents=True)
        asking = seat / ".harness-run/request-bbbb2222.md"
        folder = os.path.join(models_cli._state_dir(self.root), "20260101T000000Z-bbbb2222")
        os.makedirs(folder)
        with open(os.path.join(folder, "dispatch.json"), "w") as stream:
            json.dump({"worktree": str(seat), "branch": "tr-exec-bbbb2222", "session": "exec-x", "request": str(asking),
                       "report": str(seat / ".harness-run/executor-bbbb2222.md")}, stream)
        run, told = "20260101T000000Z-bbbb2222", []
        with mock.patch.object(terminal, "alive", return_value=True), \
                mock.patch.object(terminal, "tell", side_effect=lambda session, text: told.append(text)):
            asking.write_text("RUN: touch instalado.txt\nthe sandbox has no network\n")
            state, text = models_cli._terminal_state(self.root, run, folder)
            self.assertEqual(state, "request")
            self.assertIn("touch instalado.txt", text)
            self.assertEqual(models_cli._terminal_wait(self.root, [run], 5), 6, "volta a quem coordena, sem virar bloqueio do dono")
            self.assertEqual(models_cli.answer_request(self.root, run, True), 0)
            self.assertTrue((seat / "instalado.txt").is_file(), "o comando rodou na vaga do executor")
            self.assertFalse(asking.exists())
            self.assertIn("exit 0", told[-1])
            asking.write_text("RUN: git push origin HEAD\nwant to publish\n")
            self.assertEqual(models_cli.answer_request(self.root, run, True), 1, "o que sai do projeto não se concede")
            self.assertTrue(asking.exists())
            self.assertEqual(models_cli.answer_request(self.root, run, False, "not part of the ticket"), 0)
            self.assertIn("Refused", told[-1])
            asking.write_text("RUN: true\n")
            with mock.patch.dict(os.environ, {"FULLCHICO_ROLE": "execution"}):
                self.assertEqual(models_cli.answer_request(self.root, run, True), 1, "o executor não concede a si mesmo")
        payload = json.dumps({"hook_event_name": "Stop", "cwd": str(seat)})
        script = [sys.executable, str(ROOT / "plugins/tr/scripts/delivery_stop.py")]
        env = dict(os.environ, TR_REPORT=str(seat / ".harness-run/executor-bbbb2222.md"), TR_REQUEST=str(asking))
        import subprocess
        self.assertEqual(subprocess.run(script, input=payload, capture_output=True, text=True, env=env).stdout.strip(), "",
                         "com pedido aberto, parar é esperar a resposta")
        asking.unlink()
        self.assertIn("block", subprocess.run(script, input=payload, capture_output=True, text=True, env=env).stdout)

    def test_no_executor_leaves_while_the_criterion_is_not_accepted(self):
        """Caso real: o orquestrador ampliou os Files de um ticket e despachou antes de o dono aceitar."""
        import models_cli
        ticket = self.repo / "docs/specs/pedido/issues/01-soma.md"
        ticket.write_text(ticket.read_text().replace("Files:", "Files: src/**,"))
        with self.assertRaises(ValueError) as error:
            models_cli.terminal_execute(self.root, "faça", "docs/specs/pedido/issues/01-soma.md")
        self.assertIn("aceite", str(error.exception))

    def test_a_missing_env_file_means_the_gate_does_not_run(self):
        import orchestrate_cli
        reg = {"gates": {"e2e": {"stage": "end", "signs": "command", "command": "echo 'node: .env: not found' >&2; exit 9"},
                         "lint": {"stage": "start", "signs": "command", "command": "true"}}}
        self.assertIn("DOES NOT RUN", orchestrate_cli.preflight(self.root, reg)[0])
        self.assertEqual(len(orchestrate_cli.preflight(self.root, reg)), 1)
        self.assertEqual(len(orchestrate_cli.preflight(self.root, reg, every=True)), 2)

    def test_a_codex_orchestrator_opens_with_the_newest_id_of_the_alias(self):
        """Caso real: `--agent codex --model sol` abriu o Codex com `sol`, que ele recusa, e o trem ficou parado."""
        from unittest import mock
        from tests.helpers import _tmpdir, fake_claude
        import models_cli
        import orchestrate_cli
        import terminal
        opened = []
        with mock.patch.object(models_cli, "_codex_newest", return_value="gpt-9.9-sol"), \
                mock.patch.object(terminal, "executable", return_value="tmux"), \
                mock.patch.object(terminal, "open_agent", side_effect=lambda *a, **k: opened.append(a)), \
                mock.patch.object(orchestrate_cli, "preflight", return_value=[]), \
                mock.patch.object(os, "getcwd", return_value=self.root):
            code = orchestrate_cli.main(["--agent", "codex", "--model", "sol", "--executors", "codex:terra", "--reviewers", "codex:terra"])
        self.assertEqual(code, 0)
        self.assertEqual(opened[0][3], "gpt-9.9-sol")
        self.assertIsNotNone(terminal.waiting_on_human("■ The 'sol' model is not supported when using Codex with a ChatGPT account."))

    def test_the_orchestrator_cannot_stop_without_reporting(self):
        import subprocess
        payload = json.dumps({"hook_event_name": "Stop", "cwd": self.root, "last_assistant_message": "pronto"})
        script = [sys.executable, str(ROOT / "plugins/tr/scripts/delivery_stop.py")]
        quiet = subprocess.run(script, input=payload, capture_output=True, text=True, env=dict(os.environ, TR_ROLE=""))
        self.assertEqual(quiet.stdout.strip(), "", "a sessão do maestro não é cobrada")
        held = subprocess.run(script, input=payload, capture_output=True, text=True, env=dict(os.environ, TR_ROLE="orchestrator"))
        self.assertEqual(json.loads(held.stdout)["decision"], "block")
        import tasks
        tasks.start_executor(self.root, "docs/specs/pedido/issues/01-soma.md")
        waiting = subprocess.run(script, input=payload, capture_output=True, text=True, env=dict(os.environ, TR_ROLE="orchestrator"))
        self.assertEqual(waiting.stdout.strip(), "", "com executor em voo, ele está esperando o aviso: não é cobrado")
        tasks.finish_executor(self.root, "docs/specs/pedido/issues/01-soma.md")
        (self.repo / ".harness-run").mkdir(exist_ok=True)
        (self.repo / ".harness-run/report.md").write_text("DONE\n")
        free = subprocess.run(script, input=payload, capture_output=True, text=True, env=dict(os.environ, TR_ROLE="orchestrator"))
        self.assertEqual(free.stdout.strip(), "")


class StudioServerTest(Base):
    def test_the_studio_opens_only_the_terminal_of_an_agent_of_this_repository(self):
        """O clique na página abre o terminal do agente. O servidor só escuta nesta máquina, atrás de um segredo,
        e a única ação é abrir o terminal de um agente que o tmux lista para este repositório."""
        import threading
        import urllib.error
        import urllib.request
        from http.server import HTTPServer
        from unittest import mock
        import studio_server
        import watch_cli
        opened = []
        server = HTTPServer(("127.0.0.1", 0), studio_server.handler(self.root, "segredo", lambda: None))
        self.addCleanup(server.server_close)
        base = f"http://127.0.0.1:{server.server_address[1]}"

        def call(path, data=None):
            worker = threading.Thread(target=server.handle_request)
            worker.start()
            try:
                request = urllib.request.Request(base + path, data=data, method="POST" if data is not None else "GET")
                opener = urllib.request.build_opener(type("NoRedirect", (urllib.request.HTTPRedirectHandler,),
                                                          {"redirect_request": lambda *a, **k: None}))
                with opener.open(request, timeout=10) as answer:
                    return answer.status, answer.read().decode()
            except urllib.error.HTTPError as error:
                return error.code, ""
            finally:
                worker.join()
        with mock.patch.object(watch_cli, "sessions", return_value=["exec-01-soma-haiku"]), \
                mock.patch.object(studio_server, "open_window", side_effect=opened.append):
            self.assertEqual(call("/outro-segredo")[0], 404, "sem o segredo, nada é servido")
            status, page = call("/segredo")
            self.assertEqual(status, 200)
            self.assertIn("FullChico Harness", page)
            self.assertEqual(call("/segredo/open", b"agent=exec-99-de-outro-lugar")[0], 303)
            self.assertEqual(call("/segredo/open", b"agent=%3Brm+-rf+%7E")[0], 303)
            self.assertEqual(opened, [], "um nome que o tmux não lista para este repositório não abre nada")
            self.assertEqual(call("/outro-segredo/open", b"agent=exec-01-soma-haiku")[0], 404)
            self.assertEqual(call("/segredo/open", b"agent=exec-01-soma-haiku")[0], 303)
            self.assertEqual(opened, ["exec-01-soma-haiku"])
            overview = call("/segredo")[1]
            self.assertIn("Open details", overview, "a visão geral resume cada viagem e leva à página dela")
            self.assertNotIn("END GATES", overview)
            status, detail = call("/segredo/trip/pedido")
            self.assertEqual(status, 200)
            self.assertIn("END GATES", detail, "os detalhes ficam na página da viagem")
            self.assertNotIn("Open details", detail)
            self.assertEqual(call("/segredo/trip/nao-existe")[0], 303, "viagem que não existe volta à visão geral")


class MemoryCycleTest(Base):
    def hook(self, script, payload, **env):
        import subprocess
        clean = {k: v for k, v in os.environ.items() if k not in ("TR_ROLE", "FULLCHICO_ROLE", "TR_REPORT")}
        out = subprocess.run([sys.executable, str(ROOT / "plugins/tr/scripts" / script)], input=json.dumps(dict(payload, cwd=self.root)),
                             capture_output=True, text=True, env=dict(clean, CLAUDE_PROJECT_DIR=self.root, **env))
        return json.loads(out.stdout) if out.stdout.strip() else None

    def test_the_memory_is_checked_before_planning_and_updated_at_every_delivery(self):
        """Caso real: o `memory-dream` era um parágrafo no fim de uma skill, preso a uma marca que o fluxo novo
        não escreve mais; em nove entregas seguidas ninguém atualizou a memória. Agora são gatilhos."""
        import memory_cycle
        ask = {"hook_event_name": "UserPromptSubmit", "prompt": "/tr:process-plan quero uma tela de clientes"}
        self.assertIsNone(self.hook("memory_cycle.py", ask), "sem o plugin de memória no projeto, não há o que lembrar")
        settings = self.repo / ".claude/settings.json"
        data = json.loads(settings.read_text()) if settings.exists() else {}
        data.setdefault("enabledPlugins", {})["memory@fullchico"] = True
        settings.write_text(json.dumps(data))
        got = self.hook("memory_cycle.py", ask)
        self.assertIn("memory check", got["hookSpecificOutput"]["additionalContext"], "antes da entrevista: conferir")
        loaded = {"hook_event_name": "PostToolUse", "tool_name": "Skill", "tool_input": {"skill": "tr:process-plan"}}
        self.assertIn("memory check", self.hook("memory_cycle.py", loaded)["hookSpecificOutput"]["additionalContext"])
        self.assertIsNone(self.hook("memory_cycle.py", dict(ask, prompt="como estamos? e o /tr:process-plan?")))
        self.assertIsNone(self.hook("memory_cycle.py", dict(loaded, tool_input={"skill": "tr:memory-dream"})))

        stop = {"hook_event_name": "Stop"}
        self.assertIsNone(self.hook("delivery_stop.py", stop), "sem entrega pendente, a parada é livre")
        memory_cycle.mark_due(self.root, "pedido")  # o relato de entrega do orquestrador
        self.assertIsNone(self.hook("delivery_stop.py", stop, FULLCHICO_ROLE="execution"), "um peixe não recebe o aviso")
        blocked = self.hook("delivery_stop.py", stop)
        self.assertEqual(blocked["decision"], "block")
        self.assertIn("/tr:memory-dream", blocked["reason"])
        self.assertIn("`pedido`", blocked["reason"])
        self.assertIsNone(self.hook("delivery_stop.py", stop), "o aviso chega uma vez: é gatilho, não trava")

        memory_cycle.mark_due(self.root, "pedido")
        self.assertEqual(memory_cycle.pending(self.root), ["pedido"], "avisado, mas a memória ainda não foi atualizada: segue pendente")
        (self.repo / "src/soma.py").write_text("def soma(a, b): return a + b + 0\n")  # outra entrega: o código mudou
        memory_cycle.mark_due(self.root, "pedido")
        self.assertIn("/tr:memory-dream", memory_cycle.take_due(self.root), "quem está na espera do relato recebe ali mesmo")
        self.assertIsNone(memory_cycle.take_due(self.root))

    def test_two_demands_delivered_side_by_side_each_keep_their_own_reminder(self):
        """Dois orquestradores: o recado é da entrega de cada demanda, e só uma sessão atualiza a memória por vez."""
        import io
        from contextlib import redirect_stdout
        import memory_cycle
        settings = self.repo / ".claude/settings.json"
        data = json.loads(settings.read_text()) if settings.exists() else {}
        data.setdefault("enabledPlugins", {})["memory@fullchico"] = True
        settings.write_text(json.dumps(data))
        pointer = self.repo / ".claude/current-demand"
        memory_cycle.mark_due(self.root, "pedido")
        pointer.write_text("financeiro\n")  # a outra demanda, com o estado dela
        memory_cycle.mark_due(self.root, "financeiro")
        self.assertEqual(sorted(memory_cycle.pending(self.root)), ["financeiro", "pedido"], "uma entrega não apaga o recado da outra")
        self.assertIn("`financeiro`", memory_cycle.take_due(self.root), "a sessão do financeiro recebe o do financeiro")
        pointer.write_text("pedido\n")
        self.assertIn("`pedido`", memory_cycle.take_due(self.root))
        with redirect_stdout(io.StringIO()):
            self.assertEqual(memory_cycle.dream(self.root, "begin"), 0)
            self.assertEqual(memory_cycle.dream(self.root, "begin"), 1, "outra sessão já está atualizando: esta não roda em paralelo")
            self.assertEqual(memory_cycle.dream(self.root, "end"), 0)
            self.assertEqual(memory_cycle.pending(self.root), [], "uma atualização quita as duas entregas")
            self.assertEqual(memory_cycle.dream(self.root, "begin"), 0, "a vez foi solta")
            memory_cycle.dream(self.root, "end")


class ParallelReviewersTest(Base):
    def test_a_gate_shows_its_own_reviewer_and_not_the_one_of_a_parallel_demand(self):
        """Achado no teste das duas clínicas: o portão `bugs` de uma demanda mostrava o terminal do revisor `bugs`
        da outra, porque os dois terminais têm o mesmo prefixo."""
        from unittest import mock
        import terminal
        import watch_cli
        roster = {"rev-quality-haiku": {"demand": "pedido", "at": 1}, "rev-quality-haiku-2": {"demand": "outra", "at": 2}}
        with mock.patch.object(watch_cli, "sessions", return_value=list(roster)), \
                mock.patch.object(terminal, "roster", return_value=roster), mock.patch.object(terminal, "read", return_value="revisando"):
            trip = watch_cli.snapshot(self.root)["trips"][0]
            text = "\n".join(watch_cli.journey(self.root, list(roster)))
        self.assertEqual([a["name"] for a in trip["agents"]], ["rev-quality-haiku"], "só os agentes desta demanda")
        gate = next(g for g in trip["gates"] if g["name"] == "quality")
        self.assertEqual(gate["terminal"], "rev-quality-haiku")
        self.assertNotIn("rev-quality-haiku-2", text)
        import tasks
        mine = tasks.trip(self.root, create=True)
        signed = {"rev-quality-haiku": {"demand": "pedido", "trip": "pedido-000000", "at": 1},  # da viagem anterior da mesma demanda
                  "rev-quality-haiku-2": {"demand": "pedido", "trip": mine, "at": 2}}
        with mock.patch.object(watch_cli, "sessions", return_value=list(signed)), \
                mock.patch.object(terminal, "roster", return_value=signed), mock.patch.object(terminal, "read", return_value="revisando"):
            agents = [a["name"] for a in watch_cli.snapshot(self.root)["trips"][0]["agents"]]
        self.assertEqual(agents, ["rev-quality-haiku-2"], "com a assinatura, nem a mesma demanda de outra viagem se mistura")
        loose = ["exec-99-aqui", "exec-99-noutra-pasta"]  # terminais que o registro não conhece
        with mock.patch.object(watch_cli, "sessions", return_value=loose), mock.patch.object(terminal, "roster", return_value={}), \
                mock.patch.object(watch_cli, "where_is", return_value={"exec-99-aqui": os.path.realpath(self.root) + "/.claude/worktrees/tr-seat-1",
                                                                      "exec-99-noutra-pasta": "/outra/demanda"}), \
                mock.patch.object(terminal, "read", return_value="x"):
            agents = [a["name"] for a in watch_cli.snapshot(self.root)["trips"][0]["agents"]]
        self.assertEqual(agents, ["exec-99-aqui"], "sem registro, o terminal é da viagem em cuja pasta ele está")


class HistoryTest(unittest.TestCase):
    """Cada entrega deixa um retrato local da viagem: é o histórico que o estúdio mostra."""

    def setUp(self):
        import tempfile
        self.home = tempfile.mkdtemp()
        self.old = os.environ.get("HOME")
        os.environ["HOME"] = self.home
        self.root = tempfile.mkdtemp()

    def tearDown(self):
        if self.old is None:
            os.environ.pop("HOME", None)
        else:
            os.environ["HOME"] = self.old

    RECORD = {"demand": "pagamentos", "trip": "pagamentos-aa11bb", "folder": "pagamentos", "here": False, "branch": "pagamentos",
              "accepted": True, "planned": True, "departed": True, "departedAt": 1_000_000, "deliveredAt": 1_000_000 + 25 * 60000,
              "models": {"orchestrator": "claude:sonnet", "executors": "claude:haiku", "reviewers": "claude:haiku"},
              "tickets": {"done": 2, "total": 2}, "adjustments": {"done": 1, "total": 1, "open": []}, "stage": "arrival",
              "delivered": True, "agents": [], "work": [],
              "gates": [{"name": "bugs", "state": "ok", "rejections": 2, "limit": 3, "by": "tr:bug-hunter", "note": "", "terminal": ""}]}

    def test_two_deliveries_of_the_same_demand_both_stay_in_the_history(self):
        import tasks
        tasks.record_delivery(self.root, self.RECORD)
        tasks.record_delivery(self.root, {**self.RECORD, "trip": "pagamentos-cc22dd", "deliveredAt": 9_000_000})
        got = tasks.delivered_trips(self.root)
        self.assertEqual([d["trip"] for d in got], ["pagamentos-cc22dd", "pagamentos-aa11bb"])
        self.assertTrue(all(d["record"] for d in got))
        self.assertEqual(tasks.delivery(self.root, "pagamentos-aa11bb")["tickets"]["total"], 2)

    def test_a_new_trip_never_takes_the_signature_of_a_delivered_one(self):
        import subprocess
        import tasks
        import uuid
        from unittest import mock
        subprocess.run(["git", "init", "-q", "-b", "pagamentos", self.root], check=True)
        with mock.patch.object(tasks, "delivered_trips", return_value=[{"trip": "pagamentos-aaaaaa"}]), \
                mock.patch.object(uuid, "uuid4", side_effect=[mock.Mock(hex="aaaaaa" + "0" * 26), mock.Mock(hex="bbbbbb" + "0" * 26)]), \
                mock.patch("certs.demand", return_value="pagamentos"):
            self.assertEqual(tasks.trip(self.root, create=True), "pagamentos-bbbbbb")

    def test_the_owner_deletes_a_delivery_and_it_leaves_the_list_shown(self):
        import studio_page
        import tasks
        tasks.record_delivery(self.root, self.RECORD)
        tasks.record_delivery(self.root, {**self.RECORD, "trip": "pagamentos-cc22dd", "deliveredAt": 9_000_000})
        self.assertFalse(tasks.forget_delivery(self.root, "../pagamentos-aa11bb"), "um nome que sai da pasta não apaga nada")
        self.assertTrue(tasks.forget_delivery(self.root, "pagamentos-aa11bb"))
        self.assertEqual([d["trip"] for d in tasks.delivered_trips(self.root, forgotten=False)], ["pagamentos-cc22dd"])
        self.assertIsNone(tasks.delivery(self.root, "pagamentos-aa11bb"))
        self.assertFalse(tasks.forget_delivery(self.root, "pagamentos-aa11bb"), "já apagada")
        html = studio_page.page({"project": "app", "at": 0, "trips": [], "delivered": tasks.delivered_trips(self.root, forgotten=False)}, base="/t")
        self.assertIn('action="/t/forget"', html)
        self.assertIn("return confirm(", html, "o navegador confirma antes de apagar")
        self.assertNotIn("forget", studio_page.page({"project": "app", "at": 0, "trips": [], "delivered": tasks.delivered_trips(self.root)}),
                         "como arquivo solto, sem servidor, não há o que apagar")

    def test_a_detail_with_an_address_becomes_a_named_link_and_can_be_replaced_or_removed(self):
        import studio_page
        import tasks
        tasks.record_delivery(self.root, {**self.RECORD, "commit": "0123456789abcdef0123"})
        self.assertIsNone(tasks.set_detail(self.root, "never-happened", "PR", "https://example.test/pull/1"))
        tasks.set_detail(self.root, "pagamentos-aa11bb", "PR", "https://example.test/pull/1")
        tasks.set_detail(self.root, "pagamentos-aa11bb", "PR", "https://example.test/pull/2")
        got = tasks.set_detail(self.root, "pagamentos-aa11bb", "note", "<b>javascript:alert(1)</b>")
        self.assertEqual(got["details"], [{"name": "PR", "value": "https://example.test/pull/2"},
                                          {"name": "note", "value": "<b>javascript:alert(1)</b>"}])
        html = studio_page.page({"project": "app", "at": 0, "trips": [], "delivered": []}, base="/t", past=got)
        self.assertIn('href="https://example.test/pull/2"', html)
        self.assertIn("0123456789ab", html)
        self.assertNotIn("<b>javascript", html, "texto é texto: não vira marcação nem link")
        self.assertNotIn('href="javascript', html)
        self.assertEqual(tasks.set_detail(self.root, "pagamentos-aa11bb", "PR", "")["details"], [{"name": "note", "value": "<b>javascript:alert(1)</b>"}])

    def test_a_name_that_leaves_the_history_folder_reads_nothing(self):
        import tasks
        tasks.record_delivery(self.root, self.RECORD)
        self.assertIsNone(tasks.delivery(self.root, "../history/pagamentos-aa11bb"))
        self.assertIsNone(tasks.delivery(self.root, "never-happened"))

    def test_the_page_of_a_past_trip_shows_how_long_it_took_and_its_rework(self):
        import studio_page
        html = studio_page.page({"project": "app", "at": 0, "trips": [], "delivered": [{"demand": "pagamentos", "trip": "pagamentos-aa11bb", "at": 1, "record": True}]},
                                base="/t", past=self.RECORD)
        for text in ("pagamentos-aa11bb", "took 25 min", "2×", "record kept on this machine"):
            self.assertIn(text, html)
        overview = studio_page.page({"project": "app", "at": 0, "trips": [], "delivered": [{"demand": "pagamentos", "trip": "pagamentos-aa11bb", "at": 1, "record": True}]}, base="/t")
        self.assertIn('href="/t/history/pagamentos-aa11bb"', overview)


class DeadFolderTest(unittest.TestCase):
    def test_the_agent_line_enters_the_project_folder_by_itself(self):
        """Num servidor tmux cuja pasta de origem foi apagada, o `-c` é ignorado (medido no tmux 3.8): o terminal
        nasce numa pasta que não existe e o agente morre sem relato. O `cd` na própria linha não depende disso."""
        import terminal
        from unittest import mock
        sent = []
        def fake(*args, **kwargs):
            sent.append(args)
            return mock.Mock(returncode=1 if args[0] == "has-session" else 0, stdout="", stderr="")
        with mock.patch.object(terminal, "_run", side_effect=fake), mock.patch.object(terminal, "remember"):
            terminal.open_agent("/uma pasta/projeto", "orq-x-sonnet", "claude", "sonnet", "/tmp/pedido.md")
        line = [a for a in sent if a[0] == "new-session"][0][-1]
        self.assertTrue(line.startswith("cd '/uma pasta/projeto' && "), line[:60])


class CodexFreedomTest(unittest.TestCase):
    """O Codex trabalha como o Claude: sem a prisão do sistema, com o trilho nos hooks do tr, e o trabalho de um
    agente Codex sem esses hooks não conta."""

    def test_a_codex_agent_opens_without_the_sandbox(self):
        import terminal
        for role in ("orchestrator", "executor", "reviewer"):
            line = terminal.command("codex", "sol", "/tmp/pedido.md", {"TR_ROLE": role}, "/tmp")
            self.assertIn("--sandbox danger-full-access --ask-for-approval never", line, role)
            self.assertNotIn("workspace-write", line)

    def test_a_codex_executor_whose_hooks_did_not_run_does_not_count(self):
        import json
        import tempfile
        import models_cli
        from unittest import mock
        folder, work = tempfile.mkdtemp(), tempfile.mkdtemp()
        report = os.path.join(work, "executor.md")
        with open(report, "w") as stream:
            stream.write("DONE\nfeito")
        with open(os.path.join(folder, "dispatch.json"), "w") as stream:
            json.dump({"report": report, "session": "exec-01-x-luna", "cli": "codex", "worktree": work}, stream)
        with mock.patch("terminal.stop"), mock.patch("terminal.transcript", return_value=None):
            state, text = models_cli._terminal_state(work, "r1", folder)
            self.assertEqual(state, "blocked")
            self.assertIn("hooks do tr não rodaram", text)
            open(os.path.join(folder, "hooks-alive"), "w").close()
            self.assertEqual(models_cli._terminal_state(work, "r1", folder)[0], "done")

    def test_the_doctor_knows_whether_codex_trusts_the_tr_hooks(self):
        import tempfile
        import doctor_cli
        from unittest import mock
        home = tempfile.mkdtemp()
        os.makedirs(os.path.join(home, ".codex"))
        config = os.path.join(home, ".codex", "config.toml")
        with mock.patch.dict(os.environ, {"HOME": home}):
            self.assertFalse(doctor_cli.codex_hooks_trusted())
            with open(config, "w") as stream:
                stream.write('[hooks.state."~/p/.codex/hooks.json:pre_tool_use:0:0"]\ntrusted_hash = "sha256:a"\n')
            self.assertFalse(doctor_cli.codex_hooks_trusted(), "o hook do rtk confiado não é o do tr")
            with open(config, "a") as stream:
                stream.write('\n[hooks.state."tr@fullchico-project:codex-hooks/hooks.json:pre_tool_use:0:0"]\nenabled = true\n'
                             'trusted_hash = "sha256:b"\n')
            self.assertTrue(doctor_cli.codex_hooks_trusted())

    def test_a_codex_orchestrator_without_hooks_is_noticed_after_the_grace(self):
        import json
        import tempfile
        import time
        import orchestrate_cli
        from unittest import mock
        base = tempfile.mkdtemp()
        state = os.path.join(base, "orchestrator.json")
        with mock.patch.object(orchestrate_cli, "_state", return_value=state), \
                mock.patch.object(orchestrate_cli, "_hooks_folder", return_value=base):
            with open(state, "w") as stream:
                json.dump({"session": "orq-x-sol", "cli": "codex", "at": time.time()}, stream)
            self.assertFalse(orchestrate_cli._without_rails("/x"), "ainda no prazo")
            with open(state, "w") as stream:
                json.dump({"session": "orq-x-sol", "cli": "codex", "at": time.time() - 999}, stream)
            self.assertTrue(orchestrate_cli._without_rails("/x"))
            open(os.path.join(base, "hooks-alive"), "w").close()
            self.assertFalse(orchestrate_cli._without_rails("/x"), "os hooks rodaram")
            os.remove(os.path.join(base, "hooks-alive"))
            with open(state, "w") as stream:
                json.dump({"session": "orq-x-sonnet", "cli": "claude", "at": time.time() - 999}, stream)
            self.assertFalse(orchestrate_cli._without_rails("/x"), "o Claude não passa por esta conferência")


class FasterTripTest(unittest.TestCase):
    """O estudo de tempo de um projeto real: a partida pagava ~2 min a cada trem, o revisor ancorava no achado velho e a
    vaga se preparava antes de devolver o comando."""

    def setUp(self):
        import subprocess
        import tempfile
        self.home = tempfile.mkdtemp()
        self.old = os.environ.get("HOME")
        os.environ["HOME"] = self.home
        self.root = os.path.realpath(tempfile.mkdtemp())
        subprocess.run(["git", "init", "-q", self.root], check=True)

    def tearDown(self):
        if self.old is None:
            os.environ.pop("HOME", None)
        else:
            os.environ["HOME"] = self.old

    def test_the_boarding_check_runs_once_per_demand_and_again_only_when_a_verifier_changes(self):
        import orchestrate_cli
        from unittest import mock
        counter = os.path.join(self.root, "count")
        reg = {"gates": {"a": {"stage": "end", "signs": "command", "command": f"echo x >> {counter}"},
                         "b": {"stage": "end", "signs": "command", "command": f"echo x >> {counter}", "exclusive": True}}}
        with mock.patch("certs.demand", return_value="pedido"):
            first = orchestrate_cli.boarding(self.root, reg)
            again = orchestrate_cli.boarding(self.root, reg)
            self.assertEqual(open(counter).read().count("x"), 2, "a segunda partida não roda os verificadores de novo")
            self.assertIn("first departure", again[0])
            self.assertEqual(len(first), 2)
            reg["gates"]["a"]["command"] = f"echo y >> {counter}"
            orchestrate_cli.boarding(self.root, reg)
            self.assertIn("y", open(counter).read(), "o verificador mudou: confere de novo")

    def test_common_verifiers_run_together_and_exclusive_ones_alone(self):
        import time
        import orchestrate_cli
        reg = {"gates": {n: {"stage": "end", "signs": "command", "command": "sleep 1"} for n in ("a", "b", "c")}}
        began = time.monotonic()
        lines = orchestrate_cli.preflight(self.root, reg)
        self.assertLess(time.monotonic() - began, 2.5, "três de 1 s juntos, não 3 s em sequência")
        self.assertTrue(all("passes" in line for line in lines))

    def test_a_reviewer_cannot_read_the_trip_diary_and_others_can(self):
        import guard
        from unittest import mock
        reg = {"gates": {"bugs": {"stage": "end", "signs": "agent", "agent": "tr:bug-hunter"}}}
        read = {"file_path": "/p/docs/specs/pedido/progress/adjust-03-x.md"}
        bash = {"command": "cat docs/specs/pedido/progress/adjust-03-x.md"}
        self.assertTrue(guard.reads_progress("Read", read))
        self.assertTrue(guard.reads_progress("Bash", bash))
        self.assertFalse(guard.reads_progress("Bash", {"command": "pnpm test src/progress-bar.test.ts"}))
        self.assertTrue(guard.is_reviewer({"agent_type": "tr:bug-hunter"}, reg))
        self.assertFalse(guard.is_reviewer({"agent_type": "tr:orchestrator"}, reg))
        with mock.patch.dict(os.environ, {"TR_ROLE": "reviewer"}):
            self.assertTrue(guard.is_reviewer({}, reg))

    def test_a_codex_reviewer_thinks_hard_and_reads_the_rule(self):
        import terminal
        self.assertIn('model_reasoning_effort=\\"high\\"', terminal.command("codex", "luna", "/tmp/p.md", {"TR_ROLE": "reviewer"}, "/tmp"))
        self.assertNotIn("model_reasoning_effort", terminal.command("codex", "luna", "/tmp/p.md", {"TR_ROLE": "executor"}, "/tmp"))

    def test_the_seat_is_prepared_in_the_executor_terminal_before_the_agent(self):
        import subprocess
        import terminal
        from unittest import mock
        sent = []
        def fake(*args, **kwargs):
            sent.append(args)
            return mock.Mock(returncode=1 if args[0] == "has-session" else 0, stdout="", stderr="")
        with mock.patch.object(terminal, "_run", side_effect=fake), mock.patch.object(terminal, "remember"):
            terminal.open_agent("/p", "exec-01-x-haiku", "claude", "haiku", "/tmp/p.md", first="pnpm install")
        line = [a for a in sent if a[0] == "new-session"][0][-1]
        self.assertTrue(line.startswith("cd /p && pnpm install && "), line[:60])

    def test_the_executor_tests_what_it_changed_and_the_arrival_runs_the_suite(self):
        import models_cli
        text = models_cli._request(self.root, "execution", "faça")
        self.assertIn("tests that cover what you changed", text)
        self.assertIn("whole suite runs once at the arrival", text)


class NoTmuxTest(unittest.TestCase):
    def test_without_tmux_no_terminal_is_located_and_the_panel_still_reads(self):
        from unittest import mock
        import watch_cli
        with mock.patch.object(watch_cli.terminal, "executable", return_value=None):
            self.assertEqual(watch_cli.where_is("/"), {})


class DeliveredTest(Base):
    def test_a_delivered_trip_leaves_the_live_ones_and_goes_to_the_delivered_list(self):
        """Decisão do dono: a viagem aparece enquanto não foi entregue (mesmo sem terminal aberto, que é quando
        mais precisa dele); entregue e sem terminal, sai das vivas e fica na lista das entregues."""
        from unittest import mock
        import tasks
        import terminal
        import watch_cli
        first = tasks.trip(self.root, create=True)
        with mock.patch.object(watch_cli, "sessions", return_value=[]):
            live = watch_cli.snapshot(self.root)
            self.assertEqual([t["demand"] for t in live["trips"]], ["pedido"], "sem terminal e sem entrega: continua na tela")
            self.assertEqual(live["delivered"], [])
            tasks.close_trip(self.root)
            after = watch_cli.snapshot(self.root)
            self.assertEqual(after["trips"], [], "entregue e sem terminal: sai das vivas")
            self.assertEqual([(d["demand"], d["trip"]) for d in after["delivered"]], [("pedido", first)])
        with mock.patch.object(watch_cli, "sessions", return_value=["orq-pedido-sonnet"]), \
                mock.patch.object(terminal, "read", return_value="relatei"), mock.patch.object(terminal, "roster", return_value={}):
            still = watch_cli.snapshot(self.root)["trips"]
            self.assertEqual(len(still), 1, "com terminal ainda de pé, continua visível")
            self.assertTrue(still[0]["delivered"], "e marcada como entregue: o que sobra é desmontar")
        import studio_page
        self.assertIn("DELIVERED", studio_page.page(after))
        self.assertIn("✓ delivered", studio_page.page({"project": "app", "trips": still, "fired": []}))


class StudioPageTest(unittest.TestCase):
    def test_the_studio_page_shows_each_trip_and_escapes_what_it_shows(self):
        import studio_page
        trip = {"demand": "financeiro", "trip": "financeiro-3fa91c", "folder": "financeiro", "here": True, "branch": "financeiro",
                "accepted": True, "planned": True, "departed": True, "departedAt": 0, "stage": "arrival",
                "models": {"orchestrator": "claude:sonnet", "executors": "codex:terra", "reviewers": ""},
                "tickets": {"done": 3, "total": 3}, "adjustments": {"done": 1, "total": 2, "open": ["adjust-02"]},
                "gates": [{"name": "e2e", "state": "rejected", "rejections": 2, "limit": 3, "by": "command", "note": "<script>alert(1)</script>", "terminal": "rev-e2e-opus"}],
                "work": [{"name": "01-x", "kind": "ticket", "state": "done", "by": "codex:terra", "terminal": "exec-01-x-terra"}],
                "agents": [{"name": "exec-02-x-terra", "role": "executor", "state": "owner", "tail": ["Trust <this> folder?"]}]}
        page = studio_page.page({"project": "app", "at": 0, "trips": [trip], "fired": ["12:00 gravação do dono: gates --accept"]})
        for text in ("FullChico Harness", "financeiro-3fa91c", "rejected", "2/3", "waiting for you", "exec-02-x-terra",
                     "adjustments", "http-equiv='refresh'", "codex:terra", "exec-01-x-terra", "rev-e2e-opus",
                     "tmux attach -t exec-02-x-terra"):
            self.assertIn(text, page)
        self.assertNotIn("<script>alert(1)", page, "o texto de um revisor ou de um terminal nunca vira marcação")
        self.assertIn("&lt;script&gt;", page)
        self.assertIn("Trust &lt;this&gt; folder?", page)
        self.assertIn("No trip in this project", studio_page.page({"project": "app", "trips": [], "fired": []}))
        self.assertEqual(studio_page.progress(trip), 40, "4 de 5 itens do caminho (metade do total) e nenhum portão aprovado")
        self.assertEqual(studio_page.progress(dict(trip, departed=False)), 0)
        done = dict(trip, adjustments={"done": 2, "total": 2, "open": []}, gates=[dict(trip["gates"][0], state="ok")])
        self.assertEqual(studio_page.progress(done), 100)
        self.assertIn("light / dark", page)
        self.assertIn("data-theme=light", page)


class ParallelTripsTest(Base):
    def test_a_train_never_adopts_or_integrates_the_fish_of_another_demand(self):
        """Caso real: no embarque do financeiro, o orquestrador recebeu os 3 executores da lista de espera como
        "adotados", com ordem de integrá-los: o código de uma demanda entraria na branch da outra."""
        from unittest import mock
        import models_cli
        import orchestrate_cli
        import terminal
        mine = self.repo / ".claude/worktrees/tr-seat-1"
        other = pathlib.Path(self.root).parent / "outra-demanda" / ".claude/worktrees/tr-seat-1"
        for seat in (mine, other):
            seat.mkdir(parents=True)

        def record(run, data):
            folder = os.path.join(models_cli._state_dir(self.root), run)
            os.makedirs(folder)
            with open(os.path.join(folder, "dispatch.json"), "w") as stream:
                json.dump(dict(data, session="exec-" + run, report="x.md", branch="tr-exec-" + run), stream)
        record("r-minha", {"demand": "pedido", "worktree": str(mine), "ticket": "docs/specs/pedido/issues/01-soma.md"})
        record("r-outra", {"demand": "lista-de-espera", "worktree": str(other), "ticket": "docs/specs/lista-de-espera/issues/02-x.md"})
        record("r-antiga-outra", {"worktree": str(other), "ticket": "docs/specs/lista-de-espera/issues/03-y.md"})
        record("r-antiga-minha", {"worktree": str(mine), "ticket": "docs/specs/pedido/issues/01-soma.md"})
        with mock.patch.object(terminal, "alive", return_value=True):
            adopted = "\n".join(orchestrate_cli.running_executors(self.root))
        self.assertIn("r-minha", adopted)
        self.assertIn("r-antiga-minha", adopted)
        self.assertNotIn("r-outra", adopted, "o peixe de outra demanda não é adotado")
        self.assertNotIn("r-antiga-outra", adopted, "nem o de um registro antigo, sem a demanda gravada")
        self.assertEqual(models_cli.integrate(self.root, ["r-outra"]), 1, "nem integrado, mesmo pedindo pelo id")
        self.assertEqual(models_cli.answer_request(self.root, "r-outra", True, "true"), 1)

    def test_each_trip_has_its_own_signature_and_the_wagons_carry_it(self):
        """A ideia do dono: a viagem tem uma assinatura única e os vagões a recebem. O nome da demanda pode se
        repetir (a mesma pasta, a mesma demanda de novo); a assinatura não."""
        from unittest import mock
        import models_cli
        import orchestrate_cli
        import tasks
        import terminal
        self.assertIsNone(tasks.trip(self.root), "sem partida, não há viagem")
        first = tasks.trip(self.root, create=True)
        self.assertRegex(first, r"^pedido-[0-9a-f]{6}$")
        self.assertEqual(tasks.trip(self.root, create=True), first, "uma nova partida da mesma viagem mantém a assinatura")
        seat = self.repo / ".claude/worktrees/tr-seat-1"
        seat.mkdir(parents=True)

        def record(run, trip):
            folder = os.path.join(models_cli._state_dir(self.root), run)
            os.makedirs(folder)
            with open(os.path.join(folder, "dispatch.json"), "w") as stream:
                json.dump({"demand": "pedido", "trip": trip, "worktree": str(seat), "session": "exec-" + run, "report": "x.md"}, stream)
        record("r-desta-viagem", first)
        with mock.patch.object(terminal, "alive", return_value=True):
            self.assertIn("r-desta-viagem", "\n".join(orchestrate_cli.running_executors(self.root)))
            tasks.close_trip(self.root)  # a viagem chegou
            second = tasks.trip(self.root, create=True)
            self.assertNotEqual(second, first, "a demanda seguinte com o mesmo nome é outra viagem")
            self.assertNotIn("r-desta-viagem", "\n".join(orchestrate_cli.running_executors(self.root)),
                             "um vagão da viagem anterior não é adotado, mesmo com o mesmo nome de demanda")


class DismantleTest(Base):
    def test_only_an_orchestrator_that_really_stopped_is_dismantled(self):
        """Caso real: o orquestrador relatou, ninguém estava na espera, e o terminal ficou aberto por horas.
        E o cuidado do dono: nunca encerrar um terminal que voltou a trabalhar."""
        import subprocess
        import report_cli
        import tasks
        if not __import__("shutil").which("tmux"):
            self.skipTest("precisa do tmux de verdade")
        tag = os.path.basename(self.root)[-6:]
        busy, idle = f"orq-teste-ativo-{tag}", f"orq-teste-parado-{tag}"
        subprocess.run(["tmux", "new-session", "-d", "-s", busy, "while true; do date +%N; sleep 0.2; done"], check=True)
        subprocess.run(["tmux", "new-session", "-d", "-s", idle, "echo relatei; sleep 300"], check=True)
        for name in (busy, idle):
            self.addCleanup(subprocess.run, ["tmux", "kill-session", "-t", name], capture_output=True)
        os.makedirs(os.path.dirname(report_cli.path(self.root)), exist_ok=True)
        with open(report_cli.path(self.root), "w") as stream:
            stream.write("DONE\n")
        stamp = os.path.getmtime(report_cli.path(self.root))
        self.assertIs(report_cli.safe_to_stop(self.root, busy, stamp, quiet=1), False, "a tela muda: ainda trabalha")
        self.assertIs(report_cli.safe_to_stop(self.root, idle, stamp, quiet=1), True, "parado e com o relato feito")
        tasks.start_executor(self.root, "docs/specs/pedido/issues/01-soma.md")
        self.assertIs(report_cli.safe_to_stop(self.root, idle, stamp, quiet=1), False, "com executor em voo, não")
        tasks.finish_executor(self.root, "docs/specs/pedido/issues/01-soma.md")
        os.utime(report_cli.path(self.root), (stamp + 50, stamp + 50))
        self.assertIsNone(report_cli.safe_to_stop(self.root, idle, stamp, quiet=1), "outro relato: é outra partida")
        self.assertIsNone(report_cli.safe_to_stop(self.root, "orq-nao-existe-" + tag, stamp, quiet=1))


class JourneyTest(Base):
    def test_the_panel_shows_the_trip_stage_by_stage(self):
        """Caso real: o dono não achava no painel quem estava revisando nem quantas vezes um portão já tinha reprovado."""
        from unittest import mock
        import terminal
        import watch_cli
        text = "\n".join(watch_cli.journey(self.root, ["rev-quality-opus"]))
        for stage in ("embarque", "partida", "caminho", "chegada"):
            self.assertIn(stage, text)
        self.assertIn("aceite", text)
        self.assertIn("tickets 0/", text)
        with mock.patch.object(terminal, "roster", return_value={"exec-01-x-terra": {"demand": "outra"}}), \
                mock.patch.object(terminal, "read", return_value="trabalhando"):
            tree = "\n".join(watch_cli.topology(self.root, ["orq-pedido-sonnet", "orq-outra-sonnet", "exec-01-x-terra"]))
        other = tree.index("orq-outra-sonnet")
        self.assertGreater(tree.index("exec-01-x-terra"), other, "o executor aparece no trem da demanda dele")
        self.assertLess(tree.index("orq-pedido-sonnet"), other, "a demanda desta pasta vem primeiro")


class OpenWindowTest(unittest.TestCase):
    def test_a_window_opens_only_for_an_agent_of_this_project(self):
        from unittest import mock
        import studio_server
        import watch_cli
        opened = []
        with mock.patch.object(watch_cli, "sessions", return_value=["exec-01-soma-haiku"]), \
                mock.patch.object(studio_server, "open_window", side_effect=lambda name: opened.append(name) or True):
            self.assertEqual(watch_cli.attach("/x", "exec-01-soma-haiku", window=True), 0)
            self.assertEqual(watch_cli.attach("/x", "exec-01", window=True), 1, "na janela vale o nome exato, não um trecho")
            self.assertEqual(watch_cli.attach("/x", "x; rm -rf ~", window=True), 1)
        self.assertEqual(opened, ["exec-01-soma-haiku"])


class AttachTest(unittest.TestCase):
    def test_the_owner_names_an_agent_by_the_start_of_its_name(self):
        import watch_cli
        names = ["orq-fila-sonnet", "exec-01-worker-terra", "exec-02-wiring-terra", "rev-bugs-opus"]
        self.assertEqual(watch_cli.pick(names, "orq"), ("orq-fila-sonnet", None))
        self.assertEqual(watch_cli.pick(names, "exec-02"), ("exec-02-wiring-terra", None))
        self.assertEqual(watch_cli.pick(names, "bugs"), ("rev-bugs-opus", None), "um trecho do nome também serve")
        self.assertEqual(watch_cli.pick(names, "exec"), (None, ["exec-01-worker-terra", "exec-02-wiring-terra"]))
        self.assertEqual(watch_cli.pick(names, "nada"), (None, []))
        self.assertEqual(watch_cli.pick(names[:1], ""), ("orq-fila-sonnet", None), "um só aberto: entra direto")
        self.assertEqual(watch_cli.pick(names, ""), (None, names))


class PrivacyTest(Base):
    def test_a_certificate_never_carries_paths_of_the_machine(self):
        """O certificado é versionado: caminho pessoal, pasta temporária e nome de usuário não entram nele."""
        import certs
        home = os.path.expanduser("~")
        text = certs._clean(f"Full log: /var/folders/k4/abc123/T/tr-gate-1.log; see {home}/segredo/x.txt, "
                            f"{self.root}/src/soma.py and /{'Users'}/outra.pessoa/www/app/a.ts", self.root)
        self.assertNotIn(home, text)
        self.assertNotIn(os.path.basename(home), text)
        self.assertNotIn("/var/folders", text)
        self.assertNotIn("outra.pessoa", text)
        self.assertIn("./src/soma.py", text, "o caminho do projeto continua, relativo")
        self.assertIn("<tmp>/tr-gate-1.log", text)


class DoctorTest(Base):
    def test_the_doctor_says_what_is_missing_and_how_to_fix_it(self):
        import subprocess
        from tests.helpers import _tmpdir
        empty = _tmpdir()
        script = [sys.executable, str(ROOT / "plugins/tr/scripts/doctor_cli.py"), self.root]
        out = subprocess.run(script, capture_output=True, text=True, env=dict(os.environ, PATH=f"{empty}:/usr/bin:/bin"))
        self.assertEqual(out.returncode, 1)
        self.assertIn("✗ tmux: falta", out.stdout)
        self.assertIn("brew install tmux", out.stdout)
        self.assertIn("máquina", out.stdout)
        self.assertIn("projeto", out.stdout)


class OwnerEditTest(Base):
    def edit(self, mode="auto", **extra):
        import subprocess
        payload = {"hook_event_name": "PreToolUse", "tool_name": "Write", "permission_mode": mode, "cwd": self.root,
                   "tool_input": {"file_path": os.path.join(self.root, ".codex/hooks.json"), "content": "{}"}, **extra}
        env = {k: v for k, v in os.environ.items() if k not in ("TR_ROLE", "FULLCHICO_ROLE")}
        out = subprocess.run([sys.executable, str(ROOT / "plugins/tr/scripts/guard.py")], input=json.dumps(payload),
                             capture_output=True, text=True, env=dict(env, CLAUDE_PROJECT_DIR=self.root))
        return json.loads(out.stdout)["hookSpecificOutput"] if out.stdout.strip() else None

    def test_the_owner_approves_a_harness_config_edit_inside_the_session(self):
        """O arquivo é protegido, mas pode fazer parte do trabalho: a decisão é do dono, na sessão, e vale uma vez."""
        first = self.edit()
        self.assertEqual(first["permissionDecision"], "deny")
        self.assertIn("Você aprova, como dono, `edit .codex/hooks.json`?", first["permissionDecisionReason"])
        registry.grant_owner(self.root, "edit .codex/hooks.json")  # o dono respondeu Aprovo
        self.assertIsNone(self.edit(), "com a aprovação, a gravação passa")
        self.assertEqual(self.edit()["permissionDecision"], "deny", "a aprovação vale uma vez")
        self.assertEqual(self.edit(mode="default")["permissionDecision"], "ask", "no modo normal, é o diálogo do Claude")
        registry.grant_owner(self.root, "edit .codex/hooks.json")
        fish = self.edit(agent_type="general-purpose")
        self.assertEqual(fish["permissionDecision"], "deny", "um peixe não pergunta ao dono: reporta o bloqueio")
        self.assertIn("BLOCKED", fish["permissionDecisionReason"])


class TerminalCommandTest(unittest.TestCase):
    def test_the_prompt_is_never_taken_for_an_option_value(self):
        """Com `.mcp.json` no projeto entra `--mcp-config <arquivo>`, que aceita vários valores: o pedido vem depois de `--`."""
        import tempfile
        import terminal
        folder = tempfile.mkdtemp()
        open(os.path.join(folder, ".mcp.json"), "w").write("{}")
        line = terminal.command("claude", "sonnet", "/tmp/pedido.txt", root=folder)
        self.assertIn(".mcp.json -- \"$(cat /tmp/pedido.txt)\"", line)
        self.assertTrue(terminal.command("claude", "sonnet", "/tmp/pedido.txt").endswith('-- "$(cat /tmp/pedido.txt)"'))


class RequirementsTest(unittest.TestCase):
    def run_hook(self, path):
        import subprocess
        return subprocess.run([sys.executable, str(ROOT / "plugins/tr/scripts/requirements.py")], input="{}",
                              capture_output=True, text=True, env=dict(os.environ, PATH=path))

    def test_the_session_starts_with_a_warning_when_a_required_program_is_missing(self):
        from tests.helpers import _tmpdir, fake_claude
        fake = fake_claude(_tmpdir())  # traz tmux e rtk de mentira
        self.assertEqual(self.run_hook(str(fake)).stdout.strip(), "", "com os dois na máquina, silêncio")
        (fake / "tmux").unlink()
        out = json.loads(self.run_hook(str(fake)).stdout)
        self.assertIn("`tmux`", out["systemMessage"])
        self.assertNotIn("`rtk`", out["systemMessage"])
        self.assertIn("brew install tmux", out["hookSpecificOutput"]["additionalContext"])


class EvidenceTest(Base):
    def cli(self, *args):
        import subprocess
        return subprocess.run([str(ROOT / "plugins/tr/bin/tr-harness"), *args], cwd=self.root, capture_output=True, text=True)

    def test_evidence_belongs_to_the_state_it_was_produced_from(self):
        first = self.cli("evidence").stdout.splitlines()[0].strip()
        self.assertTrue((self.repo / first).is_dir(), "a pasta nasce pronta: o revisor em só leitura a encontra")
        (self.repo / first / "saida.txt").write_text("ok\n")
        self.assertIn("saida.txt", self.cli("evidence").stdout)
        (self.repo / "src/soma.py").write_text("def soma(a, b): return a - b\n")
        self.assertNotIn("saida.txt", self.cli("evidence").stdout, "o código mudou: a prova antiga não é deste estado")
        self.assertEqual(self.cli("ports").returncode, 1, "sem porta escutando, o ambiente não está no ar")
        from tests.helpers import git
        self.assertEqual(git(self.repo, "status", "--porcelain"), " M src/soma.py", "a prova fica fora do Git")

    def test_a_failed_gate_keeps_its_own_output_where_everyone_reads_it(self):
        """Caso real: o e2e reprovou duas vezes e só chegou "FALHOU"; o log era um só por projeto, e o portão seguinte o apagou."""
        import gate_cli
        import io
        from contextlib import redirect_stdout
        with redirect_stdout(io.StringIO()) as out:
            self.assertEqual(gate_cli.run("echo 'teste X quebrou'; exit 3", self.root, name="e2e"), 3)
            self.assertEqual(gate_cli.run("echo tudo certo", self.root, name="build"), 0)
        import evidence_cli
        kept = os.path.join(evidence_cli.folder(self.root), "gate-e2e.log")
        self.assertIn("teste X quebrou", open(kept).read(), "o log do e2e continua lá depois de outro portão rodar")
        self.assertIn("saída inteira: .harness-run/evidence/", out.getvalue())
        from tests.helpers import git
        self.assertNotIn(".harness-run", git(self.repo, "status", "--porcelain"), "o log fica fora do Git")

    def test_listing_evidence_works_on_a_read_only_disk(self):
        """O revisor Codex roda num sandbox somente leitura: listar a prova não pode falhar nem virar motivo de reprovação."""
        import stat
        os.chmod(self.root, stat.S_IRUSR | stat.S_IXUSR | stat.S_IRGRP | stat.S_IXGRP)
        self.addCleanup(os.chmod, self.root, 0o755)
        out = self.cli("evidence")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertIn("nenhuma prova gravada", out.stdout)


class RescueTest(Base):
    def hook(self, script, payload):
        import os
        import subprocess
        return subprocess.run([sys.executable, str(ROOT / "plugins/tr/scripts" / script)], capture_output=True,
                              text=True, input=json.dumps(dict(payload, cwd=self.root)),
                              env=dict(os.environ, CLAUDE_PROJECT_DIR=self.root))

    def dispatch(self):
        job = {"subagent_type": "general-purpose", "isolation": "worktree",  # como o orquestrador real dispara
               "prompt": "Implemente docs/specs/pedido/issues/01-soma.md"}
        out = self.hook("guard.py", {"hook_event_name": "PreToolUse", "tool_name": "Agent", "agent_type": "tr:orchestrator",
                                     "tool_input": job})
        return job, json.loads(out.stdout)["hookSpecificOutput"]

    def test_the_executor_carries_the_branch_and_the_handoff_and_keeps_its_seat_until_it_stops(self):
        job, decision = self.dispatch()
        prompt = decision["updatedInput"]["prompt"]
        self.assertIn(f"git merge --ff-only {registry.branch(self.root)}", prompt, "alinha à branch da demanda")
        self.assertIn("docs/specs/pedido/progress/handoff-01-soma.md", prompt, "quem para deixa handoff")
        self.hook("dispatch_done.py", {"hook_event_name": "SubagentStart", "agent_id": "ex1", "agent_type": "general-purpose"})
        self.assertIn("docs/specs/pedido/issues/01-soma.md", tasks._in_flight(self.root))
        self.hook("executor_report.py", {"hook_event_name": "SubagentStop", "agent_id": "ex1",
                                         "last_assistant_message": "DONE: docs/specs/pedido/issues/01-soma.md — feito"})
        self.assertEqual(tasks._in_flight(self.root), {}, "o executor terminou: a vaga fica livre")
        self.assertEqual(tasks.wait(self.root, seconds=0)[0], 0, "o trem parou")

    def test_wait_keeps_watching_while_the_orchestrator_drives(self):
        import time
        board = tasks.board(self.root)
        board.setdefault("agents", {})["orq"] = {"type": "tr:orchestrator", "last": time.time()}
        tasks._save_board(self.root, board)
        self.assertEqual(tasks.wait(self.root, seconds=0)[0], 3, "entre ondas, com o orquestrador ativo, ainda roda")

    def test_a_failing_command_gate_counts_as_a_rejection(self):
        """Comando que sai com erro chega ao hook por PostToolUseFailure, com a saída em `error`."""
        self.ticket.write_text(self.ticket.read_text().replace("Status: open", "Status: done"))
        commit_all(self.repo, "chore: chegou")
        self.hook("sign.py", {"hook_event_name": "PostToolUseFailure", "tool_name": "Bash",
                              "agent_type": registry.CHECKER, "tool_input": {"command": "gate quality"},
                              "error": "Exit code 1\nteste quebrou\n\ngate quality: FALHOU (true)"})
        import attempts
        self.assertEqual(attempts.status(self.root, "quality", GATES["quality"])["rejections"], 1)

    def test_a_full_session_orchestrator_follows_the_executor_rules_too(self):
        """O orquestrador aberto pelo Orca é a sessão principal (sem tipo de agente): mesmas regras de executor."""
        job = {"subagent_type": "general-purpose", "prompt": "Implemente docs/specs/pedido/issues/01-soma.md",
               "run_in_background": True}
        out = json.loads(self.hook("guard.py", {"hook_event_name": "PreToolUse", "tool_name": "Agent",
                                                "tool_input": job}).stdout)["hookSpecificOutput"]
        self.assertEqual(out["permissionDecision"], "deny")
        self.assertIn("worktree", out["permissionDecisionReason"])
        out = json.loads(self.hook("guard.py", {"hook_event_name": "PreToolUse", "tool_name": "Agent",
                                                "tool_input": dict(job, isolation="worktree")}).stdout)["hookSpecificOutput"]
        self.assertIn("handoff-01-soma.md", out["updatedInput"]["prompt"], "o protocolo do executor entra igual")
        self.assertIn("docs/specs/pedido/issues/01-soma.md", tasks._in_flight(self.root))

    def test_wait_wakes_the_orchestrator_when_an_executor_is_stuck(self):
        import time
        self.dispatch()
        self.hook("dispatch_done.py", {"hook_event_name": "SubagentStart", "agent_id": "ex1", "agent_type": "general-purpose"})
        self.assertEqual(tasks.wait(self.root, seconds=0)[0], 3, "ainda rodando")
        board = tasks.board(self.root)
        board.setdefault("agents", {})["ex1"] = {"type": "general-purpose", "last": time.time() - 3600}
        tasks._save_board(self.root, board)
        code, state = tasks.wait(self.root, seconds=0)
        self.assertEqual(code, 4)
        self.assertEqual(state["stuck"], {"docs/specs/pedido/issues/01-soma.md": "ex1"})


if __name__ == "__main__":
    unittest.main()
