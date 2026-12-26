"""Install independent language packs over a running offline participant installation."""
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from unittest.mock import patch

from desktop_lab import BIN, PACKAGES, ROOT, require_offline
from presentation import Window, trial

sys.path.insert(0, str(ROOT / "runtime/tn-app/tests"))
from terminal import Terminal

CATALOGS = PACKAGES.parent / "catalogs"
sys.path.insert(0, str(ROOT / "tests/fixtures/applications"))
from sign import package as sign_fixture

PACKAGE = PACKAGES / "publisher.tnapp"
ADMISSIONS = BIN / "admissions.json"
SPANISH = ("--language", "es-MX,en", "--region", "es-ES")
POST = "Publicar en el canal personal (predeterminado)"


def command(directory, env, *args, ok=True, lines=None):
    result = subprocess.run(args, cwd=directory, env=env, text=True, capture_output=True,
                            input=lines, timeout=30)
    assert result.returncode == (0 if ok else 1), (args, result.stderr, result.stdout[-1200:])
    return result.stdout.strip()


# Layout stress cases, not translations. Include both strong directions beside data.
STRESS = {"qaa": ("[Long label] " * 36, "ltr"),
          "ar": ("اختبار البستان 123", "rtl"),
          "ja": ("月の果樹園で会いましょう", "ltr")}


def packs(app):
    # The translator receives the public inventory, examples and tools. No participant
    # profile, admission change, guest source, executable signing key or service is needed.
    profile = app.root / "mira"
    directory = app.root / "translator"
    directory.mkdir()
    env = {k: app.env[k] for k in ("LANG", "PATH", "TMPDIR")}
    env["OPENSSL_CONF"] = "/dev/null"

    def tool(*args, **kwargs):
        return command(directory, env, *args, **kwargs)

    def catalog(*args, **kwargs):
        return tool(BIN / "tn-app", "catalog", *args, **kwargs)

    def write(name, data):
        path = directory / name
        path.write_text(json.dumps(data, ensure_ascii=False))
        return path

    export = json.loads(catalog("export", PACKAGE))
    inventory = write("inventory.json", export)
    spanish = json.loads((CATALOGS / "publisher.es.json").read_bytes())
    for bad in [spanish[:-1], [spanish[1], *spanish[1:]],
                [dict(spanish[0], key="host.post"), *spanish[1:]],
                *([dict(spanish[0], other=value), *spanish[1:]]
                  for value in ("Canal {secret}", "<script>save()</script>", "Canal\u202e"))]:
        catalog("check", inventory, write("invalid.json", bad), ok=False)
    version = dict(export, inventory=dict(export["inventory"], version=2))
    catalog("check", write("version.json", version), CATALOGS / "publisher.es.json", ok=False)

    for name in ("one", "two"):
        tool("openssl", "genpkey", "-algorithm", "ED25519", "-out", name)

    def sign(name, language="es", revision=1, entries=None, source=inventory, key="one"):
        output = directory / name
        public = tool(sys.executable, "-B", ROOT / "guest-kit/translate.py", source,
                      entries or CATALOGS / f"publisher.{language}.json",
                      language, str(revision), key, output, "--host", BIN / "tn-app")
        return output, public

    original = sign("original")
    french = sign("french", "fr")
    italian = sign("italian", "it", key="two")
    deceptive = [dict(t, other="Guardar en privado") if t["key"] == "feed.show" else t
                 for t in spanish]
    updated = sign("misleading", revision=2, entries=write("misleading.json", deceptive))
    other = sign("different", revision=3, key="two")
    # All incompatible packs use a higher revision to isolate each rejection
    # from the independent revision guard.
    incorrect = sign("wrong-app", revision=3, source=write("wrong.json", dict(export, app="Reader")))
    publisher = write("other.json", dict(export, publisher=[0] * 32))
    unrelated = sign("wrong-publisher", revision=3, source=publisher)
    export["inventory"]["entries"][0]["context"] += " in an earlier release"
    older = write("older.json", export)
    export["digest"] = catalog("check", older, CATALOGS / "publisher.es.json")
    obsolete = sign("obsolete", revision=3, source=write("older.json", export))
    tampered = directory / "tampered"
    newer = sign("newer", revision=3)
    raw = newer[0].read_bytes()
    tampered.write_bytes(bytes([raw[0] ^ 1]) + raw[1:])

    def install(pack, ok=True):
        return catalog("install", profile, PACKAGE, *pack, ok=ok)

    install(original)
    install(french)
    install(italian)
    install(updated)
    for language, (label, _) in STRESS.items():
        items = [dict(t, other=label + " " + t["other"]) for t in spanish]
        install(sign(language + ".pack", language, entries=write(language + ".json", items)))
    settings = profile / "languages-v1.json"
    snapshot = settings.read_bytes()
    for bad in (original, updated, other, incorrect, unrelated, obsolete, (tampered, newer[1]),
                (newer[0], other[1])):
        install(bad, ok=False)
        assert settings.read_bytes() == snapshot
    print("Signed packs installed. Invalid inputs, competing key and silent rollback refused.",
          flush=True)
    return original[1], italian[1], lambda: install(original), lambda: install(italian)


