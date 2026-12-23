"""Drive the independently authored print display against the signed service trial."""
from pathlib import Path
import tempfile
import time

from desktop_lab import require_offline
from print_display import Display
import presentation


class Transcript(presentation.Window):
    def __enter__(self):
        self.screen = Display()
        return super().__enter__()

    def read(self):
        super().read()
        text = self.screen.show(self.view)
        assert self.view["context"] in text
        if self.view["kind"] == "review":
            assert self.view["deny_label"] in text
            assert self.view["allow_label"] in text
            assert all(row[:20] in text for row in self.view["rows"] if row.isalnum())
        if self.view.get("public_description"):
            assert self.view["public_description"] in text

    def send(self, action, ticket=None, **fields):
        current = self.view["ticket"]
        if ticket is not None:
            # Simulate a queued response retiring locally and independently
            # verify that even a display sending it cannot advance the host.
            try:
                self.screen.respond(action, ticket=ticket, **fields)
            except ValueError:
                return super().send(action, ticket, **fields)
            raise AssertionError("display emitted stale response")
        if action == "allow":
            self.screen.reached_end(current)
            time.sleep(.26)
        reply = self.screen.respond(action, ticket=current, **fields)
        assert reply == dict(ticket=current, action=action, **fields)
        super().send(**reply)


if __name__ == "__main__":
    require_offline()
    with tempfile.TemporaryDirectory() as folder:
        presentation.trial(Path(folder), Transcript)
