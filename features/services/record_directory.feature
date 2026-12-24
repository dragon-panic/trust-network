Feature: One provider resolves a signed multi-value key

  Scenario: An independent client can use a local store or a peered directory
    Given Mira initializes home without an external operator
    When two publishers record opaque values in an independent directory
    Then the same outside client reads both values through one provider with no access to its peer
    And a withdrawal survives replay and an interrupted lookup is incomplete

  Scenario: A private watch follows authorized announcements at one Directory
    Given Mira initializes home without an external operator
    When two publishers record opaque values in an independent directory
    And the workshop separates announcing from observing a private topic
    Then the reader catches a missed change after cancelling and loses the next poll on withdrawal
    And a replacement Directory reports a gap until the reader refreshes renewed announcements