def line(app, events, *flags):
    return command(app.root, app.env, "tn-app", "--network", "home", "--packages", PACKAGES,
                   "--profile", app.root / "mira", "--shortcut", "Publisher", "--line", *flags,
                   lines="\n".join(["enter", *events, "quit", ""]))


def translated_home(root, window):
    # Admit a navigation guest only in a throwaway installation. Its raw buttons
    # all say "Open". The signed message takes the host shortcut as literal data.
    root.mkdir()
    package = Path(__file__).with_name("launcher.tnapp")
    digest = "4dfe38d76bc399cfe0d86a810a8ae0b0f915f445e925de7cc39a8ca2955825eb"
    assert sha256(package.read_bytes()).hexdigest() == digest
    for name in ("tn-app", "tn-worker", "admissions.json"):
        shutil.copy(BIN / name, root)
    shutil.copytree(BIN / "packages", root / "packages")
    host = root / "tn-app"
    profile = root / "profile"

    def run(*args, **kwargs):
        return command(root, os.environ, *args, **kwargs)

    run(host, "releases", "approve", package, digest, "home")
    run(host, "releases", "install", package)
    inventory = root / "inventory.json"
    inventory.write_text(run(host, "catalog", "export", package))
    entries = root / "es.json"
    entries.write_text(json.dumps([dict(key="shortcut.open", other="Abrir {app}")]))
    run("openssl", "genpkey", "-algorithm", "ED25519", "-out", "key")
    key = run(sys.executable, "-B", ROOT / "guest-kit/translate.py", inventory, entries,
              "es", "1", "key", "es.pack", "--host", host)
    run(host, "catalog", "install", profile, package, "es.pack", key)
    args = [host, "--profile", profile, "--home", "Launcher", "--shortcut", "Notes"]
    if window is Window:
        with Terminal(*args, "--language", "en") as tty:
            tty.frame(None, "> Go to System Manager", "Go to Notes")
            tty.frame(b"\x0c", "> Abrir System Manager", "Abrir Notes")
            for name in ("Permissions", "Applications", "Notes"):
                tty.frame(b"\t", "> Abrir " + name)
            tty.frame(b"\r", "* Abrir Notes", "Text:")
            tty.exit(b"\x04")
        result = run(*args, "--line", lines="next\nnext\nnext\nenter\nquit\n")
        assert "* Abrir Notes" in result and "Text:" in result

    class Launcher(window):
        def __init__(self, expected=digest, *, compatible=True):
            self.shortcut = "Notes"
            self.interrupt = False
            self.expected = expected
            self.compatible = compatible
            flags = ["--language", "en"] if expected == digest else []
            self.proc = subprocess.Popen([*args, *flags, "--view-stream"], stdin=subprocess.PIPE,
                                         stdout=subprocess.PIPE)

        def button(self, label):
            assert self.view["release_digest"] == self.expected
            if self.expected != digest:
                # An update must use the persisted preference on its first frame.
                assert self.view["requested_language"] == "es"
                if self.compatible:
                    assert self.view["translation_source"] == f"es r1 · {key}"
                    return super().button("Abrir " + label)
                assert self.view["language"] == "en" and not self.view["translation_source"]
                return super().button("Go to " + label)
            prior = self.view
            self.send("language")
            assert self.view["requested_language"] == "es"
            assert self.view["translation_source"] == f"es r1 · {key}"
            before = [c["Button"] for c in prior["controls"]]
            after = [c["Button"] for c in self.view["controls"]]
            assert after == [[i, text.replace("Go to ", "Abrir ")] for i, text in before]
            self.send("activate", id=before[0][0], ticket=prior["ticket"])
            assert self.view["release_digest"] == self.expected
            super().button("Abrir " + label)

    with Launcher() as desk:
        assert not desk.view["translation_source"]
        desk.change(7, "A separate note")
    print("Translated, reversed shortcuts opened Notes with the original target.", flush=True)

    # Change only the signed Home release in this disposable copy. A version
    # bump can retain the translation. Even a context change must invalidate it.
    raw = package.read_bytes()
    end = 68 + int.from_bytes(raw[64:68], "little")
    fields = json.loads(raw[68:end])
    for name in ("app", "publisher", "length", "sha256"):
        del fields[name]
    settings = profile / "languages-v1.json"
    selected = settings.read_bytes()
    candidate = root / "update.tnapp"
    original = json.loads(inventory.read_bytes())
    for release, compatible in (("1.1", True), ("1.2", False)):
        fields["release"] = release
        if not compatible:
            fields["inventory"]["entries"][0]["context"] += " on the local desktop"
        data = sign_fixture(raw[end:], "Launcher", **fields)
        candidate.write_bytes(data)
        updated = sha256(data).hexdigest()
        export = json.loads(run(host, "catalog", "export", candidate))
        assert (export["digest"] == original["digest"]) == compatible
        run(host, "releases", "approve", candidate, updated, "home")
        run(host, "releases", "install", candidate)
        with Launcher(updated, compatible=compatible) as desk:
            desk.contains("A separate note")
        assert settings.read_bytes() == selected
        print("Launcher", release, updated, "inventory", export["digest"], flush=True)


