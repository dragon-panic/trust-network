"""Offline checks for the acceptance build and timing report."""
import argparse
import io
import json
import os
import re
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import applications
import build_apps
import build_spec
import run
from timings import compare, summarize


class ProgramTests(unittest.TestCase):
    def test_build_discards_scratch_and_failed_build_keeps_last_programs(self):
        def compile_stub(work):
            (work / "incremental").mkdir()
            (work / "spec").write_bytes(b"runner")
            return {"spec": work / "spec"}

        with tempfile.TemporaryDirectory() as root:
            dest = Path(root, "debug/acceptance")
            with patch.object(build_spec, "compile_programs", compile_stub):
                build_spec.build(dest)
            with patch.object(build_spec, "compile_programs", side_effect=RuntimeError):
                with self.assertRaises(RuntimeError):
                    build_spec.build(dest)
            self.assertEqual(list(dest.parent.iterdir()), [dest])
            self.assertEqual((dest / "spec").read_bytes(), b"runner")

    def test_cached_target_can_be_reused_or_bypassed(self):
        targets = []

        def compile_stub(target):
            targets.append(target)
            (target / "spec").write_bytes(b"one")
            return {"spec": target / "spec"}

        with tempfile.TemporaryDirectory() as root, patch.object(build_spec, "compile_programs", compile_stub):
            dest = Path(root, "debug/acceptance")
            build_spec.build(dest, cached=True)
            build_spec.build(dest, cached=True)
            build_spec.build(dest, cached=False)
            self.assertEqual(targets[0], targets[1])
            self.assertTrue(targets[0].is_dir())
            self.assertFalse(targets[2].exists())
            self.assertFalse((targets[0] / "spec").samefile(dest / "spec"))

    def test_launcher_pins_both_exact_inventories(self):
        code = Path(__file__).with_name("launcher.c").read_text()
        for name, expected in [
                ("programs", (*build_spec.PROGRAMS, "spec", "outside-client", "note-reader")),
                ("applications", build_apps.PROGRAMS)]:
            block = code.split(f"char *{name}[] = {{", 1)[1].split("}", 1)[0]
            self.assertCountEqual(re.findall(r'"([^"]+)"', block), [*expected, "manifest.json"])
        with self.assertRaisesRegex(RuntimeError, "inventory"):
            run.verify_programs(Path("."), build_apps.PROGRAMS, {})

    def test_install_stages_inventory_and_only_reviewed_packages(self):
        installer = build_apps.install
        with tempfile.TemporaryDirectory() as root:
            out = Path(root)
            for name in ("tn-app", "tn-worker"):
                (out / name).write_bytes(name.encode())
            home = out / "clean" / "text"
            with patch.object(installer, "build", return_value=out):
                with patch.object(installer, "FIXTURES", out), self.assertRaisesRegex(ValueError, "Missing"):
                    installer.install(home, out, None)
                self.assertFalse(home.exists())
                installer.install(home, out, None)
            inventory = home / "admissions.json"
            self.assertEqual(inventory.read_bytes(), (installer.LINUX / "reviewed.json").read_bytes())
            self.assertFalse(inventory.stat().st_mode & 0o222)
            self.assertCountEqual(
                (installer.sha256(path) for path in (home / "packages").iterdir()),
                (record["sha256"] for record in json.loads(inventory.read_bytes())),
            )
            self.assertTrue((home / "tn-worker").stat().st_mode & 0o100)
            self.assertFalse((home / "tn-present").exists())

    def test_empty_install_needs_neither_reviewed_inventory_nor_guest_packages(self):
        installer = build_apps.install
        with tempfile.TemporaryDirectory() as root:
            out = Path(root)
            for program in ("tn-app", "tn-worker"):
                (out / program).write_bytes(program.encode())
            home = out / "empty"
            with patch.object(installer, "build", return_value=out), \
                    patch.object(installer, "LINUX", out), patch.object(installer, "FIXTURES", None):
                installer.install(home, out, None, empty=True)
            inventory = home / "admissions.json"
            self.assertEqual(json.loads(inventory.read_bytes()), [])
            self.assertFalse(inventory.stat().st_mode & 0o222)
            self.assertEqual(list((home / "packages").iterdir()), [])

    def test_playback_install_leaves_operator_adapters_in_the_lab(self):
        installer = build_apps.install
        with tempfile.TemporaryDirectory() as root:
            out = Path(root)
            home = out / "playback"
            programs = {"tn-app", "tn-worker", "tn-decode", "tn-present"}
            for name in programs | {"tn-source", "tn-screen"}:
                (out / name).write_bytes(name.encode())
            with patch.object(installer, "build", return_value=out) as build:
                installer.install(home, out, "display")
            build.assert_called_once_with(out, playback="display", playground=False)
            self.assertEqual({p.name for p in home.iterdir()}, programs | {"admissions.json", "packages"})

    def test_presenter_and_host_pin_the_selected_helpers(self):
        with tempfile.TemporaryDirectory() as root:
            target = Path(root)
            release = target / "release"
            release.mkdir()
            examples = target / "ipc/examples"
            examples.mkdir(parents=True)
            for name in ["tn-source", "tn-screen"]:
                (examples / name).write_text(name)
            captured = {}

            def fake_build(target, manifest, *args, pins=None):
                name = args[1]
                variant = args[-1]
                (release / name).write_text(name + variant)
                if name == "tn-app":
                    captured["text"] = dict(pins or {})
                if name == "tn-present":
                    captured[variant] = dict(pins or {})

            with patch.object(build_apps.install, "cargo", fake_build), patch.object(subprocess, "run") as cargo:
                programs = {name: target / name for name in (*build_spec.PROGRAMS, "spec")}
                files = build_apps.compile_apps(target, target, programs, [])
            host = cargo.call_args.kwargs["env"]
            for name, role in [("tn-screen", "SCREEN"), ("tn-source", "SOURCE"),
                               ("tn-decode", "DECODER"), ("tn-present", "PRESENTER"),
                               ("tn-worker", "WORKER")]:
                key = f"TN_{role}_SHA256"
                self.assertEqual(host[key], build_apps.install.sha256(files[name]))
                if role in ("SCREEN", "SOURCE", "DECODER"):
                    self.assertEqual(captured["headless"][key], host[key])
            self.assertEqual(captured["text"], {"TN_WORKER_SHA256": host["TN_WORKER_SHA256"]})
            self.assertFalse(captured["headless,test-helpers"])
            self.assertNotEqual(files["tn-present-fault"].read_bytes(), files["tn-present"].read_bytes())

    def test_app_default_and_overlapping_selections(self):
        self.assertEqual(applications.selection([]), ["forms", "player", "editions"])
        checks = applications.selection(["story", "forms", "integration", "matrix", "forms", "orders-full"])
        self.assertEqual(checks, ["forms", "notes", "publications", "localization", "matrix", "orders-full"])
        self.assertEqual(applications.selection(["offline", "offline-full"]), ["offline-full"])
        self.assertEqual(applications.selection(["offline-full", "offline"]), ["offline-full"])
        root = Path(__file__).resolve().parents[2]
        for script, *_ in applications.CHECKS.values():
            path = (root / script).resolve()
            self.assertTrue(path.is_relative_to(root / "tests"), script)
            self.assertTrue(path.is_file(), script)
        with patch.object(run, "execute") as execute, patch("sys.stderr", io.StringIO()):
            for bad in ["../script.py", "unknown", "--system", "--jobs=2"]:
                with patch("sys.argv", ["run.py", "apps", bad]), self.assertRaises(SystemExit):
                    run.main()
            execute.assert_not_called()

    def test_app_checks_start_only_after_artifact_verification(self):
        args = argparse.Namespace(suite="apps", checks=["forms"])
        with tempfile.TemporaryDirectory() as root, patch.dict(os.environ, {
            "TMPDIR": root, "CARGO_HOME": root, "HOME": root,
        }), patch.object(run, "verify") as probe, patch.object(applications, "execute") as start, \
                patch.object(run, "check_programs", side_effect=RuntimeError("mixed")):
            with self.assertRaisesRegex(RuntimeError, "mixed"):
                run.execute(args)
            probe.assert_called_once_with(prebuilt=True)
            start.assert_not_called()

    def test_publishing_keeps_existing_readers_and_detects_mixed_files(self):
        with tempfile.TemporaryDirectory() as root:
            source = Path(root, "stub")
            dest = Path(root, "bin")
            source.write_bytes(b"first")
            build_spec.publish({"spec": source}, dest)
            manifest = json.loads((dest / "manifest.json").read_text())
            run.verify_programs(dest, ["spec"], manifest)
            with (dest / "spec").open("rb") as opened:
                source.write_bytes(b"second")
                build_spec.publish({"spec": source}, dest)
                self.assertEqual(opened.read(), b"first")
            self.assertEqual((dest / "spec").read_bytes(), b"second")
            with self.assertRaisesRegex(RuntimeError, "mixed"):
                run.verify_programs(dest, ["spec"], manifest)
            with self.assertRaisesRegex(RuntimeError, "read-only mount"):
                run.check_programs(dest)

    def test_quick_selection_is_explicit_and_never_changes_full_selection(self):
        old = Path.cwd()
        self.addCleanup(os.chdir, old)
        os.chdir(Path(__file__).resolve().parents[2])
        self.assertEqual(len(set(run.QUICK)), len(run.QUICK))
        self.assertGreater(len(run.QUICK), 0)
        with patch.object(run, "execute") as execute:
            with patch("sys.argv", ["run.py", "spec", "--quick"]):
                run.main()
                self.assertEqual(execute.call_args.args[0].paths, run.QUICK)
            with patch("sys.argv", ["run.py", "spec"]):
                run.main()
                self.assertEqual(execute.call_args.args[0].paths, [])

    def test_source_run_accepts_only_feature_paths(self):
        self.addCleanup(os.chdir, Path.cwd())
        os.chdir(Path(__file__).resolve().parents[2])
        feature = "features/network/devices.feature"
        with patch.object(run, "execute") as execute:
            with patch("sys.argv", ["run.py", "ipc", feature]):
                run.main()
            self.assertEqual(execute.call_args.args[0].paths, [Path(feature)])
            for bad in ("tests/netlab/workloads/note_fifo.py", "features/../" + feature):
                with patch("sys.argv", ["run.py", "ipc", bad]), patch("sys.stderr", io.StringIO()):
                    with self.assertRaises(SystemExit):
                        run.main()
            execute.assert_called_once()

    def test_tiers_are_cumulative_and_system_discovers_all_features(self):
        old = Path.cwd()
        self.addCleanup(os.chdir, old)
        os.chdir(Path(__file__).resolve().parents[2])
        with patch.object(run, "execute") as execute:
            def selected(*args):
                with patch("sys.argv", ["run.py", "spec", *args]):
                    run.main()
                    return execute.call_args.args[0]
            dev = selected("--development")
            self.assertEqual(dev.paths, selected("--quick").paths)
            self.assertIn(Path("features/services/tracker_time.feature"), dev.paths)
            integration = selected("--integration")
            system = selected("--system")
            for tier in (dev, integration, system):
                self.assertEqual(tier.jobs, 4)
                self.assertEqual(len(tier.paths), len(set(tier.paths)))
            self.assertLess(set(dev.paths), set(integration.paths))
            self.assertLess(set(integration.paths), set(system.paths))
            self.assertCountEqual(system.paths, Path("features").rglob("*.feature"))
            self.assertEqual(selected("--system", "--jobs", "1").paths, system.paths)
            with patch("sys.stderr", io.StringIO()):
                for options in (["--integration", "--quick"], ["--system", str(dev.paths[0])]):
                    with self.assertRaises(SystemExit):
                        selected(*options)

    def test_workers_share_programs_but_disable_scenario_concurrency(self):
        with patch.object(subprocess, "run") as execute, patch.dict(os.environ, {"TN_TEST_BIN": "/programs"}):
            run.run_feature("spec", "test.feature")
            env = execute.call_args.kwargs["env"]
            self.assertEqual(env["TN_TEST_WORKER"], "1")
            self.assertEqual(env["TN_TEST_BIN"], "/programs")

    def test_parallel_discovery_and_explicit_selection(self):
        old = Path.cwd()
        self.addCleanup(os.chdir, old)
        os.chdir(Path(__file__).resolve().parents[2])
        with patch.object(run, "execute") as execute:
            with patch("sys.argv", ["run.py", "spec", "--jobs", "4"]):
                run.main()
                args = execute.call_args.args[0]
                self.assertCountEqual(args.paths, Path("features").rglob("*.feature"))
                self.assertEqual(args.jobs, 4)
            selected = run.QUICK[:2]
            with patch("sys.argv", ["run.py", "spec", "--jobs", "2", *map(str, selected)]):
                run.main()
                self.assertEqual(execute.call_args.args[0].paths, selected)
            with patch("sys.argv", ["run.py", "workspace", "--standard"]):
                run.main()
                self.assertTrue(execute.call_args.args[0].standard)

    def test_parallel_errors_propagate_and_preserve_each_process_output(self):
        def fake(binary, feature):
            code = int(feature == "fail")
            return subprocess.CompletedProcess(
                [binary, "--input", feature], code, f"{feature} stdout\n".encode(),
                f"{feature} stderr\n".encode()), 5

        out = io.TextIOWrapper(io.BytesIO())
        err = io.TextIOWrapper(io.BytesIO())
        with patch.object(run, "run_feature", fake), patch("sys.stdout", out), patch("sys.stderr", err):
            with self.assertRaisesRegex(RuntimeError, "failed features: fail"):
                run.run_parallel("spec", ["pass", "fail", "also"], 2)
        for name in ["pass", "fail", "also"]:
            self.assertEqual(out.buffer.getvalue().count(f"{name} stdout".encode()), 1)
            self.assertEqual(err.buffer.getvalue().count(f"{name} stderr".encode()), 1)

    def test_spec_uses_only_prebuilt_programs(self):
        directory = Path("/work/target/bin")
        features = [Path("features/one.feature"), Path("features/two.feature")]
        with tempfile.TemporaryDirectory() as home, patch.dict(os.environ, {
            "TMPDIR": home, "CARGO_HOME": home, "HOME": home,
        }), patch.object(run, "verify") as probe, patch.object(run, "check_programs") as check, \
                patch.object(run, "run") as execute:
            run.execute(argparse.Namespace(suite="spec", jobs=1, paths=features))
            probe.assert_called_once_with(prebuilt=True)
            check.assert_called_once_with(directory)
            self.assertEqual(os.environ["TN_TEST_BIN"], str(directory))
            self.assertEqual([c.args for c in execute.call_args_list],
                             [(directory / "spec", "--input", f) for f in features])
            execute.reset_mock()
            run.execute(argparse.Namespace(suite="spec", jobs=1, paths=[]))
            execute.assert_called_once_with(directory / "spec")


