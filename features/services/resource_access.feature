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
