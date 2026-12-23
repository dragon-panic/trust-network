# Calculator

The [calculator service](../../services/calculator/) answers one query. A screening room client supplies the sizes of two groups. The service adds two signed 64-bit integers and rejects an overflow. The caller decides whether the result fits the room. The query reserves no seats.

The [profile catalog](../../crates/trust-protocol/src/profiles.rs) maps the operator role `calculator` to `addition/1`. The [Add permission](../protocols/permission-inventory.md) covers a query to that service. The [handler](../../services/calculator/src/lib.rs) checks the destination credential and interaction pattern before performing the addition.

The lab can dispatch directly or start [trust-calculator](../../services/calculator/src/main.rs) to serve a session on standard input and output. Both paths use the same handler. Follow the [native client exercise](../applications/first-application.md) to check the result as Mira and see a refusal for the observer. The [independent client test](../../tests/architecture/verify.sh) exercises both callers.
