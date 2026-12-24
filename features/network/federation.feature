Feature: A visitor acts only through a locally recognized identity

  Scenario: Private evidence gives no key, placement, circuit or transitive authority
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she creates notes and signs the Friday note
    And she checks the home note and service before joining an independent family network
    And home offers only the personal credential and family verifies the signed terms
    Then family keeps one assertion without recognizing the home subject or reissuing the key
    When family grants its supper note to a separate local persona
    Then a source rotation and a fresh offer leave the local credential untouched
    And withdrawal survives a lost reply and ends only the evidence agreement

  Scenario: An accepted placement cannot change the destination directory
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she creates notes and signs the Friday note
    And she checks the home note and service before joining an independent family network
    And home offers only the personal credential and family verifies the signed terms
    When family accepts and then stops relying on the separately named notes placement
    Then stopping the credential agreement leaves the family enrollment unchanged

  Scenario: Unreachable peers cannot silently extend a time-limited agreement
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she creates notes and signs the Friday note
    And she checks the home note and service before joining an independent family network
    Then a short evidence agreement expires locally with the source offline

  Scenario: A cooperative sponsors one visit to the workshop
    Given Lee applies for Visiting Students with an independent workshop credential
    When the synchronizer retries after losing the first enrollment reply
    Then reciprocal identity links alone give no channel rights
    When the cooperative disconnects and Lee reads the water channel
    Then a shorter signed visit expires locally and a delayed update cannot restore access
    And after reconnection withdrawal preserves a direct seat and Lee's cooperative identity

  Scenario: Family chooses one operator key for a peer GUID
    Given family accepted a credential under an earlier authority for home's GUID
    When a participant replaces the attachment and proposes fresh evidence from the other authority
    Then only an explicit operator decision selects the new key and keeps the old evidence