class ReportTests(unittest.TestCase):
    def setUp(self):
        self.log = ["ordinary test output"] + ["tn-time " + json.dumps(row) for row in [
            dict(phase="probe", ms=5, passed=True),
            dict(phase="artifacts", ms=23, passed=True),
            dict(phase="scenario", feature="b.feature", ms=50, name="one", line=2, passed=True),
            dict(phase="scenario", feature="a.feature", ms=80, name="two", line=3, passed=True),
            dict(phase="scenario", feature="b.feature", ms=70, name="three", line=8, passed=True),
            dict(phase="acceptance", ms=201, scenarios=3), dict(phase="tests", ms=210, passed=True),
            dict(phase="total", suite="spec", ms=240, passed=True),
        ]]

    def test_report_identifies_the_requested_tier(self):
        self.log[-1] = 'tn-time {"phase":"total","suite":"spec","tier":"development","ms":240,"passed":true}'
        self.assertIn("development tier   2 features", summarize(self.log)[0])

    def test_report_includes_verified_build_identity(self):
        self.log[2] = 'tn-time {"phase":"artifacts","build_id":"0123456789abcdef","ms":12,"passed":true}'
        self.assertIn("Acceptance build 0123456789abcdef", summarize(self.log)[0])

    def test_compare_preserves_scenario_identity_across_reordering(self):
        reordered = self.log[:3] + self.log[3:6][::-1] + self.log[6:]
        report, failed = compare(reordered, self.log)
        self.assertFalse(failed)
        self.assertIn("Retained 3 baseline scenarios", report)
        reordered[4] = reordered[3]
        with self.assertRaisesRegex(ValueError, "missing 1 baseline scenarios"):
            compare(reordered, self.log)

    def test_rank_features_and_scenarios_separately(self):
        report, failed = summarize(self.log, limit=1)
        self.assertFalse(failed)
        self.assertIn("0.240 s", report)
        self.assertIn("0.120 s  b.feature", report)
        self.assertIn("0.080 s  a.feature:3  two", report)
        self.assertNotIn("b.feature:8", report)

    def test_reject_partial_mixed_or_overlapping_logs_and_propagate_failure(self):
        for rows in (self.log + self.log,
                     [line.replace('"ms": 201', '"ms": 195') for line in self.log],
                     *(self.log[:i] + self.log[i+1:] for i in range(1, len(self.log)))):
            with self.assertRaises(ValueError):
                summarize(rows)
        self.log[-1] = self.log[-1].replace("true", "false")
        self.assertTrue(summarize(self.log)[1])

    def test_parallel_report_distinguishes_total_from_worker_time(self):
        log = self.log[:-1] + self.log[3:-1] + [
            'tn-time {"phase":"total","suite":"spec","jobs":2,"features":2,"ms":260,"passed":true}'
        ]
        result, failed = summarize(log)
        self.assertFalse(failed)
        self.assertIn("0.260 s", result)
        self.assertIn("0.420 s  tests", result)
        self.assertIn("2 workers", result)
        with self.assertRaisesRegex(ValueError, "missing feature results"):
            summarize(self.log[:-1] + log[-1:])

    def test_app_timings_require_each_selected_check_once(self):
        log = self.log[:3] + ["tn-time " + json.dumps(dict(ms=12, passed=True, **row)) for row in [
            dict(phase="setup"), dict(phase="application", check="forms"),
            dict(phase="teardown"), dict(phase="total", suite="apps", checks=["forms"]),
        ]]
        report, failed = summarize(log)
        self.assertFalse(failed)
        self.assertIn("0.012 s  forms", report)
        for row in ("setup", "application", "teardown"):
            with self.assertRaises(ValueError):
                summarize([line for line in log if row not in line])
        for extra in [log[4], 'tn-time {"phase":"build","ms":1,"passed":true}', self.log[3]]:
            with self.assertRaises(ValueError):
                summarize(log[:-2] + [extra] + log[-2:])
        log[4] = log[4].replace("true", "false")
        self.assertTrue(summarize(log)[1])

    def test_reject_build_during_spec(self):
        self.log.insert(1, 'tn-time {"phase":"build","ms":0,"passed":true}')
        with self.assertRaisesRegex(ValueError, "unexpected build"):
            summarize(self.log)

    def test_failed_validation_does_not_require_test_results(self):
        report, failed = summarize(self.log[:2] + [
            'tn-time {"phase":"artifacts","ms":120,"passed":false}',
            'tn-time {"phase":"total","suite":"spec","ms":125,"passed":false}',
        ])
        self.assertTrue(failed)
        self.assertIn("0.120 s  artifacts", report)


if __name__ == "__main__":
    unittest.main()
