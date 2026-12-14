Feature: A local simulation with no installed applications or network

  Scenario: Jo can stop and return to the same selection
    When Jo selects the second local item, redraws, approves Play, pauses, resumes and stops
    Then the simulated clock holds during pause and the second row keeps focus after one start

  Scenario: A refusal cannot turn into permission later
    When Jo declines Play, tries an unavailable presenter and restores it
    Then only a new Play and approval start the simulated item

  Scenario: Old decisions cannot follow a source change
    When Jo refreshes during approval and switches local fixtures during playback
    Then the old approvals have no effect and the other list opens idle