def review(p, language, question):
    assert p.view["kind"] == "review" and not p.view["translation_source"]
    assert p.view["language"] == p.view["host_language"] == language
    english = "Host approval" if p.view["requested_language"] == "en" else "Host approval · English"
    expected = ("Aprobación del host", "Permitir", "Denegar") if language == "es" else (
        english, "Allow", "Cancel")
    assert tuple(p.view[k] for k in ("title", "allow_label", "deny_label")) == expected, p.view
    p.contains(question)


def activity(path):
    report = json.loads(path.read_bytes())
    assert not report["truncated"] and not report["gaps"]
    return [(e["guest"], e["operation"], e["detail"]) for e in report["events"]]


def terminal_review(app):
    terminal = Terminal(BIN / "tn-app", "--network", "home", "--packages", PACKAGES,
                        "--profile", app.root / "mira", "--shortcut", "Publisher", *SPANISH)
    with patch.dict(os.environ, app.env, clear=True), terminal as t:
        t.frame(None, "> Publisher", "Ctrl-L ES", "Redes  Ctrl-N", "Elige una aplicación.")
        t.frame(b"\x0c", "> Publisher", "Ctrl-L EN", "Networks  Ctrl-N", "Choose an application.")
        t.frame(b"\x0c", "> Publisher", "Ctrl-L ES", "Elige una aplicación.")
        t.resize(40, 68)
        t.frame(None, "> Publisher")
        t.frame(b"\r", "Elige un canal público", "Canal personal (predeterminado)")
        t.frame(b"\r", "Aprobación del host", "¿Configurar el canal", "Denegar")
        audit = app.home / "audit.jsonl"
        before = audit.read_bytes()
        # A queued "yes" belongs to the retired review.
        t.frame(b"\x0cy", "Host approval", "Set up Personal feed", "Cancel")
        t.frame(b"\x0c", "Aprobación del host", "¿Configurar el canal", "Denegar")
        assert audit.read_bytes() == before
        t.frame(b"n", "Elige un canal público")
        t.exit(b"\x04")


def stress(app, window, draft, home):
    for tag, (label, direction) in STRESS.items():
        for theme in ("journal", "compact"):
            with window(app, "mira", "Publisher", "--language", tag, "--theme", theme) as p:
                assert p.view["language"] == tag and p.view["direction"] == direction
                assert p.view["theme"]["compact"] == (theme == "compact")
                p.contains(label)
                p.contains(draft)
                p.contains("Post publicly to Personal feed")
                p.send("activate", id=21)
                review(p, "en", "Show your permanent feed link in Publisher?")
                p.decide(direction == "rtl")
                if direction == "rtl":
                    p.send("copy", id=24)
                    assert p.view["copied"] == home
                p.contains(draft)
    print("Expanded, Arabic-direction and wide captions retained the full draft in both themes.")


