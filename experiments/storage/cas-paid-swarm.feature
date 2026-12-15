Feature: Earn storage and delivery credits in a paid CAS swarm

  Scenario: Recover a 32 MiB release while its publisher is offline
    Given the release build of the file sharing CLI and an empty working directory
    When three independent households retain overlapping subsets and the publisher goes offline during the paid swarm trial
    Then two households serve concurrent verified requests and recovering the final block completes the original file
    And the custodian's balances cover each household's matched deliveries and its audited installment
