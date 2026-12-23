Feature: Mira controls the current revision of each identity record

  Scenario Outline: Recover Friday after the provider accepts an edit but its reply disappears
    Given Mira has Friday and Saturday notes in one catalogued collection
    And the confined worker reads Friday at revision one
    And the SDK caller has activity recording <mode>
    When the reply to Friday's signed second revision disappears in transit
    And the provider restarts before the client recovers the outcome
    Then only an authorized retry returns the original signed reference
    And different text at revision two conflicts and Friday has one change notice

    Examples:
      | mode |
      | on   |
      | off  |

  Scenario: A schema query returns only watchlist entries
    Given Mira has two watchlist entries and a rating in one collection
    When she requests watchlist entries one per page
    Then the two pages contain both entries exactly once and no rating
    And each entry verifies against Mira's key and its requested address

  Scenario: A lost reply does not create a second edit
    Given two signed edits both expect revision 3 of the same entry
    When the IDS commits one edit and loses its reply
    And the client retries both edits after the IDS restarts
    Then the winning edit returns its original reference
    And the other edit fails with a revision conflict
    And the entry has exactly four revisions

  Scenario: A delayed edit cannot undo a removal
    Given Mira signed a removal at revision 5
    And the IDS committed the removal
    When an edit expecting revision 4 arrives
    Then the IDS refuses the edit
    And a watchlist query omits the removed entry

  Scenario: Updating a route leaves service offers intact
    Given a service advertises two profiles alongside its route
    When the service publishes a replacement route
    Then a client can retrieve both original signed advertisements and the new route

  Scenario: Rotation stops a former signer on an open circuit
    Given Mira has two watchlist entries and a rating in one collection
    When Mira rotates her key during a watchlist session and tries the former key
    Then the rejected edit leaves her original entry intact

  Scenario: Filling a storage quota does not stop key lookup
    Given Mira has two watchlist entries and a rating in one collection
    When the IDS refuses a fourth revision under its three revision quota
    Then the directory still resolves Mira's signing key

  Scenario: Six maximum-size values fit in an encrypted reply
    Given Mira fills a page with maximum-size values
    When a second process serves the page over a resource circuit
    Then the reader verifies all six complete values
