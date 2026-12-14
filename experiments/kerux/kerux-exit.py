"""Run one isolated Kerux exit trial or the four paced controls from a clean directory."""
import argparse
import concurrent.futures
import hashlib
import json
import math
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import threading
import time

from kerux_operators import Operators
from kerux_screen import Screening, HOSTS, HERE, write

BIN = Path(os.environ.get("CARGO_TARGET_DIR", HERE.parents[1] / "target")).resolve() / "release"
CASES = ["swarm-interrupted", "swarm-healthy", "single-interrupted", "single-healthy"]
SEED = 457


def sha(data):
    return hashlib.sha256(data).hexdigest()


class Player:
    """Feed complete output to a separate decoder while the player acquires the suffix."""
    def __init__(self, path, paced):
        self.path = path
        self.started = time.monotonic()
        self.eof = threading.Event()
        self.proc = subprocess.Popen([
            "ffmpeg", "-nostdin", "-hide_banner", "-nostats", "-xerror", "-probesize", "32768",
            "-analyzeduration", "300000", "-threads", "1", *(["-re"] if paced else []),
            "-i", "pipe:0", "-map", "0:v:0", "-map", "0:a:0", "-vf", "showinfo", "-f", "null", "-"
        ], stdin=subprocess.PIPE, stderr=subprocess.PIPE, stdout=subprocess.DEVNULL)
        self.frames = []
        self.feed = threading.Thread(target=self.writer, daemon=True)
        self.observe = threading.Thread(target=self.reader, daemon=True)
        self.feed.start()
        self.observe.start()

    def writer(self):
        with self.proc.stdin as pipe:
            while not self.path.exists():
                if self.eof.wait(.02):
                    return
            with self.path.open("rb") as src:
                while True:
                    data = src.read(65536)
                    if data:
                        pipe.write(data)
                        pipe.flush()
                    elif self.eof.is_set():
                        return
                    else:
                        self.eof.wait(.02)

    def reader(self):
        for line in self.proc.stderr:
            frame = re.search(rb"\bn:\s*(\d+)\s+pts:\s*-?\d+\s+pts_time:\s*(-?[\d.]+)", line)
            if frame:
                self.frames.append((time.monotonic() - self.started, float(frame[2])))

    def finish(self):
        self.eof.set()
        self.feed.join(750)
        self.observe.join(30)
        assert self.proc.wait(timeout=10) == 0 and self.frames
        gaps = [(b-a) - max(0, d-c) for (a,c), (b,d) in zip(self.frames, self.frames[1:])]
        stalls = [round(g, 4) for g in gaps if g > .3]
        return dict(first_frame_s=round(self.frames[0][0], 3), frames=len(self.frames),
                    last_frame_s=round(self.frames[-1][0], 3), stall_seconds=stalls,
                    deliberate_pause_s=0)


