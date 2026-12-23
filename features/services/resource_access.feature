Feature: Each application gets only the access Mira chose

  Scenario: A player can open one film from a media service
    Given Mira saved two films and granted the player access to one entry
    When the player opens that entry through the SDK
    Then it sees the selected edition and note
    And it cannot list the watchlist, learn its size or start paid playback without a pass

  Scenario: An edit between the snapshot and first poll reaches the subscriber
    Given the society has a watchlist snapshot and its cursor
    When Mira edits a note before the society's first poll
    Then polling from the snapshot cursor returns the edit

  Scenario: A notification grant reveals no record contents
    Given the society may receive notices but cannot read the entries
    When Mira updates a private note
    Then the society receives the permitted change notice without the note
    And a request for the record body fails

  Scenario: Stopping a local watch withholds a queued notice without withdrawing the grant
    Given the society may receive notices but cannot read the entries
    When Mira updates a private note
    Then a local stop withholds the queued notice and a fresh watch can poll it again

  Scenario: The society loses updates while its reading grant survives
    Given the society has separate read and subscription grants on an open circuit
    When Mira withdraws the subscription grant
    Then the next poll on that circuit fails
    And after restart the society can still read the list
    And replaying the withdrawn grant cannot resume updates

  Scenario: Permission to submit an edit cannot sign it for Mira
    Given Mira lets a delegate submit watchlist edits
    When the delegate submits an edit signed only by the delegate
    Then the IDS refuses it and the entry revision stays unchanged

  Scenario: Filing evidence does not activate it
    Given the player has no grant to list the watchlist
    When Mira stores a copy of an unaccepted grant and a proposed credential
    Then the player still cannot list the watchlist
    And the IRS still recognizes Mira's existing key

  Scenario: Observe uses an installation credential while Mira edits Friday
    Given Mira has Friday and Saturday notes in one catalogued collection
    And Mira reserves a separate Observe credential for one installation
    When the owner and dedicated reader inspect the same private activity
    Then only a delegated writer can replay Mira's signed Friday edit after reply loss
    And the reader keeps its grants across rotation and loses each independently
    And blocking Observe withholds a late page while service grants need separate withdrawal

  Scenario: One owner opens separate circuits for activity and a Friday edit
    Given Mira has Friday and Saturday notes in one catalogued collection
    And Mira reserves a separate Observe credential for one installation
    When Mira opens disjoint owner sessions for Observe and the Friday editor
    Then only the approved Friday session recovers the lost edit without widening access
    And blocking the restricted owner session stops delivery and reopening but preserves ownership
    And a provider move stops the open session and the old pin prevents automatic reconnection

  Scenario: Mira reaches the same private operator over a configured route
    Given Mira's activity and notes have signed routed placements
    When the owner, dedicated reader and restricted owner follow the same routed activity
    Then a new grant cannot widen the reader's circuit and withdrawal stops its next poll
    And only the Friday editor recovers a lost reply after the routed operator restarts
    And the routed client respects the provider pin, admission withdrawal and key rotation
