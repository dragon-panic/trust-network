@fitness
Feature: The production's order survives a lost reply, staff turnover and a recut
  The production chooses a fixed fee for an inspection of one edition.

  Scenario: The Friday editor can collect and the cooperative can account for the fee
    Given the production has reserved nine credits for a fixed fee on cut 7
    When Jo submits the same accepted terms again after losing the reply
    Then both submissions identify one recorded job
    When Mira revokes Jo's authority and Jo tries to order again
    Then the new order is denied
    And the first acceptance still establishes Jo's authority at the recorded entry
    When the runner completes the original order
    And Mira publishes cut 8 and the named reader collects Friday's result
    Then the inspection still identifies cut 7
    And attaching it at the obsolete revision leaves cut 8 current
    When the reader acknowledges the old edition and the fixed fee instruction is delivered twice
    Then one nine credit posting closes the production's reservation
