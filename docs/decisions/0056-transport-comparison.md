# 0056. Compare the same reader programs across isolated transports

Accepted on 2026-12-20.

[ADR 0054](0054-offline-acceptance-programs.md) separates acceptance builds from execution. Testing an ordinary debug reader on a virtual link and a different program over local pipes changes two variables. A disconnect after withdrawal could also look like successful access control if the test only checked that the command failed.

## Decisions

- Include the SDK [reader](../../experiments/network/lab/reader.rs) in the acceptance build. The [IPC launcher](../../tests/sandbox/launcher.c) pins the full set. For direct notes the [network launcher](../../tests/netlab/launcher.c) pins only the four participating programs, their manifest and the role script. Each guest verifies its mounted files. Keep Cargo, checkout code and network administration in separate contexts.
- Run one [owner and reader sequence](../../experiments/network/lab/note.py) after local or LAN setup. Check signed evidence and the winning enrollment inside each installation. Require the item refusal on the original handle, a fresh read and a read after restart. Preserve the [LAN restrictions](0052-reader-attachment.md) independently.
- Record bounded decisions, verification results, program and script digests and path evidence. The [checker](../../experiments/network/lab/check.py) requires all four successful exits, validates each trace, then compares the common operations. Compare a new operation only where both endpoints intentionally support it.

## Consequences

Fresh identities, timestamps and traffic counts may differ. A matching digest identifies bytes and says nothing about who prepared them. Keep the launcher copies under operator control. A missing device or launcher leaves the comparison incomplete. Ordinary offline acceptance still requires no IP sockets. Workspace tests build their own example and exercise a second live trial without withdrawal.