class Trial(Screening):
    def __init__(self, work, case, paced):
        super().__init__(work, BIN / "kerux", BIN / "trust-share")
        self.control = case.startswith("single")
        self.interrupted = case.endswith("interrupted")
        self.paced = paced
        self.t0 = time.monotonic()
        self.case = case
        self.published = False
        self.events = []
        self.calls = []
        self.report = self.root / "report"
        self.report.mkdir()
        self.player = None
        self.summary = dict(case=case, paced=paced, seed=SEED, isolated=self.isolated,
                            utc_start=time.time(), automated=True, manual_interventions=[],
                            operator_minutes=0, approvals=[], calls_after_publication=[])

    def __exit__(self, *args):
        if self.player and self.player.proc.poll() is None:
            self.player.eof.set()
            self.player.proc.terminate()
        super().__exit__(*args)

    def at(self):
        return round(time.monotonic() - self.t0, 3)

    def note(self, event, **details):
        row = dict(at_s=self.at(), event=event, **details)
        self.events.append(row)
        write(self.report / "events.json", self.events)
        print(self.case, row, flush=True)

    def run(self, *cmd, **kwargs):
        if cmd[0] in (self.kerux, self.share):
            label = str(cmd[2] if cmd[1] in ("operator", "swarm") else cmd[1])
            self.calls.append(dict(at_s=self.at(), command=label, after_publication=self.published))
            if self.published and (label in ("enroll", "recognize", "fund", "permit", "issue",
                                              "advertise", "list", "offer", "index", "place", "agree")
                                   or any("mira/wallet" in str(v) for v in cmd)):
                self.summary["calls_after_publication"].append(label)
                raise AssertionError(f"unexpected publisher or administrative operation {label}")
        return super().run(*cmd, **kwargs)

    def prepare(self):
        script = HERE / ("kerux-programme.sh" if self.paced else "kerux-indexed-film.sh")
        self.run("sh", script, "source")
        source = sorted((self.root / "source").glob("cut-*.webm"))
        self.segments = [p.read_bytes() for p in source]
        self.original = (self.root / "source/film.webm").read_bytes()
        self.init_size = (self.root / "source/init.webm").stat().st_size
        assert self.paced or len(self.original) > 16 * 1024**2
        # Pick the nearest segment boundary whose successor requires a cold block.
        boundaries = [sum(map(len, self.segments[:i])) for i in range(len(self.segments)+1)]
        candidates = [i for i in range(1,len(self.segments)) if
                      math.ceil(boundaries[i+1]/262099) > math.ceil(boundaries[i]/262099)]
        self.first = min(candidates, key=lambda i:abs(i-len(self.segments)/3))
        self.summary.update(recipe=script.name, script_sha256=sha(script.read_bytes()),
                            source_sha256=sha(self.original), size=sum(map(len, self.segments)),
                            binaries={name:sha((BIN / name).read_bytes()) for name in ["kerux","trust-share"]},
                            ffmpeg=subprocess.check_output(["ffmpeg","-version"],text=True).splitlines()[0])
        if self.paced:
            self.link = Path(self.endpoints.name) / "schedule.json"
            write(self.link, dict(bytes_per_second=math.floor(len(self.original)*2/600),
                                  seed=SEED, messages=0, bytes=0, available_us=0))
        self.provision(period=700 if self.paced else 45, seed=True)
        self.publish(control=self.control, seeker=True)
        self.deadline = max(self.file(f"public/{h}.agreement")["body"]["end"] for h in HOSTS)
        self.summary.update(edition=self.reference, cap=self.cap, inventory=self.groups,
                            pages=self.pages, data=self.data, setup_wall_s=self.at(),
                            setup_commands=len(self.calls))
        self.published = True
        self.note("published", blocks=len(self.pages)+len(self.data), cap=self.cap)
        self.open_film("society","club",self.wallet("jo"))
        self.buy()
        self.buy("reader","public/access")
        self.k("member-share","society-client",self.wallet("jo"),"jo/pass","jo/key")
        self.summary["approvals"] += ["Jo membership 100", "Reader membership 100",
                                       f"Jo cap {self.cap}", f"Reader cap {self.cap}"]

    def seed_range(self):
        # Jo chooses precisely the index and the payload for segment zero.
        first_bytes = len(self.segments[0])
        items = self.pages + self.data[:math.ceil(first_bytes / 262099)]
        assert all((self.root / "jo/session/blocks" / a).exists() for a in items)
        before = self.bill()
        self.summary["approvals"].append("Jo opts into a one-credit-per-KiB lease on the opening range")
        # These are Jo's actions for his own inventory, with no network admission changes.
        def seed(*args):
            self.calls.append(dict(at_s=self.at(),command="seed " + args[0],after_publication=True))
            return Operators.run(self,self.share,"swarm",*args).stdout
        (self.root / "jo/seed-list").write_text("\n".join(items))
        seed("agree",self.offer("seed"),self.wallet("jo"),self.root_id,
             "jo/session/blocks","jo/seed-list","public/seed.agreement")
        seed("place","society-client",self.offer("seed"),self.wallet("jo"),
             "public/seed.agreement","jo/session/blocks","public/seed.receipt")
        seed("permit","seed","seed","public/seed.agreement","reader")
        seed("announce","seed","seed",self.offer("seed"),self.root_id,"--ttl",3600)
        output = self.read_range("seed",0)
        assert output == self.segments[0]
        after = self.bill()
        assert before["delivery"] == after["delivery"] and before["membership"] == after["membership"]
        earnings = sum(p["body"]["paid"] for p in after["lines"]["body"]["earnings"])
        assert earnings == len(items)*256
        self.note("seed sale", credits=earnings, blocks=len(items))

    def read_range(self, host, index):
        return self.k("screen","society-client",self.wallet("reader"),"reader/pass","public/edition",
                      self.offer(host),"reader/session","--cap",self.cap,"--start",index,"--count",1)

    def seek(self, host):
        rows = []
        for index in ([40,12,40,40] if self.paced else [10,2,10]):
            start = time.monotonic()
            try:
                out = self.read_range(host,index)
                assert out == self.segments[index]
                ok = True
            except RuntimeError:
                if not (self.control and self.interrupted):
                    raise
                ok = False
            rows.append(dict(index=index,ok=ok,seconds=round(time.monotonic()-start,3)))
        return rows

    def status(self):
        return json.loads(self.k("screen-status","jo/session"))

    def play(self):
        self.player = Player(self.root / "jo/film.webm", self.paced)
        self.screen("--count",self.first,"--output","jo/film.webm")
        prefix = (self.root / "jo/film.webm").read_bytes()
        length = sum(map(len, self.segments[:self.first])) - (self.first - 1) * self.init_size
        assert prefix == self.original[:length]
        self.run("ffmpeg","-nostdin","-v","error","-xerror","-i","jo/film.webm",
                 "-map","0:v","-map","0:a","-f","null","-")
        self.note("first third",sha256=sha(prefix),segments=self.first)
        self.seed_range()
        cached = {p.name for p in (self.root / "jo/session/blocks").iterdir()}
        upcoming = next(a for a in self.data if a not in cached)
        candidates = [n for n in HOSTS if upcoming in self.groups[n]]
        lost = "alice" if self.control else min(candidates,key=lambda n:self.keys[n]["id"])
        remaining = ["alice"] if self.control else HOSTS.copy()
        if self.interrupted:
            self.close_studio()
            self.note("studio offline", resources=["Mira wallet","staging","source","society catalog"])
            if not self.control:
                self.stop(lost)
                remaining.remove(lost)
                self.note("household offline",host=lost,upcoming=upcoming)
                assert set(self.data).difference(cached).issubset(set().union(*(self.groups[h] for h in remaining)))
            self.screen("--resume","--output","jo/film.webm",*self.lost_reply("society-client"),
                        host=remaining[0],refuse="peer closed before reply")
            status = self.status()
            verified, = [t for t in status["spending"]["transfers"] if t["state"] == "verified"]
            assert (self.root / "jo/film.webm").read_bytes() == prefix
            assert any(p["output_bytes"]==len(prefix) for p in status["progress"])
            self.note("posting reply lost",request=verified["request"],progress=len(prefix))
            write(self.report / "fault-status.json",status)
            if self.control:
                self.stop(lost)
                remaining.clear()
                self.note("only delivery route offline",host=lost)
        before = self.bill()
        (self.root / "jo/key").unlink()
        self.rotate()
        self.summary["approvals"].append("Jo changes credential")
        self.open_film("library","shelves","jo/new")
        self.k("member-share","library-client","jo/new","jo/pass","jo/recovered")
        for h in remaining:
            permit = json.loads(self.renew(h))
            assert permit["body"]["viewer"] == self.new
            write(self.report / (h+".permit"),permit)
        self.note("library reissue",permits=remaining)
        for _ in range(2):
            self.k("reconcile-screen","library-client","jo/new","jo/session")
            assert self.bill(library=True) == before
        start = time.monotonic()
        with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
            seeker = pool.submit(self.seek, remaining[0] if remaining else "alice")
            if remaining:
                self.screen("--resume","--output","jo/film.webm",library=True,host=remaining[0])
            else:
                self.screen("--resume","--output","jo/film.webm",library=True,refuse="no reachable tracker")
            self.summary["seeks"] = seeker.result()
        self.note("suffix acquisition ended",seconds=round(time.monotonic()-start,2))
        self.summary.update(self.player.finish())
        output = (self.root / "jo/film.webm").read_bytes()
        complete = output == self.original
        assert complete == bool(remaining) and self.original.startswith(output)
        if self.paced and complete:
            assert self.summary["frames"] == 3000 and self.summary["last_frame_s"] >= 599
        self.summary.update(completed=complete, output_sha256=sha(output),output_bytes=len(output))
        if self.link:
            self.summary["link"] = self.file(self.link)
        self.note("decoder finished",complete=complete)
        for who in ["jo","reader"]:
            statement = self.bill(library=True) if who=="jo" else json.loads(self.k(
                "bill","society-client",self.wallet("reader"),"reader/pass"))
            write(self.report / (who+".bill"),statement)
            session = json.loads(self.k("screen-status",who+"/session"))
            write(self.report / (who+".status"),session)
        for _ in range(2):
            for service in ["payment","clearer"]:
                self.stop(service)
                self.start(service,service,advertise=False)
            self.k("reconcile-screen","library-client","jo/new","jo/session")
            assert self.bill(library=True) == self.file("report/jo.bill")
        self.note("reconciled twice after restarts")

    def accounts(self):
        return {n:json.loads(self.op("account","observer",self.wallet("observer"),self.key(n)))
                for n in ["jo","reader","mira",*HOSTS]}

    def close(self):
        for host in HOSTS:
            self.swarm("audit-retention","observer",self.offer(host),f"public/{host}.agreement",
                       f"public/{host}.receipt",0,f"report/{host}.audit")
        self.note("audits complete",seconds_to_close=max(0,round(self.deadline-time.time())))
        time.sleep(max(0,self.deadline-time.time()+.1))
        for host in HOSTS:
            self.swarm("settle-retention","clearer",self.offer(host),f"public/{host}.agreement",
                       f"public/{host}.receipt",f"report/{host}.audit",f"report/{host}.settlement")
        before = self.accounts()
        for name in ["payment",*HOSTS,"seed"]:
            role = "payment" if name=="payment" else "swarm"
            digest = self.op("rebuild",name,role)
            projection, = (self.root/name).rglob(".projection")
            projection.unlink()
            assert digest == self.op("rebuild",name,role)
        assert self.accounts() == before
        write(self.report/"accounts.json",before)
        self.note("projections rebuilt")
        shutil.copytree(self.public,self.report/"public")
        write(self.report/"calls.json",self.calls)
        self.summary.update(utc_end=time.time(),elapsed_s=self.at())
        write(self.report/"run.json",self.summary)


