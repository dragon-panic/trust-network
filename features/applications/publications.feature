Feature: A signed selection and a private follow

  Scenario: A change in wording leaves the reader's alerts alone
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    Then she approves one home document and follows its retained entries privately
