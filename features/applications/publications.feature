Feature: A signed selection and a private follow

  Scenario: An editor moves to dedicated storage without changing its release link
    Given independent operators for a directory and two storage services
    Then Notes can recover a lost submission, a lost public release and a lost listing independently

  Scenario: A change in wording leaves the reader's alerts alone
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    Then she approves one home document and follows its retained entries privately

  Scenario: Correcting a post leaves the exact citation in yesterday's list intact
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    Then she corrects a separate work without silently changing its listed cut

  Scenario: A club editor cannot admit herself as a reader
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    Then only the club authority can replace the editor's seat at its current revision
