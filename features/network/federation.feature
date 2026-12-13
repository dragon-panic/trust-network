Feature: One network chooses exactly which decisions of another to recognize

  Scenario: One subject travels without its placements or other personas
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she creates notes and signs the Friday note
    And she checks the home note and service before joining an independent family network
    And home offers only the personal credential and family verifies the signed terms
    Then family recognizes one subject without admission, other personas or transitive authority
    When family separately permits introductions and grants its supper note
    Then a source rotation requires a fresh offer before the new credential works at family
    And withdrawal survives a lost reply and old evidence cannot restart recognition

  Scenario: A recipient can stop relying on one placement while retaining the credential
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she creates notes and signs the Friday note
    And she checks the home note and service before joining an independent family network
    And home offers only the personal credential and family verifies the signed terms
    When family accepts and then stops relying on the separately named notes placement
    Then a credential dispute blocks introductions independently of that placement

  Scenario: Unreachable peers cannot silently extend a time-limited agreement
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she creates notes and signs the Friday note
    And she checks the home note and service before joining an independent family network
    Then a short recognition decision expires locally with the source offline
