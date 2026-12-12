Feature: A screening survives interrupted delivery and a change of catalog

  Scenario: Clearing reconciles positions and pays each new part of the release once
    Given a funded screening for a two-block 6000-unit cut
    When the reader files position zero and the host files only position one
    Then zero bytes and zero creator units have matched
    When the host files both positions twice and the clearer reopens its journal
    Then 4096 bytes and 4051 creator units have matched
    When the reader finishes at the other host and requests an overlapping rendition
    Then the hosts earn delivery on 4096 and 8192 bytes and the creator earns 900 cents
    And another delivery that would exceed the shared allowance is refused

  Scenario: A dead list earns nothing and a referral dispute holds only its share
    Given a funded screening for a two-block 6000-unit cut
    When the first catalog supplies three dead lists and the second introduces a delivering host
    Then the node earns 4096 bytes and the author earns 810 cents while 90 await lookup evidence
    When the successful catalog files its delayed answer twice
    Then only the second catalog earns the 90 cents
    When a competing signed first selection also reconciles against a delivery
    Then the hosts keep their delivery and only the 90 cent referral awaits judgment

  Scenario: A fresh player obtains an existing member's release after the original studio exits
    Given two catalogs carry the same paid cut with a surviving publisher-authorized key desk
    When the studio and first catalog disappear and a new player presents the existing membership
    Then its file matches the release and another viewer cannot redeem the same membership

  Scenario: Price one household's month under two different offers
    Given a household with 32 delivered hours including a stopped stream and an access membership
    When the month is priced under the subscription and metered offers
    Then both statements distinguish delivery, covered minutes, local replay and explicit support

  Scenario: A real fan and a promoted allocation can look identical in the receipts
    Given two months with identical delivery quantities and destinations
    When only one has separate evidence of a paid inducement
    Then only the documented promotion loses automatic creator weight

  Scenario: The fictional film society can close a season offer and price its availability trial
    When the society closes conditional pledges and runs its seeded paid-fallback comparison
    Then 254 confirmations fund the season and 249 lapse without collection
    And the society accounts for staff time and paid bytes per additional on-time screening

  Scenario: Two hosts reconcile concurrently against the same remaining allowance
    Given a funded screening for a two-block 6000-unit cut
    When two hosts race their signed reports for the last 4096 bytes
    Then exactly one report wins and a conflicting later claim leaves its credit intact
