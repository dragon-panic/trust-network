"""Sign the trial's two media examples with the public graphics fixture key."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess

g = Path(__file__).resolve().parent.parent
t = Path("target/graphics")
subprocess.run(["sh", g/"river/build.sh"], check=True)
subprocess.run(["sh", g/"kit/build.sh", g/"club/club.rs", "--cfg", "programme",
                "-o", t/"club.wasm"], check=True)


def item(file, feature, alternative, *captions):
    return dict(file=file, feature=feature, alternative=alternative,
                captions=[dict(ms=ms, text=text) for ms, text in captions],
                sha256=sha256((g/"assets"/file).read_bytes()).hexdigest())


for app in ("river", "alternate", "club"):
    club = app == "club"
    view = json.loads(Path("guest-kit/compat/a2ui/graphics/map.json").read_text())
    if club:
        form = view["createSurface"]
        form["surfaceId"] = "friday"
        title, drawing, choices, first, one, second, two = form["components"][1:]
        title["text"] = "River Trio · Friday programme"
        drawing["id"] = form["components"][0]["children"][1] = "tables"
        drawing["@accessibility"] = dict(label="Seating map", description=
            "The stage is above the tables. Select a seat, then choose Reserve seats separately.")
        drawing["companionActions"] = choices["children"] = ["left", "right"]
        first["id"], second["id"] = "left", "right"
        one["text"], two["text"] = "Table 1 on the left", "Table 2 on the right"
    track = (item("interview.opus", "audio-opus/1", "Backstage interview",
                  (0, "Where did you first play together?"), (2300, "In the mill, on a Friday night."))
             if club else item("music.opus", "audio-opus/1", "River Trio instrumental excerpt"))
    media = [
        item("photo.png", "image-png/1", "Wheat and a wooden scoop at the mill"),
        track,
        item("film.webm", "video-webm/1", "Four-second projection test",
             (0, "Colour bars and a steady tone"), (2000, "The test pattern moves")),
        item("cue.opus", "cue-opus/1", "A short wooden knock"),
    ]
    required = ["drawing/1"] if club else ["drawing/1", "resources/1", "ticks/1"]
    options = dict(required=required, optional=[m["feature"] for m in media] + (["reserve-review/1"] if club else []),
                   width=8, height=8, media=media)
    for name, value in (("options", options), ("view", view)):
        (t/name).write_text(json.dumps(value))
    subprocess.run([t/"release/trial", "sign", t/"options", t/"view",
                    t/(app+".wasm"), g/"mill.rgba", t/(app+".pkg")], check=True)
