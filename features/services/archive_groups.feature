Feature: Readers can disclose ordered ciphertext addresses for partial discovery

  Scenario: An Archive combines individual advertisements
    Given Mira initializes home without an external operator
    Then three suppliers advertise by hash and a missing position can be restored

  Scenario Outline: An Archive combines signed masks over <width> positions
    Given Mira initializes home without an external operator
    Then the Archive restores a gap in a group of width <width> and finds another supplier when a mask goes stale

    Examples:
      | width |
      | 32    |
      | 64    |
