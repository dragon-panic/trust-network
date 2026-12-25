# 5. Anatomy of a connection

[How the Trust Protocol works](README.md) · [Previous · Identity](identity.md) · [Next · Requests](requests.md)

Jo’s laptop can reach the computer that keeps Mira’s notes. That machine also runs a directory and a service for the class discussion. How does Jo know which service answered? How does the service know Jo intended to contact it on the network called Home?

A **stream** carries bytes in both directions. A **circuit** is an authorized conversation between an actor and a service on a selected network. The two ends agree on credentials, a service profile and a key to protect their messages. A network can refuse a circuit while the underlying connection works perfectly.

## Reach a listener

Jo starts with a trusted credential for Home and a way to reach its Identity Resolution Service (IRS). This initial arrangement is called [attachment](../../design/trust-network-design.md#attachment-and-bootstrap). For example, an invitation can carry the public key and contact details. Jo checks the invitation’s fingerprint with the operator independently. He now knows whose answers to trust about the other services.

A **service profile** names the rules of a conversation. A **connection method** tells the caller how to reach the other end. The same service can speak the same profile over several methods. A method has a versioned name and an endpoint whose meaning depends on that name.

| Method | What the endpoint names | What must be available to the caller |
| --- | --- | --- |
| `local-fifo/1` | A place to meet on one computer | Access to the same local named pipes |
| `tn-route/1` | A destination GUID | An approved route for this network, service, profile and destination |

A signed service registration can advertise several methods. A private collection lookup gives the specific provider and access point for that collection. Jo chooses a supported, locally permitted way to reach the destination. A remote service cannot make Jo open an arbitrary path on his own machine by signing the path. See [how the computers connect](../../concepts/computers.md).

## Introduce the two ends

Jo needs one circuit to ask the IRS who keeps Mira’s notes and another to ask the assigned Identity Data Service (IDS) for Friday’s note. Here is the second opening. The arrows show decisions and messages. The network and service can perform their parts on the same computer.

```text
Jo                            IDS                     Home
 |── signed introduction ─────►|                       |
 |                             |── check admission ───►| NCS
 |                             |◄── decision ──────────|
 |◄── signed welcome ──────────|                       |
 |◄── confirm any limits ─────►|
 |◄── encrypted requests ─────►|
 |       and replies           |
```

**Jo signs the introduction.** His credential identifies the caller. The body has schema `ncs/connect/2`. These fields appear in signing order.

| Field | What Jo selects |
| --- | --- |
| `profile` | The circuit protocol, including whether a limit exchange is mandatory |
| `service_profile` | The operations he expects at the destination, here `ids/2` |
| `network` | Home’s GUID and public key |
| `service` | The assigned IDS provider’s GUID and public key |
| `recipient` | A fresh 32-byte public key for receiving this circuit’s secret |

Suppose a second operator claims Home’s GUID and recognizes the same Jo and IDS. An introduction for that operator names a different network key. The original authority can reject it even though Jo’s signature verifies.

**Home checks admission.** The Network Circuit Service (NCS) checks the network, both parties’ current credentials and participation, Jo’s signature and permission for this caller to contact this service. Permission for the IRS and permission for the IDS are separate decisions.

**The IDS signs the welcome.** Its `ncs/established/1` statement contains the digest of Jo’s signed introduction (`request`), a new circuit GUID (`circuit`) and a fresh session key sealed for the recipient (`sealed_key`). Jo checks the expected service signature and request digest before recovering the key. An old welcome refers to a different introduction.

## Limit the conversation

With an ordinary circuit, the parties can now exchange service messages. In a **restricted circuit** the caller signed a requirement to agree on limits first. The caller’s first encrypted command carries `ncs/limit/1`, the service profile and a list of permitted actions. Each entry combines a permission, an exact resource scope and the event schema for a subscription, or null otherwise.

For Friday, the list can contain just one entry. In plain language, Jo will use this circuit only to query `Read` on Mira’s Friday item. The IDS must confirm the same list in the same order. A missing or changed confirmation ends the opening. A caller that required a limit cannot silently retry without one.

The limit stays fixed until the circuit closes. Even if Mira later gives Jo permission to list the collection, he needs a different circuit to use it. Conversely, if she withdraws Friday’s grant, the limit alone gives Jo no right to the words.

Admission is checked again for each private request. Suspending Jo at Home can therefore stop his next read on an open circuit. A [public discovery exception](../../protocols/permission-inventory.md#bootstrap-and-public-access) permits up to 60 seconds of reuse for discovery, replica and bundle queries on an established circuit to a separate record directory. See [restricted circuit formats](../../protocols/authorization.md#open-a-restricted-circuit) for the exact mode names, limits and confirmation rules.