def run(root, case, paced):
    with Trial(root,case,paced) as e:
        e.prepare()
        e.play()
        e.close()
    return root / "report"


def export(root):
    """Use only public read operations to package the final verification chains."""
    report = root / "report"
    meta = json.loads((report / "run.json").read_bytes())
    cli = Path(os.environ.get("KERUX_EVIDENCE_CLI", BIN / "trust-share")).resolve()
    for viewer in ("jo", "reader"):
        proof = report / (viewer + ".evidence")
        if not proof.exists():
            evidence = subprocess.check_output([cli, "swarm", "evidence", root/viewer/"session"])
            proof.write_bytes(evidence)
    if not (report/"exposure.json").exists():
        exposures = {h:json.loads(subprocess.check_output([cli,"swarm","exposure",root/h]))
                     for h in [*HOSTS,"seed"]}
        write(report/"exposure.json",exposures)
    events = json.loads((report/"events.json").read_bytes())
    output = (root / "jo/film.webm").read_bytes()
    if sha(output)!=meta["output_sha256"]:
        raise ValueError("recorded output differs from screening")
    if meta["completed"]:
        subprocess.run(["ffmpeg","-nostdin","-v","error","-xerror","-i",root/"jo/film.webm",
                        "-map","0:v","-map","0:a","-f","null","-"],check=True)
    rebuild = any(e["event"]=="projections rebuilt" for e in events)
    if not rebuild:
        raise ValueError("projections were not rebuilt")
    from kerux_verify import audit
    money = audit(report)
    write(report / "reconciliation.json", money)
    row = {k:v for k,v in meta.items() if k not in ("inventory","data","pages","calls_after_publication")}
    row.update(money=money, rebuild_verified=rebuild, events=events,
               publisher_or_admin_calls=meta["calls_after_publication"],
               verification_binary=sha(cli.read_bytes()))
    return row


