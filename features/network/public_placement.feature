Feature: Disclose one placement and release one selection
  Scenario: A stranger can read home without a grant, then sees its suspension and return
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    Then only an explicitly released home is visible to another enrolled reader

  Scenario: A Friday move and a Saturday correction
    Given independent operators for a directory and two storage services
    Then Jo keeps the original review and sees one correction after the publication moves
