Feature: More Archives than local Directory slots
  Scenario: The sixty-fifth supplier can still deliver directly
    Given independent operators for a directory and two storage services
    Then 65 Archives offer the same block and a bounded lookup survives loss of a partial supplier