def orchard(app, home, window):
    audit = app.home / "audit.jsonl"
    draft = "Meet at the orchard — Cafe\u0301, 月 and 🌹\nالبستان 123"
    old_works = app.tn("ls", "tn-works")["records"]
    personal = app.tn("publication", "public", home)["document"] if old_works else None
    with window(app, "mira", "Publisher", "--language", "en", "--theme", "journal") as p:
        p.button("Switch feed")
        p.change(118, "Orchard")
        p.button("Create public feed")
        review(p, "en", "Set up Orchard for public posts?")
        p.decide()
        blank = "\u00a0\u3000"
        p.change(116, blank)
        before = audit.read_bytes()
        p.send("activate", id=p.view["public_action"])
        assert p.view["notice"] == "Write a post first."
        assert any(c.get("Multiline", {}).get("value") == blank for c in p.view["controls"])
        assert audit.read_bytes() == before
        p.change(116, draft)
        p.contains("Anyone can read and keep these posts.")
        form = p.view
        before = audit.read_bytes()
        p.send("language")
        p.send("activate", ticket=form["ticket"], id=form["public_action"])
        assert before == audit.read_bytes()
        for field in ("instance", "context", "focus", "theme", "release_digest",
                      "public_action", "public_draft"):
            assert p.view[field] == form[field], field
        assert p.view["language"] == "es" and not p.view["theme"]["compact"]
        field, = [c["Multiline"] for c in p.view["controls"] if "Multiline" in c]
        assert field["id"] == form["public_draft"] and field["value"] == draft
        p.contains("Cualquier persona puede leer y guardar estas publicaciones.")
        p.button("Publicar en el canal «Orchard»")
        p.contains("Posted to your feed.")
        p.send("activate", id=21)
        p.decide()
        p.send("copy", id=24)
        address = p.view["copied"]
        assert address and address != home
        p.send("language")
        p.send("copy", id=24)
        assert p.view["copied"] == address
    works = app.tn("ls", "tn-works")["records"]
    new_work, = [rec for rec in works if rec not in old_works]
    assert new_work["revision"] == 1 and len(works) == len(old_works) + 1
    assert len(app.tn("publication", "public", address)["document"]["entries"]) == 1
    if personal:
        assert app.tn("publication", "public", home)["document"] == personal
    with window(app, "jo", "Reader", "--language", "en", "--theme", "compact") as r:
        assert r.view["theme"]["compact"] and r.view["language"] == "en"
        r.change(100, address)
        r.button("Read public edition or work")
        r.decide()
        r.button("Open post 1")
        r.decide()
        r.decide()
        assert {"Status": draft} in r.view["controls"], r.view["controls"]
    print("Orchard reached Jo once through the same address in both languages.", flush=True)


def graphical(app, home, reading, window):
    translated_home(app.root / "navigation", window)
    packs(app)
    with window(app, "mira", "Publisher", *SPANISH) as p:
        p.button("Canal personal (predeterminado)")
        review(p, "es", "¿Configurar el canal personal (predeterminado) para publicaciones públicas?")
        p.send("language")
        review(p, "en", "Set up Personal feed for public posts?")
        p.send("language")
        p.decide()
        p.decide()
        p.contains(POST)
        draft = "月e\u0301🌹" * 400
        p.change(116, draft)
        p.send("language")
        p.contains(draft)
    stress(app, window, draft, home)
    for collection in ("tn-publications", "tn-works"):
        assert not app.tn("ls", collection)["records"]
    orchard(app, home, window)


