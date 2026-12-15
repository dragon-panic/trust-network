Feature: An Archive sells ciphertext by hash

  Scenario: An independent supplier serves two admitted buyers without discovery services
    Given independent operators for a directory and two storage services
    When both IDS operators stop and a block supplier enrolls without placement
    Then two outside buyers obtain the same block by hash after the supplier restarts

  Scenario: Availability and circuit routes can change independently
    Given Mira initializes home without an external operator
    Then two suppliers advertise a common block in two directories and one withdraws

  Scenario: A reader resumes the same encrypted recording after losing a supplier
    Given Mira initializes home without an external operator
    Then three partial suppliers cover one recording and losing coverage identifies the missing block
