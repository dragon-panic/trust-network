# Appendix A. What a service profile must make decidable

This design example uses a captioning job. The Rust [production scenario](../../features/services/production.feature) exercises the same handoff with a [file inspection](../../services/runner).

On Monday, Jo orders captions for a film on behalf of its director, Mira. The captioning service accepts the order just as Jo’s laptop loses its connection. On Tuesday, Jo leaves the production and Mira revokes Jo’s purchasing authority. On Friday, another editor needs the captions for the screening. Can she collect them? Which cut do they belong to? Does Mira owe the fee?

The **Trust Internet** is a federation of independently governed networks. Each network decides which identities, credentials, and authorities it recognizes. A **circuit** gives an actor an authorized way to communicate with a service. A **claim** is an authenticated assertion that can be attributed to its issuer. A **service profile** gives the parties a common account of what a request means, what effects it can have, and how someone can determine the outcome. Two independent captioning services could adopt the same profile, charge different prices, and use different software. Whichever provider accepted Monday’s order, the editor should be able to recover it by following the published rules.

## Who can commit what?

Mira gives Jo a **grant** permitting Jo to order captions for the production up to an agreed price per cut. The offer identifies the cut, the promised result, and the event that earns the fee. Jo’s acceptance cites those exact terms. The captioner controls admission to its work queue. The archive controls access to the audio. The payment service controls the reserved funds. The archive can grant the captioner access to the audio for cut 7 until Friday. The production can authorize the payment service to set aside a stated amount for that order. Only an instruction permitted by those funding terms can draw on the reservation. Each service can check the grant for the action it is being asked to take.

A profile should tell a caller how to discover an operation, the permission and scope it requires, and the observable effect of success. If two requests compete for the last of a budget, the service holding that budget decides which charge it can accept. The film society can schedule the screening while that decision is pending, provided its own terms allow it. Neither decision requires the entire network to agree on which happened first.

## What can a stranger establish from a receipt?

At the screening, a host signs a statement saying it sent the film. The theater signs a statement saying which bytes it received. A later customer can inspect both accounts. The theater was in a position to observe delivery. Whether anyone watched the film would require a different observation. If the host’s fee depends on confirmed delivery, the agreement should say whose observation counts and what happens when the accounts disagree.

The host keeps the theater’s original signed receipt with the delivery terms it cites. If a projectionist signed on the theater’s behalf, the host also needs evidence that the theater authorized that person to acknowledge delivery at the time. A later customer can verify the signature, check that authority, and read precisely what the projectionist observed. The host can take the theater’s signed reference to its next customer. A customer planning an outdoor festival can give that reference whatever weight a successful indoor screening deserves. That is how a provider acquires a reputation across networks while each customer keeps its own judgment.

## When did the authority apply?

Suppose the captioning profile makes a purchase effective when the service records its acceptance, and makes a revocation effective for new purchases when the service records the revocation. The service can show that it accepted Jo’s order at entry 40 and recorded Mira’s revocation at entry 41. Under those terms, Monday’s order stands and a later order under Jo’s old grant is refused. Another service might apply revocations when it adopts its next published authorization snapshot. Mira needs to know which cutoff she is buying.

An independent reviewer needs evidence that places the act relative to that cutoff. The agreement might recognize the service’s signed record or an independent witness. Jo’s own date on an order leaves open whether Jo signed it after leaving the production. If the available evidence cannot settle that question, the reviewer can report that historical authority is undetermined.

## Which edition does the reference identify?

The theater books cut 7. A subscriber follows Mira’s current release. Both references serve a purpose when Mira publishes cut 8 on Thursday. The booking cites Mira’s signed release for cut 7, which includes a digest computed from the film bytes. The theater can compute that digest from its preserved copy and compare it with the one Mira signed. The subscriber needs sufficiently fresh evidence from the party authorized to publish Mira’s current release. An archive can have an impeccable copy of cut 7 and a week-old answer to the subscriber’s question.

