Feature: One provider resolves a signed multi-value key

  Scenario: An independent client can use a local store or a peered directory
    Given Mira initializes home without an external operator
    When two publishers record opaque values in an independent directory
    Then the same outside client reads both values through one provider with no access to its peer
    And a withdrawal survives replay and an interrupted lookup is incomplete
