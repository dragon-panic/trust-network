import tempfile
from pathlib import Path
import unittest

from connections import check_connections


class Connections(unittest.TestCase):
    def test_review_each_dial_even_in_a_fixture(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work, "target/checkout")
            fixture = root / "tests/acceptance/collection_exit.rs"
            fixture.parent.mkdir(parents=True)
            approved = "use service_host::endpoint::pipe; fn test() { pipe::connect(p); }"
            fixture.write_text(approved)
            self.assertEqual(check_connections(root), [])
            fixture.write_text("use transport::pipe as p; fn test() { p::connect(path); }")
            self.assertTrue(check_connections(root))
            for imported in ("connect", "{connect}", "{self, connect}", "*"):
                fixture.write_text("use transport::pipe::" + imported + "; fn test() { connect(p); }")
                self.assertTrue(check_connections(root), imported)
            for extra in ("pipe::connect(p)", "x.connect_local()", "use transport::pipe as local;",
                          "use transport::{pipe::{connect as dial}};", "use std::os::unix::net::UnixStream as U;"):
                fixture.write_text(approved + "\n" + extra)
                self.assertTrue(check_connections(root), extra)


if __name__ == "__main__":
    unittest.main()
