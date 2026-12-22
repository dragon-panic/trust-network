@application
Feature: Private files and offline copies belong to different holders

  Scenario: Import is separate from network publication
    Given Mira initializes home without an external operator
    Then a reviewed tree leaves only a private Files draft when Mira declines the save

  Scenario: An independently authorized player keeps its own verified revision
    Given independent operators for a directory and two storage services
    Then two isolated applications open one signed resource and retain it independently

  Scenario: A saved position follows one signed cut across players
    Then Jo can resume the same recording but another persona or revision starts at zero