def summarize(rows):
    result = dict(cases=rows)
    if set(CASES).issubset(rows):
        modes = {}
        for name in ["single", "swarm"]:
            selected = [rows[name + "-" + state] for state in ["healthy", "interrupted"]]
            count = sum(int(row["completed"]) for row in selected)
            total = sum(row["money"]["committed"] for row in selected)
            paid = sum(row["money"]["total_paid"] for row in selected)
            modes[name] = dict(attempts=len(selected),completed=count,completion_rate=count/len(selected),
                               committed=total,paid=paid,
                               committed_per_completion=total/count if count else None,
                               paid_per_completion=paid/count if count else None)
        difference = modes["swarm"]["committed"] - modes["single"]["committed"]
        gained = modes["swarm"]["completed"] - modes["single"]["completed"]
        modes["additional_completions"] = gained
        modes["committed_difference"] = difference
        if gained > 0:
            modes["credits_per_additional_completion"] = difference/gained
        if len({rows[name]["source_sha256"] for name in CASES})!=1:
            raise ValueError("different sources in comparison")
        result["comparison"] = modes
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work",type=Path)
    parser.add_argument("--paced",action="store_true")
    parser.add_argument("--case",choices=CASES+["all"],default=CASES[0])
    parser.add_argument("--suite",action="store_true",help="run the short exit and all four paced controls")
    parser.add_argument("--existing",action="store_true",help="verify an existing trial directory")
    parser.add_argument("--summary",type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("the trials require Python assertions")
    root = args.work.resolve()
    if args.suite:
        jobs = dict(short=(root/"short",CASES[0],False))
        jobs.update({case:(root/case,case,True) for case in CASES})
    elif args.case=="all":
        jobs = {case:(root/case,case,args.paced) for case in CASES}
    else:
        jobs = {args.case:(root,args.case,args.paced)}
    if not args.existing:
        if root.exists() and any(root.iterdir()):
            parser.error("choose an empty trial directory or use --existing")
        with concurrent.futures.ThreadPoolExecutor(max_workers=len(jobs)) as pool:
            scheduled = [pool.submit(run,*job) for job in jobs.values()]
            for job in scheduled:
                job.result()
    rows={case:export(job[0]) for case,job in jobs.items()}
    result = summarize(rows)
    summary=args.summary or root/"measurements.json"
    summary.write_text(json.dumps(result,indent=2)+"\n")
    print(summary)


if __name__ == "__main__":
    main()