The caption order should bind the exact input edition. On Friday, the editor can collect the captions for cut 7 even if the timing has changed in cut 8. An attempt to attach those captions to a project that has since been recut should report the revision conflict. The same distinction matters when Mira moves her work. Moving the project transfers custody and, by agreement, authority to accept edits. Authority to replace Mira’s identity credentials belongs to a separate arrangement.

## What survives a lost reply?

Before submitting the order, Jo’s client saves a production-scoped order reference that the next authorized editor can recover. At acceptance the captioner durably binds that reference and the accepted terms to one job. Within the profile’s retry period, the same authorized submission returns the recorded outcome. Reusing the reference with a different cut or fee produces a conflict. The profile also states how long the result is available for pickup.

On Friday, the new editor authenticates with her own credential and presents her grant to collect the production’s results. The shared order reference identifies the job. Her grant determines whether she may receive the private transcript. She can recover the result even though Jo never received the reply containing the captioner’s job number. The payment service likewise recognizes repeated instructions for the same earned fee and reports the existing posting.

## What does replacing a provider require?

A clearinghouse can calculate what the captioner earned. A payment service holds the funds and executes an authorized instruction. Before committing the money, Mira needs to know whether her payment service will honor **this clearinghouse’s** instructions for **this agreement**. Two providers can each implement a published interface and still have no agreement to recognize each other.

Profiles can express a dependency on a named provider, any provider implementing a particular profile revision, or a provider admitted under a network’s rules. Record which provider and terms the parties selected. Then test a change while money is still reserved. Mira may choose a new payment service for her next production. Moving the existing reservation requires a disposition the original custodian can execute and any consent the agreement requires. A practical exit test takes the old operator offline and asks which records the parties can still verify and which obligations still require its cooperation.

## Who pays to find out?

Mira pays a host to keep the film available through Friday. She can test delivery by requesting randomly chosen blocks and checking the bytes by a deadline. A test of 100 blocks at 256 KiB each costs 25 MiB of transfer. Repeating it every hour spends that bandwidth even if the host performs perfectly. A timeout records what the auditor failed to receive by the deadline. It leaves the cause open. The auditor compares each returned block with the digest recorded for it when the host accepted the inventory. A complete, timely match establishes delivery of the sampled blocks on that occasion.

An offer can specify who may audit, the sample size and frequency, the transfer included in the fee, and who decides a disputed result. A host paid per audience delivery also needs a way to account separately for audit traffic. Otherwise a customer testing availability can generate royalties without holding a single screening. The cost of obtaining evidence belongs in the bargain alongside the cost of making a wrong decision.

## A fitness test for independent implementations

Give two implementers the same profile, scoped grants, and offer. For this test, making the captions for cut 7 available earns one fixed fee. The parties agree to accept the captioner’s signed completion record and an authorized editor’s signed acknowledgment of successful pickup as evidence. Both records cite the same order and identify the same output. Run the following sequence against each implementation.

1. Let Jo submit the order. Drop the connection after acceptance and before the reply. Retry the identical request while Jo’s grant is still effective. Both attempts resolve to one job.
2. Revoke Jo’s purchasing grant under the declared cutoff. Have Jo accept an otherwise eligible offer for another cut within the price limit. The service denies the purchase under the revoked grant. The production can still establish who authorized the accepted job and on what terms.
3. Publish cut 8. Give the second editor the saved order reference and her own pickup grant. She can retrieve the captions for cut 7. A caller holding only the reference is denied. An attempt to attach them against the former project revision leaves cut 8 intact.
4. Give both signed records to the clearinghouse. Have it issue an instruction against the production’s reservation for the agreed fee, then deliver that same instruction twice. The parties can identify one earned fee and one posting. A reviewer given only Jo’s dated assertion and no evidence recognized by the ordering policy reports the gap in historical authority.

The two implementations can use different databases, transports, and internal job numbers. By Friday, the editor should have the captions the theater booked, and Mira should be able to account for the charge from records the production was entitled to keep.