def exercise(app, home, reading, window):
    translated_home(app.root / "navigation", window)
    profile = app.root / "mira"
    audit = app.home / "audit.jsonl"
    frozen = (PACKAGE.read_bytes(), ADMISSIONS.read_bytes())
    release = sha256(frozen[0]).hexdigest()

    def publisher(*flags):
        return window(app, "mira", "Publisher", *flags)

    def rules():
        return json.loads(command(app.root, app.env, "tn-app", "rules", profile))

    with publisher() as p:
        assert p.view["release_digest"] == release
        p.contains("Choose a public feed")
    line(app, ["activate 22", "change 103 Orchard gates", "change 105 spring", "change 108 essay",
               "activate 1", "enter", "change 7 Pick our first plums", "activate 9", "yes",
               "activate 10", "yes", "activate 5", "block", "activate 23"])
    saved = rules()
    rule, = saved
    assert rule["rule"]["decision"] == "Block"
    pin = rule["rule"]["key"]["release"]
    assert pin["app"] == "Publisher" and bytes(pin["digest"]).hex() == release
    before = audit.read_bytes()
    key, independent_key, restore, restore_italian = packs(app)
    assert before == audit.read_bytes() and rules() == saved
    split = line(app, ["nav"], *SPANISH).rsplit("\nTN ", 1)[-1]
    assert f"Translation: es r2 · {key}" in split and "Elige un canal público" in split, repr(split)
    terminal_review(app)

    with publisher(*SPANISH) as p:
        assert p.view["translation_source"] == f"es r2 · {key}"
        p.contains("Elige un canal público")
        p.send("activate", id=25)
        review(p, "es", "¿Configurar el canal personal (predeterminado) para publicaciones públicas?")
        p.contains(home)
        stale = p.view["ticket"]
        before = audit.read_bytes()
        p.send("language")
        p.send("allow", ticket=stale)
        review(p, "en", "Set up Personal feed for public posts?")
        p.contains(home)
        assert before == audit.read_bytes()
        p.decide(False)
        p.send("language")
        p.send("activate", id=25)
        p.decide()
        review(p, "es", "¿Hacer públicas las ubicaciones de tus publicaciones?")
        p.decide()
        fixture = json.loads(Path(__file__).with_name("publisher-composer.json").read_bytes())
        assert p.view["controls"][:4] == fixture["spanish"], p.view["controls"][:4]
        p.contains(POST)
        p.contains("Guardar en privado")
        p.send("activate", id=21)
        review(p, "es", "¿Mostrar el enlace permanente de tu canal en Publisher?")
        p.decide(False)
        assert not any("Address" in c for c in p.view["controls"])
        draft = "月e\u0301🌹" * 400
        assert len(draft.encode()) == 4000
        p.change(116, draft)

    stress(app, window, draft, home)
    for requested, actual, label in [("es-Arab-MX,en", "en", "Switch feed"),
                                     ("fr-FR", "fr", "Changer de fil"),
                                     ("it-IT,en", "it", "Cambia feed")]:
        with publisher("--language", requested) as p:
            assert p.view["language"] == actual
            p.contains(label)
            if actual == "it":
                assert p.view["translation_source"] == f"it r1 · {independent_key}"
                p.contains("Mostra il link al mio feed")
            p.send("activate", id=21)
            review(p, "en", "Show your permanent feed link in Publisher?")
            p.decide(False)

    # Removing a specific translation through the offline tool must leave
    # the remaining choices available and expire the old selection.
    remove = ("tn-app", "catalog", "remove", profile, PACKAGE, "fr")
    command(app.root, app.env, *remove)
    command(app.root, app.env, *remove, ok=False)
    with publisher("--language", "fr-FR,it") as p:
        assert p.view["language"] == "it"
        before = audit.read_bytes()
        p.send("translation-remove")
        assert p.view["language"] == "en" and not p.view["translation_source"]
        assert audit.read_bytes() == before
        p.contains(draft)
    with publisher() as p:
        assert p.view["language"] == "en"
        p.contains(draft)
    restore_italian()
    with publisher() as p:
        assert p.view["translation_source"] == f"it r1 · {independent_key}"
        assert p.view["release_digest"] == release
        p.send("activate", id=21)
        p.decide()
        p.send("copy", id=24)
        assert p.view["copied"] == home
        p.contains(draft)
    assert rules() == saved

    # Compare complete sessions including startup and teardown. A stale click after
    # reflow must not submit the live draft or change even the private work.
    baseline, changed = app.root / "baseline.json", app.root / "changed.json"
    with publisher(*SPANISH, "--activity-report", baseline) as p:
        p.contains(draft)
    with publisher(*SPANISH, "--activity-report", changed) as p:
        before = audit.read_bytes()
        form = p.view
        for action, actual in [("language", "en"), ("language", "es"), ("translation-remove", "en")]:
            ticket = p.view["ticket"]
            p.send(action)
            p.send("activate", id=20, ticket=ticket)
            assert p.view["language"] == actual and p.view["release_digest"] == release
            assert p.view["public_action"] == 20 and p.view["public_draft"] == 116
            for k in ("context", "instance", "focus", "theme"):
                assert p.view[k] == form[k], k
            p.contains(draft)
        assert not p.view["translation_source"] and p.view["host_language"] == "es"
        p.contains(POST)
        assert before == audit.read_bytes()
    opening, reflows = activity(baseline), activity(changed)
    assert opening == reflows, (opening, reflows)
    print(f"Session events at startup and close {len(opening)}, with redraws {len(reflows)}")
    assert rules() == saved
    for collection in ("tn-publications", "tn-works"):
        assert not app.tn("ls", collection)["records"]
    with publisher() as p:
        assert p.view["language"] == "en"
        p.contains(draft)
    restore()
    print("Review tickets expired. Draft survived removal and restart without added activity.",
          flush=True)

    with publisher() as p:
        assert p.view["translation_source"] == f"es r1 · {key}"
        p.contains(draft)
        p.send("activate", id=27)
        p.change(118, "Canal personal")
        p.send("activate", id=26)
        review(p, "es", "¿Configurar el canal «Canal personal» para publicaciones públicas?")
        p.decide()
        p.contains("Publicar en el canal «Canal personal»")
        p.change(116, "Separate draft")
        p.send("activate", id=27)
        p.send("activate", id=25)
        p.contains(draft)
        p.contains(POST)
        p.send("activate", id=21)
        p.decide()
        p.send("copy", id=24)
        assert p.view["copied"] == home
    reports = []
    for locale, marker in [("en", "Switch feed"), ("es-MX,en", "Cambiar de canal")]:
        report = app.root / f"{locale}.json"
        result = line(app, ["activate 21", "no", "activate 21", "yes", "copy 24"],
                      "--language", locale, "--activity-report", report)
        assert marker in result and result.splitlines().count("Copied " + home) == 1
        reports.append(activity(report))
    assert reports[0] == reports[1] and any(guest == "Publisher" for guest, _, _ in reports[0])

    settings = profile / "languages-v1.json"
    damaged = json.loads(settings.read_bytes())
    selection, = [s for s in damaged["selected"] if json.loads(s["body"])["language"] == "es"]
    selection["body"] = selection["body"].replace("Cambiar de canal", "Guardar en privado")
    settings.write_text(json.dumps(damaged))
    with publisher() as p:
        p.contains("Damaged language preferences")
        assert p.view["language"] == "en" and not p.view["translation_source"]
        p.contains("Switch feed")
    settings.write_bytes(b"{")
    with publisher() as p:
        p.contains("Damaged language preferences")
        p.contains(draft)
        assert p.view["language"] == "en"
    command(app.root, app.env, "tn-app", "catalog", "reset", profile)
    restore()
    with publisher(*SPANISH) as p:
        p.contains(draft)
        p.change(116, "Café at the orchard 🌹")
        p.button(POST)
        p.contains("Posted to your feed.")
    work, = app.tn("ls", "tn-works")["records"]
    assert work["revision"] == 1
    assert len(app.tn("publication", "public", home)["document"]["entries"]) == 1
    assert (PACKAGE.read_bytes(), ADMISSIONS.read_bytes()) == frozen and rules() == saved
    with window(app, "jo", "Reader") as r:
        r.change(100, home)
        r.send("activate", id=2)
        r.decide()
        r.button("Open post 1")
        r.decide()
        r.decide()
        r.contains("Café at the orchard 🌹")
    orchard(app, home, window)
    assert (PACKAGE.read_bytes(), ADMISSIONS.read_bytes()) == frozen and rules() == saved
    print("Same admission, blocked rule and Publisher", release)


if __name__ == "__main__":
    require_offline()
    with tempfile.TemporaryDirectory() as tmp:
        trial(Path(tmp), scenario=exercise, extra_collections=(("notes", "personal/note/1"),))
