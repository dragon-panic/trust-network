# 0048. Bound admission for public Directory reads on established circuits

Accepted on 2026-12-17.

Even when the [record Directory](0047-public-mirrors.md) has every signature and byte needed for a public answer, rechecking circuit admission at the IRS for each frame makes a hit depend on that origin. One hit can require two frames when the reader requests an evidence bundle by digest.

## Decisions

- Let the network authorize up to 60 seconds of public discovery on one authenticated `directory/1` circuit. Bind the admission answer to the introduction and fresh IRS request. Start the monotonic timer before sending that request. A plain admission gives zero reusable time.
- Check the encrypted frame's circuit, sequence, query pattern and decoded operation. Only discovery, local replica reads and bundle retrieval qualify. Keep fresh admission for commands, ordinary Directory records, all other profiles and new circuits. A later admission can grant another interval.
- Keep evidence expiry independent. A fresh challenge still goes to both authorities. Reject stale answers even on an admitted circuit.

## Consequences

A network revocation or credential change can take up to one minute to stop these public reads on a remote circuit. This interval also bounds how long a reader can keep using an established connection during a network outage. Existing service grants retain their own cutoffs. [The circuit](../../services/circuit/src/lib.rs) enforces the distinction before application dispatch. [The outage scenario](../../features/services/public_mirrors.feature) keeps a circuit open across shutdown.
