Feature: Independent operators decide whom to serve

  Scenario: The library recognizes only selected records from the society
    Given two network directories, a separate identity service and a moving catalog
    When the library imports a conflicting record and Jo changes credentials after its withdrawal
    Then the unrelated reader retains access and both networks reject Jo's old credential

  Scenario: A paid member changes credentials with a delivery still outstanding
    Given an empty installation for an independent screening
    When Jo rotates after the studio disappears and asks the library and surviving homes for the film
    Then Jo recovers the same cut and 1024 posted credits plus 256 reserved exhaust the original limit
    And withheld delegation and a refused permit stay refused while cached playback survives key service downtime

  Scenario: A custodian loses the read model used for spending decisions
    Given a credit stream spanning two snapshot intervals
    When the custodian loses its projection and then reads a torn replacement
    Then fresh replay gives the same balance and projection digest without a new journal entry

  Scenario: A publisher withdraws a paid delegation while one household is offline
    Given an empty installation for an independent screening
    When Mira retries the withdrawal while Jo presents a previously signed confirmation
    Then the delegate, key service and all three households enforce and sign their own withdrawals
